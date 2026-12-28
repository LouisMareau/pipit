//! How long the chip is busy with a drawing.
//!
//! **Estimates, and Pipit's own:** no source states drawing times. They rest only
//! on what each pixel needs of video memory (a write, and reads for a texture and
//! for the old pixel), and none may be adjusted to make a test pass.

use super::command::{parts, Area, Command, Paint};

/// Processor cycles before the first pixel.
const TRIANGLE: u64 = 64;
const LINE: u64 = 16;
const RECTANGLE: u64 = 16;
const BLOCK: u64 = 32;

/// Eighths of a cycle for each pixel: written, with a texel read, with the old
/// pixel read, filled, and copied.
const WRITTEN: u64 = 4;
const TEXEL: u64 = 4;
const OLD: u64 = 4;
const FILLED: u64 = 1;
const COPIED: u64 = 8;

/// The cycles `command` takes. Pixels outside the area cost nothing.
pub(super) fn cost(command: &Command) -> u64 {
    match command {
        Command::Fill { width, height, .. } => BLOCK + size(*width, *height) * FILLED / 8,
        Command::Copy { width, height, .. } => BLOCK + size(*width, *height) * COPIED / 8,
        // They come no faster than they can be written.
        Command::Write { .. } => 0,
        Command::Triangle { corners: [a, b, c], paint, .. } => {
            let double = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
            let xs = [a.x, b.x, c.x];
            let ys = [a.y, b.y, c.y];
            TRIANGLE + shape(xs, ys, u64::from(double.unsigned_abs()) / 2, paint)
        }
        Command::Line { ends: [a, b], paint } => {
            let length = (b.x - a.x).abs().max((b.y - a.y).abs()) + 1;
            LINE + shape([a.x, b.x], [a.y, b.y], length as u64, paint)
        }
        Command::Rectangle { at, width, height, paint, .. } => {
            let xs = [at.x, at.x + *width as i32 - 1];
            let ys = [at.y, at.y + *height as i32 - 1];
            RECTANGLE + shape(xs, ys, size(*width, *height), paint)
        }
    }
}

fn size(width: u32, height: u32) -> u64 {
    u64::from(width) * u64::from(height)
}

/// The pixels of a shape between these places. Of one that is partly outside the
/// area no more are counted than fit into what is left of its box.
fn shape<const N: usize>(xs: [i32; N], ys: [i32; N], pixels: u64, paint: &Paint) -> u64 {
    let Area { left, top, right, bottom } = paint.area;
    let inside = |places: [i32; N], low, high| -> u64 {
        let first = places.into_iter().fold(i32::MAX, i32::min);
        let last = places.into_iter().fold(i32::MIN, i32::max);
        parts(first, last + 1, low, high).map(|(first, end, _)| (end - first) as u64).sum()
    };
    let pixels = pixels.min(inside(xs, left, right) * inside(ys, top, bottom));
    let old = paint.blend.is_some() || paint.mask.keep;
    let rate =
        WRITTEN + if paint.texture.is_some() { TEXEL } else { 0 } + if old { OLD } else { 0 };
    pixels * rate / 8
}

#[cfg(test)]
mod tests {
    use super::super::command::{Blend, Corner, Mask};
    use super::*;

    #[test]
    fn a_shape_costs_by_its_pixels_in_the_area_and_what_they_read() {
        let area = Area { left: 0, top: 0, right: 99, bottom: 99 };
        let plain =
            Paint { area, texture: None, blend: None, dither: false, mask: Mask::default() };
        let corner = |x, y| Corner { x, y, ..Corner::default() };
        let block = |x, y, paint| {
            cost(&Command::Rectangle {
                at: corner(x, y),
                width: 40,
                height: 10,
                flip: [false; 2],
                paint,
            })
        };
        assert_eq!(block(0, 0, plain), RECTANGLE + 200);
        assert_eq!(block(80, 95, plain), RECTANGLE + 50, "a quarter is inside");
        assert_eq!(block(-2048, 0, plain), RECTANGLE + 200, "places repeat");
        assert_eq!(block(200, 0, plain), RECTANGLE);
        let blended = Paint { blend: Some(Blend::Add), ..plain };
        assert_eq!(block(0, 0, blended), RECTANGLE + 400);
        let masked = Paint { mask: Mask { set: false, keep: true }, ..plain };
        assert_eq!(block(0, 0, masked), RECTANGLE + 400);

        let corners = [corner(0, 0), corner(40, 0), corner(0, 20)];
        let half = Command::Triangle { corners, shaded: false, paint: plain };
        assert_eq!(cost(&half), TRIANGLE + 200);
        let line = Command::Line { ends: [corner(3, 0), corner(0, 31)], paint: plain };
        assert_eq!(cost(&line), LINE + 16);
    }
}
