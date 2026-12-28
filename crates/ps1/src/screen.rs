//! The picture on the screen, made of the part of video memory that is shown.
//! Facts from psx-spx.

use crate::gpu::Vram;
use crate::video::Video;

const BLACK: u32 = 0xFF00_0000;

/// What the screen shows, in rows from the top. Its size follows the mode, and a
/// television shows any size at 4:3.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picture {
    /// `0xFFRRGGBB`.
    pub pixels: Vec<u32>,
    pub width: u32,
    pub height: u32,
}

/// Where `shown` columns or rows go among `size`: how many of the screen's stay
/// black before them, and how many of theirs are left out before the first.
///
/// **A choice:** what fits is shown whole, wherever the program puts it, and what
/// does not always fills the screen. A program that shakes the picture by
/// moving a full one is seen standing still.
fn placed(shown: u32, size: u32, offset: i32) -> (u32, u32) {
    match size.checked_sub(shown) {
        Some(room) => (offset.clamp(0, room as i32) as u32, 0),
        None => (0, (-offset).clamp(0, (shown - size) as i32) as u32),
    }
}

impl Picture {
    /// Takes the picture as it is now.
    pub(crate) fn update(&mut self, video: &Video, vram: &Vram) {
        let (width, height) = video.size();
        (self.width, self.height) = (width, height);
        self.pixels.clear();
        self.pixels.resize((width * height) as usize, BLACK);
        if video.off != 0 {
            return;
        }
        let area = video.shown();
        let (left, skip_x) = placed(area.width, width, area.left);
        let (top, skip_y) = placed(area.height, height, area.top);
        let [x, y] = area.start;
        let rows = self.pixels.chunks_exact_mut(width as usize).skip(top as usize);
        for (row, line) in (y + skip_y..).zip(rows.take((area.height - skip_y) as usize)) {
            let line = line.iter_mut().skip(left as usize).take((area.width - skip_x) as usize);
            for (n, pixel) in (skip_x..).zip(line) {
                *pixel =
                    if area.deep { deep(vram, x, row, n) } else { plain(vram.get(x + n, row)) };
            }
        }
    }
}

/// 5 bits become 8 so that the brightest stays the brightest.
fn plain(pixel: u16) -> u32 {
    let [red, green, blue] = [0, 5, 10].map(|shift| {
        let c = u32::from(pixel >> shift & 31);
        c << 3 | c >> 2
    });
    BLACK | red << 16 | green << 8 | blue
}

/// Pixel `n` of a row with 24 bits for each: red, green, blue, one byte after the
/// other across the pixels of video memory.
fn deep(vram: &Vram, x: u32, y: u32, n: u32) -> u32 {
    let [red, green, blue] = [0, 1, 2].map(|i| {
        let at = 3 * n + i;
        u32::from(vram.get(x + at / 2, y).to_le_bytes()[at as usize % 2])
    });
    BLACK | red << 16 | green << 8 | blue
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The picture with `settings` for the control port, given as command and
    /// value, over a memory in which every pixel is its column plus 32 rows.
    fn shown(settings: &[(u32, u32)]) -> Picture {
        let mut video = Video::default();
        let mut vram = Vram::default();
        for y in 0..512 {
            (0..1024).for_each(|x| vram.set(x, y, (x + 32 * y) as u16 & 0x7FFF));
        }
        settings.iter().for_each(|&(command, value)| video.set(command, value));
        let mut picture = Picture::default();
        picture.update(&video, &vram);
        picture
    }

    const ON: (u32, u32) = (3, 0);

    fn columns(first: u32, end: u32) -> (u32, u32) {
        (6, end << 12 | first)
    }

    fn rows(first: u32, end: u32) -> (u32, u32) {
        (7, end << 10 | first)
    }

    #[test]
    fn the_size_follows_the_mode() {
        for (mode, size) in [
            (0x00, (256, 240)),
            (0x01, (320, 240)),
            (0x40, (368, 240)),
            (0x02, (512, 240)),
            (0x03, (640, 240)),
            (0x09, (320, 288)),
            (0x21, (320, 240)), // interlaced, but not with twice the lines
            (0x05, (320, 240)), // twice the lines need interlacing
            (0x27, (640, 480)),
            (0x2F, (640, 576)),
        ] {
            let picture = shown(&[(8, mode)]);
            assert_eq!((picture.width, picture.height), size, "mode {mode:02X}h");
            assert_eq!(picture.pixels.len() as u32, size.0 * size.1);
            assert!(picture.pixels.iter().all(|&p| p == BLACK), "switched off");
        }
    }

    #[test]
    fn the_start_and_the_ranges_choose_what_is_shown_where() {
        let at = |p: &Picture, x: u32, y: u32| p.pixels[(y * p.width + x) as usize];
        let pixel = |x: u32, y: u32| plain((x + 32 * y) as u16 & 0x7FFF);
        let start = (5, 10 << 10 | 1000);
        let full = shown(&[ON, (8, 1), start, columns(0x260, 0xC60), rows(16, 256)]);
        assert_eq!(at(&full, 0, 0), pixel(1000, 10));
        assert_eq!(at(&full, 23, 0), pixel(1023, 10));
        assert_eq!(at(&full, 24, 0), pixel(0, 10), "round the edge");
        assert_eq!(at(&full, 319, 239), pixel(295, 249));

        // 160 columns and 100 rows in the middle.
        let ranges = [columns(0x260 + 640, 0x260 + 1920), rows(86, 186)];
        let small = shown(&[&[ON, (8, 1), start][..], &ranges].concat());
        for (x, y) in [(79, 70), (240, 70), (80, 69), (80, 170)] {
            assert_eq!(at(&small, x, y), BLACK, "{x}, {y}");
        }
        assert_eq!((at(&small, 80, 70), at(&small, 239, 169)), (pixel(1000, 10), pixel(135, 109)));

        // Too far to the right and too low, it is still all there.
        let ranges = [columns(0x260 + 2000, 0x260 + 3280), rows(150, 250)];
        let moved = shown(&[&[ON, (8, 1), start][..], &ranges].concat());
        assert_eq!(at(&moved, 319, 233), pixel(135, 109));

        // 16 rows and 32 columns too many.
        let wide = [columns(0x260 - 128, 0xC60 + 128), rows(8, 264)];
        let large = shown(&[&[ON, (8, 1), start][..], &wide].concat());
        assert_eq!(at(&large, 0, 0), pixel(1016, 18));
        assert_eq!(at(&large, 319, 239), pixel(311, 257));
        assert_eq!(shown(&[ON, rows(200, 100)]).pixels, shown(&[]).pixels, "nothing is shown");
    }

    #[test]
    fn colours_of_15_and_24_bits() {
        assert_eq!([0x7FFF, 0x001F, 0x0210].map(plain), [0xFFFF_FFFF, 0xFFFF_0000, 0xFF84_8400]);
        let mut vram = Vram::default();
        [(0, 0x2211), (1, 0x4433), (2, 0x6655)].iter().for_each(|&(x, p)| vram.set(x, 0, p));
        assert_eq!([0, 1].map(|n| deep(&vram, 0, 0, n)), [0xFF11_2233, 0xFF44_5566]);
    }

    #[test]
    fn twice_the_lines_come_from_twice_the_rows() {
        let picture = shown(&[ON, (8, 0x25), columns(0x260, 0xC60), rows(16, 256)]);
        assert_eq!(picture.pixels[320 * 479], plain((32 * 479) & 0x7FFF));
    }
}
