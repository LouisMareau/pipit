//! The video clock: where the picture is being sent to the screen, the blank
//! signals, and the display settings that decide them. Nothing is drawn here.
//!
//! Facts from psx-spx, with the length of a line as nugget's `timers` measured it
//! on consoles. Time is kept in whole numbers with the remainder carried, so
//! that nothing drifts.

use pipit_mips::Config;
use serde::{Deserialize, Serialize};

const CPU_HZ: u64 = Config::PLAYSTATION.clock_hz as u64;
/// Video cycles per second. **A choice:** a console keeps the crystal of its
/// region whatever the mode; Pipit takes the one that belongs to the mode, so
/// that each program runs at the speed it was made for.
const NTSC_HZ: u64 = 53_693_175;
const PAL_HZ: u64 = 53_203_425;
/// Half video cycles in a line: 3412.5 and 3406 whole ones. psx-spx says 3413 for
/// NTSC; three consoles gave 3412.5 (nugget `timerNTSCFrameLength`).
const NTSC_LINE: u64 = 6825;
const PAL_LINE: u64 = 6812;
/// The last video cycle that every line has.
const LINE_LAST: u32 = 3405;

/// The first video cycle of a line that a television shows (psx-spx).
const FIRST_COLUMN: i32 = 0x260;

/// Bits of the mode, `GP1(08h)`.
const HIGH: u32 = 1 << 2;
const PAL: u32 = 1 << 3;
const DEEP: u32 = 1 << 4;
const INTERLACED: u32 = 1 << 5;
const WIDTH_368: u32 = 1 << 6;

/// What happened in a [`Video::step`].
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) struct Happened {
    /// Horizontal blanking began, once a line.
    pub(crate) line_end: bool,
    /// Vertical blanking began.
    pub(crate) vblank: bool,
}

/// The part of video memory on the screen.
pub(crate) struct Shown {
    pub(crate) start: [u32; 2],
    /// Where it begins on the screen, in columns and rows.
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// 24 bits for each pixel.
    pub(crate) deep: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Video {
    /// The processor cycle the rest belongs to.
    pub(crate) clock: u64,
    /// The place in the line, in half video cycles times `CPU_HZ`.
    pub(crate) phase: u64,
    /// The first video cycle of the line that is not dealt with.
    pub(crate) cursor: u32,
    pub(crate) line: u32,
    /// The odd field of an interlaced picture.
    pub(crate) odd_field: bool,
    pub(crate) hblank: bool,
    pub(crate) vblank: bool,
    /// Lines ended since power-on, and when the last one did.
    pub(crate) lines: u64,
    pub(crate) line_at: u64,
    /// Pictures finished since power-on: one a field, where vertical blanking
    /// begins, or at the end of a field in which it did not.
    pub(crate) frames: u64,
    pub(crate) frame_done: bool,
    /// Dots since power-on, and the part of the next one, in units of `phase`.
    pub(crate) dots: u64,
    pub(crate) dot_phase: u64,
    /// `GP1(05h)`: what part of video memory is shown.
    pub(crate) start: u32,
    /// `GP1(06h)`, in video cycles, and `GP1(07h)`, in lines: first, and first after.
    pub(crate) columns: [u32; 2],
    pub(crate) rows: [u32; 2],
    /// `GP1(08h)`.
    pub(crate) mode: u32,
    /// `GP1(03h)`: 1 for a dark screen.
    pub(crate) off: u32,
}

impl Default for Video {
    fn default() -> Self {
        let mut video = Self {
            clock: 0,
            phase: 0,
            cursor: 0,
            line: 0,
            odd_field: false,
            hblank: true,
            vblank: true,
            lines: 0,
            line_at: 0,
            frames: 0,
            frame_done: false,
            dots: 0,
            dot_phase: 0,
            start: 0,
            columns: [0; 2],
            rows: [0; 2],
            mode: 0,
            off: 1,
        };
        video.reset();
        video
    }
}

impl Video {
    /// Units of `phase` in a processor cycle.
    fn rate(&self) -> u64 {
        2 * if self.mode & PAL != 0 { PAL_HZ } else { NTSC_HZ }
    }

    fn line_length(&self) -> u64 {
        CPU_HZ * if self.mode & PAL != 0 { PAL_LINE } else { NTSC_LINE }
    }

    /// Lines in this field. The half line of an interlaced one is given to every
    /// second field.
    fn lines_in_field(&self) -> u32 {
        match (self.mode & PAL != 0, self.mode & INTERLACED != 0) {
            (false, false) => 263,
            (false, true) => 263 - u32::from(self.odd_field),
            (true, false) => 314,
            (true, true) => 313 - u32::from(self.odd_field),
        }
    }

    /// Units of `phase` in a dot.
    fn dot_length(&self) -> u64 {
        let cycles =
            if self.mode & WIDTH_368 != 0 { 7 } else { [10, 8, 5, 4][self.mode as usize & 3] };
        2 * CPU_HZ * cycles
    }

    /// The next video cycle of this line at which something happens, `None` for
    /// its end.
    fn next_place(&self) -> Option<u32> {
        let [first, end] = self.columns;
        // **A choice:** a range that goes on past the line ends with it, so that
        // lines are always counted.
        [first, end.min(LINE_LAST)]
            .into_iter()
            .filter(|&x| x >= self.cursor && x <= LINE_LAST)
            .min()
    }

    /// The cycle at which [`Video::step`] has to be called.
    pub(crate) fn next_event(&self) -> u64 {
        let place = match self.next_place() {
            Some(x) => u64::from(x) * 2 * CPU_HZ,
            None => self.line_length(),
        };
        self.clock + place.saturating_sub(self.phase).div_ceil(self.rate())
    }

    /// Brings the place up to `clock`, no later than the next event.
    pub(crate) fn sync(&mut self, clock: u64) {
        let passed = (clock - self.clock) * self.rate();
        let dots = self.dot_phase + passed;
        self.clock = clock;
        self.phase += passed;
        self.dots += dots / self.dot_length();
        self.dot_phase = dots % self.dot_length();
    }

    /// Does what happens at `clock`, which is `next_event`.
    pub(crate) fn step(&mut self, clock: u64) -> Happened {
        let mut happened = Happened::default();
        self.sync(clock);
        if let Some(x) = self.next_place() {
            self.cursor = x + 1;
            if x == self.columns[0] {
                self.hblank = false;
            }
            if x == self.columns[1].min(LINE_LAST) {
                self.hblank = true;
                self.lines += 1;
                self.line_at = clock;
                happened.line_end = true;
            }
            return happened;
        }
        self.phase = self.phase.saturating_sub(self.line_length());
        self.cursor = 0;
        self.line += 1;
        if self.line >= self.lines_in_field() {
            self.line = 0;
            self.end_frame();
            self.frame_done = false;
            self.odd_field = self.mode & INTERLACED != 0 && !self.odd_field;
        }
        // Only reaching the end of the range starts blanking, so a range that ends
        // below the picture gives no interrupt (psx-spx).
        if self.line == self.rows[0] {
            self.vblank = false;
        }
        if self.line == self.rows[1] {
            happened.vblank = !self.vblank;
            self.vblank = true;
            self.end_frame();
        }
        happened
    }

    fn end_frame(&mut self) {
        self.frames += u64::from(!self.frame_done);
        self.frame_done = true;
    }

    /// Fields in a second.
    pub(crate) fn frame_rate(&self) -> f64 {
        let half_lines = match (self.mode & PAL != 0, self.mode & INTERLACED != 0) {
            (false, false) => 2 * 263,
            (false, true) => 525,
            (true, false) => 2 * 314,
            (true, true) => 625,
        };
        self.rate() as f64 / (self.line_length() / CPU_HZ * half_lines) as f64 * 2.0
    }

    /// The size of the whole picture, columns and rows: that of a full range in
    /// this mode (psx-spx).
    pub(crate) fn size(&self) -> (u32, u32) {
        let width = match self.mode {
            mode if mode & WIDTH_368 != 0 => 368,
            mode => [256, 320, 512, 640][mode as usize & 3],
        };
        let height = if self.mode & PAL != 0 { 288 } else { 240 };
        (width, height * self.rows_per_line())
    }

    /// 2 if the two fields have different rows.
    fn rows_per_line(&self) -> u32 {
        1 + u32::from(self.mode & HIGH != 0 && self.mode & INTERLACED != 0)
    }

    /// What the ranges let through.
    pub(crate) fn shown(&self) -> Shown {
        let cycles = (self.dot_length() / (2 * CPU_HZ)) as u32;
        let [first, end] = self.columns;
        let [top, bottom] = self.rows;
        // The range is centred on line 88h, or A3h for PAL (psx-spx).
        let first_line = if self.mode & PAL != 0 { 0xA3 - 144 } else { 0x88 - 120 };
        let rows = self.rows_per_line();
        Shown {
            start: [self.start & 0x3FF, self.start >> 10 & 0x1FF],
            left: (first as i32 - FIRST_COLUMN) / cycles as i32,
            top: (top as i32 - first_line) * rows as i32,
            // In steps of four (psx-spx).
            width: (end.saturating_sub(first) / cycles + 2) & !3,
            height: bottom.saturating_sub(top) * rows,
            deep: self.mode & DEEP != 0,
        }
    }

    /// Changes a setting at the time of the last `sync`: `GP1(03h)`, `GP1(05h)` to
    /// `GP1(08h)`.
    pub(crate) fn set(&mut self, command: u32, value: u32) {
        match command {
            0x03 => self.off = value & 1,
            0x05 => self.start = value & 0x7_FFFF,
            0x06 => self.columns = [value & 0xFFF, value >> 12 & 0xFFF],
            0x07 => self.rows = [value & 0x3FF, value >> 10 & 0x3FF],
            0x08 => {
                self.mode = value & 0xFF;
                self.dot_phase %= self.dot_length();
            }
            _ => {}
        }
        // What the line has passed does not come again.
        self.cursor = self.cursor.max((self.phase / (2 * CPU_HZ)) as u32 + 1);
    }

    /// `GP1(00h)`: the settings after a reset. The place on the screen stays.
    pub(crate) fn reset(&mut self) {
        for (command, value) in
            [(0x03, 1), (0x05, 0), (0x06, 0xC0_0200), (0x07, 0x4_0010), (0x08, 0)]
        {
            self.set(command, value);
        }
    }

    /// Bits 13, 14, 16 to 23 and 31 of the graphics status.
    pub(crate) fn status(&self) -> u32 {
        let interlaced = self.mode & INTERLACED != 0;
        let odd =
            if interlaced && self.mode & HIGH != 0 { self.odd_field } else { self.line & 1 != 0 };
        u32::from(!interlaced || self.odd_field) << 13
            | (self.mode >> 7 & 1) << 14
            | (self.mode >> 6 & 1) << 16
            | (self.mode & 0x3F) << 17
            | self.off << 23
            // 0 during vertical blanking.
            | u32::from(odd && !self.vblank) << 31
    }

    pub(crate) fn dots_at(&self, clock: u64) -> u64 {
        self.dots + (self.dot_phase + (clock - self.clock) * self.rate()) / self.dot_length()
    }

    /// When dot `count` is reached; the last `sync` if that was before it.
    pub(crate) fn clock_of_dot(&self, count: u64) -> u64 {
        let left = count.saturating_sub(self.dots) * self.dot_length();
        self.clock + left.saturating_sub(self.dot_phase).div_ceil(self.rate())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs to the next start of vertical blanking.
    fn to_vblank(video: &mut Video) -> u64 {
        for _ in 0..2000 {
            let at = video.next_event();
            if video.step(at).vblank {
                return at;
            }
        }
        panic!("no vertical blanking");
    }

    fn with_mode(mode: u32) -> Video {
        let mut video = Video::default();
        video.set(0x08, mode);
        video
    }

    #[test]
    fn frames_last_as_long_as_on_consoles() {
        // 3412.5 x 263 and 3406 x 314 video cycles, over 600 fields.
        for (mode, fields, cycles) in [(0, 600, 339_672_496), (PAL, 600, 408_494_074)] {
            let mut video = with_mode(mode);
            let first = to_vblank(&mut video);
            let lines = video.lines;
            let last = (0..fields).map(|_| to_vblank(&mut video)).last().unwrap();
            assert!((last - first).abs_diff(cycles) <= 1, "{} cycles", last - first);
            assert_eq!(video.lines - lines, fields * if mode == PAL { 314 } else { 263 });
        }
    }

    #[test]
    fn interlaced_fields_differ_by_a_line() {
        for (mode, lines) in [(INTERLACED, [262, 263]), (PAL | INTERLACED, [312, 313])] {
            let mut video = with_mode(mode);
            to_vblank(&mut video);
            let mut counted = [0, 0].map(|_| {
                let (before, field) = (video.lines, video.odd_field);
                to_vblank(&mut video);
                assert_ne!(video.odd_field, field);
                video.lines - before
            });
            counted.sort();
            assert_eq!(counted, lines);
        }
    }

    #[test]
    fn a_second_has_the_frames_its_mode_promises() {
        for (mode, rate, frames) in [
            (0, 59.826, 59..=60),
            (INTERLACED, 59.94, 59..=60),
            (PAL, 49.761, 49..=50),
            (PAL | INTERLACED, 50.0, 49..=50),
        ] {
            let mut video = with_mode(mode);
            // psx-spx's rates, which have 3413 cycles in an NTSC line.
            assert!((video.frame_rate() - rate).abs() < 0.02, "{}", video.frame_rate());
            let mut blanks = 0;
            while video.next_event() <= CPU_HZ {
                let at = video.next_event();
                blanks += u64::from(video.step(at).vblank);
            }
            assert!(frames.contains(&blanks), "mode {mode:02X}h: {blanks}");
            assert_eq!(video.frames, blanks);
        }
    }

    #[test]
    fn dots_in_a_line_for_every_width() {
        // 3412.5 and 3406 video cycles by 10, 8, 5, 4 and 7, for 1,000 lines.
        for (mode, ntsc, pal) in [
            (0, 341_250, 340_600),
            (1, 426_562, 425_750),
            (2, 682_500, 681_200),
            (3, 853_125, 851_500),
            (WIDTH_368, 487_500, 486_571),
        ] {
            for (region, expected) in [(0, ntsc), (PAL, pal)] {
                let mut video = with_mode(mode | region);
                let mut line_end = || loop {
                    let at = video.next_event();
                    if video.step(at).line_end {
                        break video.dots;
                    }
                };
                let first = line_end();
                let last = (0..1000).map(|_| line_end()).last().unwrap();
                assert!((last - first).abs_diff(expected) <= 1, "mode {mode}: {}", last - first);
            }
        }
    }

    #[test]
    fn a_dot_is_reached_when_it_is_counted() {
        let mut video = with_mode(3);
        video.sync(100);
        for count in video.dots + 1..video.dots + 50 {
            let at = video.clock_of_dot(count);
            assert_eq!((video.dots_at(at - 1), video.dots_at(at)), (count - 1, count));
        }
    }

    #[test]
    fn blanking_follows_the_ranges() {
        let mut video = Video::default();
        video.set(0x06, 0x400 | 0x800 << 12);
        video.set(0x07, 0x20 | 0xF2 << 10);
        to_vblank(&mut video);
        assert_eq!(video.line, 0xF2);
        let (mut shown, mut lit, mut from) = (0, 0, 0);
        let end = to_vblank(&mut video.clone());
        while video.clock < end {
            let was = video.hblank;
            let at = video.next_event();
            shown += u32::from(video.step(at).line_end && !video.vblank);
            match (was, video.hblank) {
                (true, false) => from = at,
                (false, true) => lit = at - from,
                _ => {}
            }
        }
        assert_eq!(shown, 0xF2 - 0x20);
        // 1,024 video cycles.
        assert!((645..=646).contains(&lit), "{lit}");
    }

    #[test]
    fn a_range_below_the_picture_gives_no_vertical_blanking() {
        let mut video = Video::default();
        video.set(0x07, 0x10 | 0x200 << 10);
        let mut blanks = 0;
        for _ in 0..3000 {
            let at = video.next_event();
            blanks += u32::from(video.step(at).vblank);
        }
        assert_eq!((blanks, video.vblank), (0, false));
        assert!(video.frames > 2, "it has pictures all the same");
    }

    #[test]
    fn the_status_after_a_reset_and_the_odd_lines() {
        let mut video = Video::default();
        assert_eq!(video.status(), 1 << 23 | 1 << 13);
        video.set(0x08, 0x7F);
        assert_eq!(video.status() & 0x007F_0000, 0x7F_0000);
        video.set(0x08, 0);
        to_vblank(&mut video);
        assert_eq!(video.status() >> 31, 0);
        let mut seen = [0; 2];
        while video.line != 100 || seen[1] == 0 {
            let at = video.next_event();
            video.step(at);
            seen[(video.status() >> 31) as usize] += 1;
            assert_eq!(video.status() >> 31, if video.vblank { 0 } else { video.line & 1 });
        }
    }
}
