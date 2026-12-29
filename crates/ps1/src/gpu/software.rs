//! Draws the command list pixel by pixel, as the later version of the chip does.
//!
//! The rules are facts from psx-spx and what nugget's `gpu/raster` tests measured
//! on consoles. How they are put into arithmetic here is Pipit's own.

use super::command::{parts, Area, Blend, Command, Corner, Depth, Mask, Paint, Texture, REPEAT};
use super::vram::{HEIGHT, WIDTH};
use super::{Renderer, Vram};

/// It draws at once and keeps nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Software;

impl Renderer for Software {
    fn draw(&mut self, vram: &mut Vram, command: &Command) {
        match *command {
            Command::Fill { x, y, width, height, color } => {
                for row in y..y + height {
                    (x..x + width).for_each(|x| vram.set(x, row, color));
                }
            }
            Command::Triangle { ref corners, shaded, ref paint } => {
                triangle(vram, corners, shaded, paint);
            }
            Command::Line { ref ends, ref paint } => line(vram, ends, paint),
            Command::Rectangle { ref at, width, height, flip, ref paint } => {
                rectangle(vram, at, [width, height], flip, paint);
            }
            Command::Copy { from, to, width, height, mask } => {
                copy(vram, from, to, [width, height], mask);
            }
            Command::Write { x, y, ref pixels, mask } => {
                for (x, &pixel) in (x..).zip(pixels) {
                    put(vram, x, y, pixel, mask);
                }
            }
        }
    }
}

/// Writes a pixel as the mask settings want it.
#[inline]
fn put(vram: &mut Vram, x: u32, y: u32, pixel: u16, mask: Mask) {
    if !(mask.keep && vram.get(x, y) & MASK != 0) {
        vram.set(x, y, if mask.set { pixel | MASK } else { pixel });
    }
}

const MASK: u16 = 1 << 15;

/// Row after row, so that a row can read what an earlier one wrote. Each is read
/// whole before it is written. That is known for up to 16 pixels, the widest that
/// ps1-tests `vram-to-vram-overlap` copies onto itself.
fn copy(vram: &mut Vram, from: [u32; 2], to: [u32; 2], size: [u32; 2], mask: Mask) {
    let mut row = Vec::with_capacity(size[0] as usize);
    for y in 0..size[1] {
        row.clear();
        row.extend((0..size[0]).map(|x| vram.get(from[0] + x, from[1] + y)));
        for (x, &pixel) in (to[0]..).zip(&row) {
            put(vram, x, to[1] + y, pixel, mask);
        }
    }
}

/// Added to each colour before its lowest three bits are dropped, by the last two
/// bits of a pixel's row and column (psx-spx).
const DITHER: [[i32; 4]; 4] = [[-4, 0, -3, 1], [2, -2, 3, -1], [-3, 1, -4, 0], [3, -1, 2, -2]];

/// Draws one pixel in the area. `color` has 8 bits each.
#[inline]
fn pixel(vram: &mut Vram, x: u32, y: u32, color: [i32; 3], texel: [u8; 2], paint: &Paint) {
    let mut color = color;
    let mut dither = paint.dither;
    let mut blend = paint.blend;
    let mut mask_bit = 0;
    if let Some(texture) = &paint.texture {
        let texel = fetch(vram, texture, texel);
        if texel == 0 {
            return;
        }
        mask_bit = texel & MASK;
        if mask_bit == 0 {
            blend = None;
        }
        let texel = channels(texel);
        if texture.raw {
            color = texel.map(|c| c << 3);
            dither = false;
        } else {
            // 80h leaves the texel as it is.
            for (color, texel) in color.iter_mut().zip(texel) {
                *color = (texel * *color) >> 4;
            }
        }
    }
    let offset = if dither { DITHER[y as usize & 3][x as usize & 3] } else { 0 };
    let mut color = color.map(|c| (c + offset).clamp(0, 255) >> 3);
    if let Some(blend) = blend {
        // After the dithering, on 5 bits (nugget `dither-semi`).
        for (new, old) in color.iter_mut().zip(channels(vram.get(x, y))) {
            *new = match blend {
                Blend::Average => (old + *new) >> 1,
                Blend::Add => (old + *new).min(31),
                Blend::Subtract => (old - *new).max(0),
                Blend::AddQuarter => (old + (*new >> 2)).min(31),
            };
        }
    }
    let [red, green, blue] = color.map(|c| c as u16);
    put(vram, x, y, red | green << 5 | blue << 10 | mask_bit, paint.mask);
}

/// Red, green and blue, 5 bits each.
#[inline]
fn channels(pixel: u16) -> [i32; 3] {
    [0, 5, 10].map(|shift| i32::from(pixel >> shift & 31))
}

#[inline]
fn fetch(vram: &Vram, texture: &Texture, texel: [u8; 2]) -> u16 {
    let [u, v] = [0, 1].map(|i| u32::from(texel[i] & !texture.clear[i] | texture.set[i]));
    let [x, y] = texture.page;
    let y = y + v;
    let index = match texture.depth {
        Depth::Four => vram.get(x + u / 4, y) >> (u % 4 * 4) & 0xF,
        Depth::Eight => vram.get(x + u / 2, y) >> (u % 2 * 8) & 0xFF,
        Depth::Fifteen => return vram.get(x + u, y),
    };
    vram.get(texture.table[0] + u32::from(index), texture.table[1])
}

/// Goes through the places of a block that are in the area: where it is in the
/// block's own coordinates, and in video memory.
fn rows(top: i32, bottom: i32, area: &Area) -> impl Iterator<Item = (i32, u32)> {
    parts(top, bottom, area.top, area.bottom)
        .flat_map(|(first, end, turn)| (first..end).map(move |y| (y, (y - turn) as u32)))
}

fn rectangle(vram: &mut Vram, at: &Corner, size: [u32; 2], flip: [bool; 2], paint: &Paint) {
    let [width, height] = size.map(|n| n as i32);
    let color = at.color.map(i32::from);
    // Texture coordinates have 8 bits and start again after 255.
    let step = |start: u8, by: i32, flip: bool| {
        if flip {
            start.wrapping_sub(by as u8)
        } else {
            start.wrapping_add(by as u8)
        }
    };
    // Texels come in pairs (psx-spx wants even coordinates), and going left starts
    // at the right one: from 0, the first is 1 (ps1-tests `texture-flip`).
    let left = if flip[0] { at.texel[0] | 1 } else { at.texel[0] };
    for (y, row) in rows(at.y, at.y + height, &paint.area) {
        let v = step(at.texel[1], y - at.y, flip[1]);
        for (first, end, turn) in parts(at.x, at.x + width, paint.area.left, paint.area.right) {
            for x in first..end {
                let u = step(left, x - at.x, flip[0]);
                pixel(vram, (x - turn) as u32, row, color, [u, v], paint);
            }
        }
    }
}

fn line(vram: &mut Vram, ends: &[Corner; 2], paint: &Paint) {
    // From left to right.
    let [from, to] = if ends[0].x <= ends[1].x { [ends[0], ends[1]] } else { [ends[1], ends[0]] };
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    // At least 1, so that a line from a point to itself is that point.
    let length = dx.max(dy.abs()).max(1);
    // The nearest pixel. A place just between two is one to the left, or one
    // further on in the direction of y (nugget `lines`).
    let steps = 2 * length;
    let (tie_x, tie_y) = (length - 1, length - i32::from(dy < 0));
    let last = if (dx, dy) == (0, 0) { 0 } else { length };
    for n in 0..=last {
        let x = from.x + (2 * n * dx + tie_x).div_euclid(steps);
        let y = from.y + (2 * n * dy + tie_y).div_euclid(steps);
        let (x, y) = (x.rem_euclid(REPEAT), y.rem_euclid(REPEAT));
        let area = &paint.area;
        if x < area.left || x > area.right || y < area.top || y > area.bottom {
            continue;
        }
        // Colours start at half, as in a triangle (ps1-tests `lines`).
        let color = [0, 1, 2].map(|i| {
            let (a, b) = (i64::from(from.color[i]), i64::from(to.color[i]));
            let step = ((b - a) << FRACTION) / i64::from(length);
            (((a << FRACTION) + HALF + step * i64::from(n)) >> FRACTION) as i32
        });
        pixel(vram, x as u32, y as u32, color, [0; 2], paint);
    }
}

/// Fraction bits of a value that changes across a triangle or along a line.
///
/// Own choice: no source or measurement is recorded for it, nor why it
/// was picked. What can be said for it: a slope is cut off by less
/// than one unit of the last bit, and a triangle is at most 1023 pixels wide and 511
/// high, so the error stays below 1534 units. That is less than [`HALF`], 2048, so a
/// value that should be whole comes out right. With 11 bits that would not be sure.
const FRACTION: u32 = 12;
const HALF: i64 = 1 << (FRACTION - 1);

/// Something that changes evenly across a triangle, such as red.
#[derive(Clone, Copy, Default)]
struct Slope {
    /// At the first corner.
    start: i64,
    across: i64,
    down: i64,
}

fn triangle(vram: &mut Vram, corners: &[Corner; 3], shaded: bool, paint: &Paint) {
    let [a, b, c] = *corners;
    let (abx, aby) = (i64::from(b.x - a.x), i64::from(b.y - a.y));
    let (acx, acy) = (i64::from(c.x - a.x), i64::from(c.y - a.y));
    let double_area = abx * acy - acx * aby;
    if double_area == 0 {
        return;
    }
    let slope = |value: &dyn Fn(&Corner) -> u8| {
        let [va, vb, vc] = [&a, &b, &c].map(|corner| i64::from(value(corner)));
        let (ab, ac) = (vb - va, vc - va);
        Slope {
            start: (va << FRACTION) + HALF,
            across: ((ab * acy - ac * aby) << FRACTION) / double_area,
            down: ((ac * abx - ab * acx) << FRACTION) / double_area,
        }
    };
    let mut slopes = [Slope::default(); 5];
    for (i, color) in slopes[..3].iter_mut().enumerate() {
        *color = if shaded {
            slope(&|corner| corner.color[i])
        } else {
            Slope { start: i64::from(a.color[i]) << FRACTION, ..Slope::default() }
        };
    }
    if paint.texture.is_some() {
        slopes[3] = slope(&|corner| corner.texel[0]);
        slopes[4] = slope(&|corner| corner.texel[1]);
    }

    let sorted = by_height(corners);
    for (y, row) in rows(sorted[0].y, sorted[2].y, &paint.area) {
        let (first, end) = span(&sorted, y);
        for (first, end, turn) in parts(first, end, paint.area.left, paint.area.right) {
            let (dx, dy) = (i64::from(first - a.x), i64::from(y - a.y));
            let mut values = slopes.map(|s| s.start + dx * s.across + dy * s.down);
            for x in first..end {
                let [red, green, blue, u, v] = values.map(|value| (value >> FRACTION) as i32);
                let color = [red, green, blue].map(|c| c.clamp(0, 255));
                pixel(vram, (x - turn) as u32, row, color, [u as u8, v as u8], paint);
                for (value, slope) in values.iter_mut().zip(&slopes) {
                    *value += slope.across;
                }
            }
        }
    }
}

/// From the top one down.
fn by_height(corners: &[Corner; 3]) -> [Corner; 3] {
    let mut sorted = *corners;
    sorted.sort_by_key(|corner| corner.y);
    sorted
}

/// The pixels of row `y` in a triangle with corners sorted by height: the first,
/// and the one after the last.
#[inline]
fn span([top, middle, bottom]: &[Corner; 3], y: i32) -> (i32, i32) {
    let long = crossing(top, bottom, y);
    let short = if y < middle.y { crossing(top, middle, y) } else { crossing(middle, bottom, y) };
    (long.min(short), long.max(short))
}

/// How many pixels of a triangle lie in the area.
pub(crate) fn covered(corners: &[Corner; 3], area: &Area) -> u64 {
    let sorted = by_height(corners);
    rows(sorted[0].y, sorted[2].y, area)
        .flat_map(|(y, _)| {
            let (first, end) = span(&sorted, y);
            parts(first, end, area.left, area.right).map(|(first, end, _)| (end - first) as u64)
        })
        .sum()
}

/// The first pixel of row `y` on or to the right of the edge from `from` down to
/// `to`. It belongs to the triangle on its right: left edges are drawn, right
/// ones are not, exactly (nugget `edge-walker-precision`).
#[inline]
fn crossing(from: &Corner, to: &Corner, y: i32) -> i32 {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    from.x - (-(dx * (y - from.y))).div_euclid(dy)
}

const _: () = assert!(WIDTH <= REPEAT as usize);
const _: () = assert!(HEIGHT <= REPEAT as usize);
