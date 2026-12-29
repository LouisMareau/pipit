//! For measuring speed: a renderer whose drawing can be left out or counted while
//! the program runs. Leaving it out changes nothing for the program, because what
//! a drawing costs the console is settled before the renderer gets it, as long as
//! the program does not read video memory back.

use crate::gpu::{covered, Command, Renderer, Software, Vram};

/// What happens to the drawing commands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Drawing {
    #[default]
    On,
    Off,
    /// Counted instead of drawn.
    Counted,
}

/// The software renderer with a switch. The web app plays with it too, so that
/// what is measured is what is played.
#[derive(Clone, Copy, Debug, Default)]
pub struct Switched {
    pub drawing: Drawing,
    pub counts: Counts,
}

/// Added up since the renderer was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub triangles: u64,
    /// The pixels of those triangles that lie in the drawing area.
    pub pixels: u64,
    /// Of those, the ones in triangles that let through what is behind.
    pub blended: u64,
}

impl Renderer for Switched {
    fn draw(&mut self, vram: &mut Vram, command: &Command) {
        match self.drawing {
            Drawing::On => Software.draw(vram, command),
            Drawing::Off => {}
            Drawing::Counted => {
                if let Command::Triangle { corners, paint, .. } = command {
                    let pixels = covered(corners, &paint.area);
                    self.counts.triangles += 1;
                    self.counts.pixels += pixels;
                    if paint.blend.is_some() {
                        self.counts.blended += pixels;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::{Area, Blend, Corner, Mask, Paint};

    #[test]
    fn it_counts_the_pixels_that_drawing_changes() {
        let area = Area { left: 10, top: 5, right: 60, bottom: 50 };
        let corner = |x, y| Corner { x, y, color: [255; 3], ..Corner::default() };
        let triangle = |blend| Command::Triangle {
            corners: [corner(-7, 3), corner(90, 20), corner(31, 77)],
            shaded: false,
            paint: Paint { area, texture: None, blend, dither: false, mask: Mask::default() },
        };
        let mut vram = Vram::default();
        let mut renderer = Switched::default();
        renderer.draw(&mut vram, &triangle(None));
        let changed = vram.bytes().chunks(2).filter(|pixel| *pixel != [0, 0]).count() as u64;
        assert!(changed > 1000);
        assert_eq!(renderer.counts, Counts::default());

        renderer.drawing = Drawing::Counted;
        renderer.draw(&mut vram, &triangle(None));
        renderer.draw(&mut vram, &triangle(Some(Blend::Add)));
        let expected = Counts { triangles: 2, pixels: 2 * changed, blended: changed };
        assert_eq!(renderer.counts, expected);

        renderer.drawing = Drawing::Off;
        let mut empty = Vram::default();
        renderer.draw(&mut empty, &triangle(None));
        assert!(empty.bytes().iter().all(|&byte| byte == 0));
        assert_eq!(renderer.counts, expected);
    }
}
