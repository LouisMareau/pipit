//! The graphics chip. Its ports take words and turn them into a list of
//! [`Command`]s; a [`Renderer`] draws them into video memory, which belongs to
//! the console. The parts know each other only through that list.
//!
//! A command is drawn as soon as the chip takes it, and only then does the chip
//! stay busy for as long as that takes. So whoever reads video memory sees every
//! command taken before, and there is never half a shape. What comes meanwhile
//! waits in a queue, and whoever finds that full has to wait as well.
//!
//! Facts from psx-spx, and from nugget where a comment says so.

mod command;
mod cost;
mod software;
mod vram;

pub use command::{Area, Blend, Command, Corner, Depth, Mask, Paint, Texture};
pub(crate) use software::covered;
pub use software::Software;
pub use vram::{Vram, HEIGHT, WIDTH};

use crate::video::Video;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Draws the list. One that keeps a copy of video memory of its own, on a
/// graphics card for instance, brings the console's up to date in `sync`.
pub trait Renderer {
    fn draw(&mut self, vram: &mut Vram, command: &Command);
    /// Somebody is about to read `vram`: everything drawn has to be in it.
    fn sync(&mut self, vram: &mut Vram) {
        let _ = vram;
    }
    /// `vram` was replaced from outside (a state was loaded).
    fn reset(&mut self) {}
}

/// What the chip says its version is: that of the later consoles, whose results
/// nugget's tests hold.
const VERSION: u32 = 2;

/// Status bits: it wants a transfer, it is idle, a picture can be read, and it
/// takes a block.
const WANTS_TRANSFER: u32 = 1 << 25;
const IDLE: u32 = 1 << 26;
const CAN_BE_READ: u32 = 1 << 27;
const TAKES_BLOCK: u32 = 1 << 28;

/// The words that can wait (psx-spx).
const QUEUE: usize = 16;

/// The longest command: a shaded and textured shape with four corners.
const LONGEST: usize = 12;

/// The settings `GP0(E1h)` to `GP0(E6h)` by their place in [`Gpu::settings`],
/// and the bits each keeps.
const PAGE: usize = 0;
const OFFSET: usize = 4;
const MASK: usize = 5;
const KEPT: [u32; 6] = [0x3FFF, 0xF_FFFF, 0xF_FFFF, 0xF_FFFF, 0x3F_FFFF, 3];
/// The bits of the page setting that a textured polygon brings along.
const POLYGON_PAGE: u32 = 0x9FF;
const DITHER: u32 = 1 << 9;

/// The longest edge of a polygon or line, across and down. A shape with a longer
/// one is not drawn.
const LONGEST_EDGE: [i32; 2] = [1023, 511];

/// Bits of the first word of a shape.
const RAW: u32 = 1 << 24;
const SEMI_TRANSPARENT: u32 = 1 << 25;
const TEXTURED: u32 = 1 << 26;
const FOUR_CORNERS: u32 = 1 << 27;
const MANY_POINTS: u32 = 1 << 27;
const SHADED: u32 = 1 << 28;

/// Where a line of any number of points is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Points {
    #[default]
    None,
    /// The next word is a point, or in a shaded line its colour, or the end.
    PointOrEnd,
    /// The next word is a shaded line's point.
    Point,
}

/// A picture on its way to or from video memory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Picture {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u32,
    /// Pixels in it, 0 for no picture, and how many are done.
    pub(crate) pixels: u32,
    pub(crate) done: u32,
}

impl Picture {
    /// From the words for place and size. A size of 0 is the largest.
    fn new(place: u32, size: u32) -> Self {
        let [x, y] = place_of(place);
        let [width, height] = size_of(size);
        Self { x, y, width, pixels: width * height, done: 0 }
    }

    fn running(&self) -> bool {
        self.done < self.pixels
    }
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gpu {
    /// When the drawing under way is done, `None` if there is none. The queue is
    /// empty then.
    pub(crate) done_at: Option<u64>,
    pub(crate) queue: VecDeque<u32>,
    /// The command under way: its words so far, how many those are and how many
    /// are to come. Of a line of many points it is the last point, as if that
    /// had been the first.
    pub(crate) packet: [u32; LONGEST],
    pub(crate) received: u32,
    pub(crate) needs: u32,
    pub(crate) points: Points,
    pub(crate) upload: Picture,
    pub(crate) download: Picture,
    /// The pixels of the upload's row that are not in the list yet.
    pub(crate) row: Vec<u16>,
    /// `GP0(E1h)` to `GP0(E6h)`, without the command.
    pub(crate) settings: [u32; 6],
    pub(crate) irq: bool,
    /// `GP1(04h)`.
    pub(crate) direction: u32,
    /// What the data port reads when there is no picture to read.
    pub(crate) latch: u32,
    /// What is to be drawn. It is empty whenever a state can be saved.
    #[serde(skip)]
    pub(crate) commands: Vec<Command>,
    /// A picture is about to be read, so video memory has to be up to date.
    #[serde(skip)]
    pub(crate) reads: bool,
}

/// A place in video memory.
fn place_of(word: u32) -> [u32; 2] {
    [word & 0x3FF, word >> 16 & 0x1FF]
}

/// The size of a picture or a copy: 0 is the largest.
fn size_of(word: u32) -> [u32; 2] {
    [(word.wrapping_sub(1) & 0x3FF) + 1, ((word >> 16).wrapping_sub(1) & 0x1FF) + 1]
}

/// The number in the lowest 11 bits, which has a sign.
fn signed_11(word: u32) -> i32 {
    (word << 21) as i32 >> 21
}

/// The upper 5 bits of each colour, as in video memory.
fn color_15(word: u32) -> u16 {
    (word >> 3 & 0x1F | word >> 6 & 0x3E0 | word >> 9 & 0x7C00) as u16
}

impl Gpu {
    /// Whether there is work for the renderer.
    #[inline]
    pub(crate) fn has_work(&self) -> bool {
        !self.commands.is_empty() || self.reads
    }

    /// Whether it wants the DMA channel to go on, whichever way that goes.
    pub(crate) fn ready(&self) -> bool {
        match self.direction {
            0 => false,
            1 => self.queue.len() < QUEUE,
            2 => self.takes_block(),
            _ => self.download.running(),
        }
    }

    fn takes_block(&self) -> bool {
        // A polygon or line is on its way from its first word on (psx-spx).
        let begun = self.needs != 0 && matches!(self.packet[0] >> 29, 1 | 2);
        self.done_at.is_none() && !begun && self.points == Points::None && !self.download.running()
    }

    pub(crate) fn status(&self, video: &Video) -> u32 {
        let settings = &self.settings;
        let reading = self.download.running();
        let idle = self.takes_block() && self.needs == 0 && !self.upload.running();
        let bit = |on: bool, bit: u32| if on { bit } else { 0 };
        settings[PAGE] & 0x7FF
            | settings[MASK] << 11
            | video.status()
            | u32::from(self.irq) << 24
            | bit(self.ready(), WANTS_TRANSFER)
            | bit(idle, IDLE)
            | bit(reading, CAN_BE_READ)
            | bit(self.takes_block(), TAKES_BLOCK)
            | self.direction << 29
    }

    /// The data port, 1F801810h.
    pub(crate) fn read_data(&mut self, vram: &Vram) -> u32 {
        // A picture asked for within this very instruction is not there yet.
        if !self.download.running() || self.reads {
            return self.latch;
        }
        let mut pixel = || {
            let Picture { x, y, width, pixels, done } = self.download;
            // **A choice:** half a word too many reads 0.
            if done == pixels {
                return 0;
            }
            self.download.done += 1;
            u32::from(vram.get(x + done % width, y + done / width))
        };
        pixel() | pixel() << 16
    }

    /// A word for the data port at `clock`, which moves on if the word has to wait
    /// for room in the queue. No word is lost. Returns whether the chip asked for
    /// the interrupt.
    pub(crate) fn write_data(&mut self, clock: &mut u64, word: u32) -> bool {
        let mut asked = self.advance(*clock);
        while let Some(done) = self.done_at.filter(|_| self.queue.len() >= QUEUE) {
            *clock = done;
            asked |= self.advance(done);
        }
        if self.done_at.is_some() {
            self.queue.push_back(word);
            asked
        } else {
            self.accept(*clock, word) || asked
        }
    }

    /// Goes on to `clock`: drawings end, and the chip takes what waited for that.
    /// Returns whether it asked for the interrupt.
    pub(crate) fn advance(&mut self, clock: u64) -> bool {
        let mut asked = false;
        while let Some(done) = self.done_at.filter(|&done| done <= clock) {
            self.done_at = None;
            while self.done_at.is_none() {
                let Some(word) = self.queue.pop_front() else {
                    break;
                };
                asked |= self.accept(done, word);
            }
        }
        asked
    }

    /// Takes a word at `clock`, and is busy from then on if that makes it draw.
    fn accept(&mut self, clock: u64, word: u32) -> bool {
        let before = self.commands.len();
        let asked = self.take(word);
        let cycles: u64 = self.commands[before..].iter().map(cost::cost).sum();
        if cycles != 0 {
            self.done_at = Some(clock + cycles);
        }
        asked
    }

    /// Returns whether the word asked for the interrupt.
    fn take(&mut self, word: u32) -> bool {
        if self.upload.running() {
            self.upload_pixel(word as u16);
            self.upload_pixel((word >> 16) as u16);
        } else if self.needs != 0 {
            self.packet[self.received as usize] = word;
            self.received += 1;
            self.needs -= 1;
            if self.needs == 0 {
                self.run();
            }
        } else if self.points != Points::None {
            self.next_point(word);
        } else {
            return self.begin(word);
        }
        false
    }

    /// The first word of a command.
    fn begin(&mut self, word: u32) -> bool {
        let has = |bit: u32| u32::from(word & bit != 0);
        let (shaded, textured) = (has(SHADED), has(TEXTURED));
        self.needs = match word >> 29 {
            0 if word >> 24 == 0x02 => 2,
            0 => {
                let asks = word >> 24 == 0x1F && !self.irq;
                self.irq |= asks;
                return asks;
            }
            // The first colour is in the command.
            1 => {
                let corners = 3 + has(FOUR_CORNERS);
                corners * (1 + textured) + (corners - 1) * shaded
            }
            2 => 2 + shaded,
            // Bits 27 and 28 are the size, sent only when they are 0.
            3 => 1 + textured + u32::from(word >> 27 & 3 == 0),
            4 => 3,
            5 | 6 => 2,
            _ => {
                if let Some(at) = (word >> 24).checked_sub(0xE1).filter(|&at| at < 6) {
                    self.settings[at as usize] = word & KEPT[at as usize];
                }
                0
            }
        };
        self.packet[0] = word;
        self.received = 1;
        false
    }

    /// A command has all its words.
    fn run(&mut self) {
        let [command, first, second, third, ..] = self.packet;
        match command >> 29 {
            0 => {
                // In steps of 16 pixels. Here a size of 0 is none.
                let [x, y] = place_of(first);
                let (width, height) = ((second & 0x3FF).next_multiple_of(16), second >> 16 & 0x1FF);
                if width != 0 && height != 0 {
                    let (x, color) = (x & !0xF, color_15(command));
                    self.commands.push(Command::Fill { x, y, width, height, color });
                }
            }
            1 => self.polygon(),
            2 => {
                self.line();
                if command & MANY_POINTS != 0 {
                    self.points = Points::PointOrEnd;
                }
            }
            3 => self.rectangle(),
            4 => {
                let [width, height] = size_of(third);
                let (from, to, mask) = (place_of(first), place_of(second), self.mask());
                self.commands.push(Command::Copy { from, to, width, height, mask });
            }
            5 => self.upload = Picture::new(first, second),
            _ => {
                self.download = Picture::new(first, second);
                self.reads = true;
            }
        }
    }

    fn mask(&self) -> Mask {
        Mask { set: self.settings[MASK] & 1 != 0, keep: self.settings[MASK] & 2 != 0 }
    }

    /// The point of a word, with the drawing offset. The sum has no limit of its
    /// own (nugget `cull-disambiguation`).
    fn point(&self, word: u32) -> (i32, i32) {
        let offset = self.settings[OFFSET];
        (signed_11(word) + signed_11(offset), signed_11(word >> 16) + signed_11(offset >> 11))
    }

    fn corner(&self, color: u32, point: u32, texel: u32) -> Corner {
        let (x, y) = self.point(point);
        let [red, green, blue, _] = color.to_le_bytes();
        let [u, v, ..] = texel.to_le_bytes();
        Corner { x, y, color: [red, green, blue], texel: [u, v] }
    }

    /// How a shape is painted. `table` is the upper half of its first texel word.
    fn paint(&self, command: u32, table: Option<u32>, dither: bool) -> Paint {
        let [page, window, start, end, ..] = self.settings;
        let edges = |word: u32| [word & 0x3FF, word >> 10 & 0x3FF].map(|edge| edge as i32);
        let ([left, top], [right, bottom]) = (edges(start), edges(end));
        let texture = table.map(|table| {
            let [clear_x, clear_y, set_x, set_y] =
                [0, 5, 10, 15].map(|shift| (window >> shift & 0x1F) as u8 * 8);
            Texture {
                page: [(page & 0xF) * 64, (page >> 4 & 1) * 256],
                depth: match page >> 7 & 3 {
                    0 => Depth::Four,
                    1 => Depth::Eight,
                    _ => Depth::Fifteen,
                },
                table: [(table & 0x3F) * 16, table >> 6 & 0x1FF],
                clear: [clear_x, clear_y],
                set: [set_x & clear_x, set_y & clear_y],
                raw: command & RAW != 0,
            }
        });
        let blend = [Blend::Average, Blend::Add, Blend::Subtract, Blend::AddQuarter];
        Paint {
            area: Area { left, top, right, bottom },
            texture,
            blend: (command & SEMI_TRANSPARENT != 0).then_some(blend[page as usize >> 5 & 3]),
            dither: dither && page & DITHER != 0,
            mask: self.mask(),
        }
    }

    fn polygon(&mut self) {
        let command = self.packet[0];
        let has = |bit: u32| command & bit != 0;
        let mut words = self.packet[1..].iter().copied();
        let mut next = || words.next().unwrap_or(0);
        let mut corners = [Corner::default(); 4];
        // The upper halves of the texel words: the colour table and the page.
        let mut extra = [0; 4];
        let count = if has(FOUR_CORNERS) { 4 } else { 3 };
        for i in 0..count {
            let color = if i == 0 || !has(SHADED) { command } else { next() };
            let point = next();
            let texel = if has(TEXTURED) { next() } else { 0 };
            corners[i] = self.corner(color, point, texel);
            extra[i] = texel >> 16;
        }
        if has(TEXTURED) {
            let page = &mut self.settings[PAGE];
            *page = *page & !POLYGON_PAGE | extra[1] & POLYGON_PAGE;
        }
        let shaded = has(SHADED);
        let table = has(TEXTURED).then_some(extra[0]);
        let paint = self.paint(command, table, shaded || has(TEXTURED));
        for corners in corners[..count].array_windows::<3>() {
            if [(0, 1), (1, 2), (2, 0)].iter().all(|&(a, b)| fits(&corners[a], &corners[b])) {
                self.commands.push(Command::Triangle { corners: *corners, shaded, paint });
            }
        }
    }

    /// Draws a line from the packet and leaves its end there as the next start.
    fn line(&mut self) {
        let [command, start, second, third, ..] = self.packet;
        let (color, end) = if command & SHADED != 0 { (second, third) } else { (command, second) };
        let ends = [self.corner(command, start, 0), self.corner(color, end, 0)];
        if fits(&ends[0], &ends[1]) {
            let paint = self.paint(command, None, true);
            self.commands.push(Command::Line { ends, paint });
        }
        self.packet[0] = command & 0xFF00_0000 | color & 0x00FF_FFFF;
        self.packet[1] = end;
    }

    /// A word of a line of many points, behind the second.
    fn next_point(&mut self, word: u32) {
        let shaded = self.packet[0] & SHADED != 0;
        if self.points == Points::PointOrEnd {
            if word & 0xF000_F000 == 0x5000_5000 {
                self.points = Points::None;
                return;
            }
            self.packet[2] = word;
            if shaded {
                self.points = Points::Point;
                return;
            }
        } else {
            self.packet[3] = word;
            self.points = Points::PointOrEnd;
        }
        self.line();
    }

    fn rectangle(&mut self) {
        let command = self.packet[0];
        let textured = command & TEXTURED != 0;
        let texel = if textured { self.packet[2] } else { 0 };
        let [width, height] = match command >> 27 & 3 {
            0 => {
                let size = self.packet[2 + usize::from(textured)];
                [size & 0x3FF, size >> 16 & 0x1FF]
            }
            1 => [1; 2],
            2 => [8; 2],
            _ => [16; 2],
        };
        if width != 0 && height != 0 {
            let at = self.corner(command, self.packet[1], texel);
            let paint = self.paint(command, textured.then_some(texel >> 16), false);
            let flip = [12, 13].map(|bit| self.settings[PAGE] >> bit & 1 != 0);
            self.commands.push(Command::Rectangle { at, width, height, flip, paint });
        }
    }

    fn upload_pixel(&mut self, pixel: u16) {
        // The last word of an odd number of pixels is only half used.
        if self.upload.running() {
            self.row.push(pixel);
            self.upload.done += 1;
            if self.upload.done.is_multiple_of(self.upload.width) {
                self.end_row();
            }
        }
    }

    /// Puts the pixels that have come into the list.
    fn end_row(&mut self) {
        if self.row.is_empty() {
            return;
        }
        let pixels = std::mem::take(&mut self.row);
        let Picture { x, y, width, done, .. } = self.upload;
        let y = y + (done - 1) / width;
        self.commands.push(Command::Write { x, y, pixels, mask: self.mask() });
    }

    /// A command for the control port that is not about the screen, 1F801814h.
    /// `command` is below 40h.
    pub(crate) fn control(&mut self, command: u32, value: u32) {
        match command {
            0x00 | 0x01 => {
                // What has come of a picture stays.
                self.end_row();
                let commands = std::mem::take(&mut self.commands);
                let Self { settings, irq, direction, latch, .. } = *self;
                *self = Self { latch, commands, ..Self::default() };
                if command == 0x01 {
                    (self.settings, self.irq, self.direction) = (settings, irq, direction);
                }
            }
            0x02 => self.irq = false,
            0x04 => self.direction = value & 3,
            0x10..=0x1F => match value & 0xF {
                at @ 2..=5 => self.latch = self.settings[at as usize - 1],
                7 => self.latch = VERSION,
                8 => self.latch = 0,
                // The rest leave the old value.
                _ => {}
            },
            _ => {}
        }
    }
}

/// Whether the edge between two corners is short enough to be drawn.
fn fits(a: &Corner, b: &Corner) -> bool {
    (a.x - b.x).abs() <= LONGEST_EDGE[0] && (a.y - b.y).abs() <= LONGEST_EDGE[1]
}

#[cfg(test)]
mod tests;
