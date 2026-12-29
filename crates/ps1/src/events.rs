//! What happens beside the processor, in the order of its time, and which device
//! is connected to which counter and DMA channel.
//!
//! The processor's cycle count is the only clock. Each part says when something
//! next happens in it. The processor runs up to the first of these, and what is
//! due is then dealt with at its own time, not at the time the processor got to.

use crate::dma::{self, Dma, LIST_END};
use crate::gpu::Renderer;
use crate::memory::{Bus, RAM_SIZE, RAM_WINDOW};
use crate::timers;
use crate::video::Video;
use serde::{Deserialize, Serialize};

/// Interrupt sources (psx-spx). The counters have three from `COUNTER` on.
const VBLANK: u32 = 0;
const GRAPHICS: u32 = 1;
const TRANSFER: u32 = 3;
const COUNTER: u32 = 4;
const PORT: u32 = 7;

/// DMA channels (psx-spx): 0 and 1 are the video decoder's, 3 the disc's, 4 the
/// sound's and 5 the parallel port's.
const GRAPHICS_CHANNEL: usize = 2;
pub(crate) const CLEAR_LIST: usize = 6;
/// Cycles for each word on each channel, with the timing start-up code sets
/// (psx-spx).
const WORD_COST: [u64; 7] = [1, 1, 1, 24, 4, 20, 1];

/// For the channel that clears the list only bits 24, 28 and 30 of its control
/// can be written, and bit 1 (downwards) is always set (psx-spx).
const CLEAR_LIST_CONTROL: u32 = 0x5100_0000;
const CLEAR_LIST_FIXED: u32 = 1 << 1;

/// When something next happens, `u64::MAX` for never.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Due {
    pub(crate) video: u64,
    pub(crate) timers: u64,
    pub(crate) dma: u64,
    pub(crate) port: u64,
}

impl Due {
    #[inline]
    pub(crate) fn first(&self) -> u64 {
        self.small().min(self.dma)
    }

    /// The first of all that takes no time from the processor.
    #[inline]
    fn small(&self) -> u64 {
        self.video.min(self.timers).min(self.port)
    }
}

/// The value of the control register of the channel that clears the list.
pub(crate) fn clear_list_control(value: u32) -> u32 {
    value & CLEAR_LIST_CONTROL | CLEAR_LIST_FIXED
}

/// Counter 0 has the dots for its other clock and is gated by horizontal
/// blanking, counter 1 the lines and vertical blanking, and counter 2 an eighth
/// of the processor's clock and no gate (psx-spx).
impl timers::Clocks for Video {
    fn ticks(&self, counter: usize, mode: u32, clock: u64) -> u64 {
        match (counter, mode >> 8 & 3) {
            (0, 1 | 3) => self.dots_at(clock),
            (1, 1 | 3) => self.lines,
            // **A choice:** the divider runs on whatever is written.
            (2, 2 | 3) => clock / 8,
            _ => clock,
        }
    }

    fn clock_of(&self, counter: usize, mode: u32, count: u64) -> u64 {
        match (counter, mode >> 8 & 3) {
            (0, 1 | 3) => self.clock_of_dot(count),
            (1, 1 | 3) if count <= self.lines => self.line_at,
            (1, 1 | 3) => u64::MAX,
            (2, 2 | 3) => count * 8,
            _ => count,
        }
    }

    fn blank(&self, counter: usize) -> Option<bool> {
        match counter {
            0 => Some(self.hblank),
            1 => Some(self.vblank),
            _ => None,
        }
    }
}

impl dma::Host for Bus {
    fn ready(&self, channel: usize) -> bool {
        match channel {
            GRAPHICS_CHANNEL => self.gpu.ready(),
            // It has no device, so it runs only when told not to wait.
            CLEAR_LIST => false,
            // **Placeholder:** the devices that are not built take everything.
            _ => true,
        }
    }

    fn give(&mut self, channel: usize, clock: &mut u64, word: u32) {
        if channel == GRAPHICS_CHANNEL && self.gpu.write_data(clock, word) {
            self.irq.request(GRAPHICS);
        }
    }

    fn take(&mut self, channel: usize, below: u32) -> Option<u32> {
        match channel {
            GRAPHICS_CHANNEL => Some(self.gpu.read_data(&self.vram)),
            CLEAR_LIST => Some(below),
            // **Placeholder:** the devices that are not built send nothing.
            _ => None,
        }
    }

    /// 17 cycles for 16 words where memory sets the pace (psx-spx; nugget
    /// `priority` measured 4,358 for 4,096).
    fn cost(&self, channel: usize, words: u32) -> u64 {
        let words = u64::from(words);
        let memory = if WORD_COST[channel] == 1 { words / 16 } else { 0 };
        words * WORD_COST[channel] + memory
    }

    fn reaches(&self, address: u32) -> bool {
        address < RAM_WINDOW || self.has_second_bank()
    }

    fn load(&self, address: u32) -> u32 {
        if address < RAM_WINDOW {
            self.ram_word(address as usize % RAM_SIZE)
        } else {
            u32::MAX
        }
    }

    fn store(&mut self, address: u32, word: u32) {
        if address < RAM_WINDOW {
            self.write_ram(address as usize % RAM_SIZE, 4, word);
        }
    }
}

impl Bus {
    /// Draws what was sent to the graphics chip. It has to happen before anyone
    /// can read a picture back.
    #[inline]
    pub(crate) fn draw<R: Renderer>(&mut self, renderer: &mut R) {
        if !self.gpu.has_work() {
            return;
        }
        for command in self.gpu.commands.drain(..) {
            renderer.draw(&mut self.vram, &command);
        }
        if std::mem::take(&mut self.gpu.reads) {
            renderer.sync(&mut self.vram);
        }
    }

    /// Deals with everything due by `clock`, which a transfer moves on. Between
    /// two slices of a transfer it returns, so that an instruction can run.
    ///
    /// At the same time the screen goes first, then the counters, the controller
    /// port, transfers and the graphics chip.
    #[inline]
    pub(crate) fn run_events<R: Renderer>(&mut self, clock: &mut u64, renderer: &mut R) {
        while self.first_event() <= *clock {
            let (small, drawn) = (self.due.small(), self.drawn_at());
            if small <= self.due.dma && small <= drawn {
                self.small_event(small);
            } else if self.due.dma <= drawn {
                self.slice(clock);
            } else {
                self.drawing_done(drawn);
            }
            // The next can be a transfer that reads what this one had drawn.
            self.draw(renderer);
        }
    }

    /// When something next happens beside the processor.
    #[inline]
    pub(crate) fn first_event(&self) -> u64 {
        self.due.first().min(self.drawn_at())
    }

    /// When the graphics chip is done with its drawing, `u64::MAX` without one.
    #[inline]
    fn drawn_at(&self) -> u64 {
        self.gpu.done_at.unwrap_or(u64::MAX)
    }

    /// Brings all but the transfers up to `clock`, before a register is used.
    #[inline]
    pub(crate) fn catch_up(&mut self, clock: u64) {
        loop {
            let (small, drawn) = (self.due.small(), self.drawn_at());
            if small.min(drawn) > clock {
                return;
            }
            if small <= drawn {
                self.small_event(small);
            } else {
                self.drawing_done(drawn);
            }
        }
    }

    /// Has the graphics chip draw all that waits, whatever the time.
    #[cold]
    pub(crate) fn finish_drawing<R: Renderer>(&mut self, renderer: &mut R) {
        self.drawing_done(u64::MAX);
        self.draw(renderer);
    }

    fn drawing_done(&mut self, at: u64) {
        if self.gpu.advance(at) {
            self.irq.request(GRAPHICS);
        }
        self.transfers_changed(at);
    }

    /// Does what is first at `at`, the time of [`Due::small`].
    fn small_event(&mut self, at: u64) {
        if self.due.video.min(self.due.timers) <= at {
            self.screen_and_counters(at);
        } else {
            let asked = self.port.step(at, &mut self.cards);
            self.port_changed(asked);
        }
    }

    /// The controller port did something, and may have asked for its interrupt.
    fn port_changed(&mut self, asked: bool) {
        if asked {
            self.irq.request(PORT);
        }
        self.due.port = self.port.next_event();
    }

    /// Writes the part `bits` of a word of the controller port.
    pub(crate) fn write_port(&mut self, clock: u64, offset: u32, bits: u32, word: u32) {
        let asked = self.port.write(clock, offset, bits, word);
        self.port_changed(asked);
    }

    /// Does what the screen or a counter has at `at`, the first of the two.
    fn screen_and_counters(&mut self, at: u64) {
        if self.due.video <= at {
            // The counters see the screen as it was up to now, and then the change.
            self.advance_counters(at);
            let happened = self.video.step(at);
            if happened.vblank {
                self.irq.request(VBLANK);
            }
            self.timers.signal(at, &self.video);
            self.due.video = self.video.next_event();
        }
        self.advance_counters(at);
        self.due.timers = self.timers.next_event(&self.video);
    }

    pub(crate) fn advance_counters(&mut self, clock: u64) {
        let asked = self.timers.advance(clock, &self.video);
        for n in (0..32).filter(|n| asked >> n & 1 != 0) {
            self.irq.request(COUNTER + n);
        }
    }

    fn slice(&mut self, clock: &mut u64) {
        let mut dma: Dma<7> = std::mem::take(&mut self.dma);
        if dma.slice(clock, self) {
            self.irq.request(TRANSFER);
        }
        self.dma = dma;
        self.transfers_changed(*clock);
    }

    /// A channel or the graphics chip may have become ready, or not be any more.
    pub(crate) fn transfers_changed(&mut self, clock: u64) {
        self.due.dma = self.dma.next_event(self).max(clock);
    }

    pub(crate) fn write_dma(&mut self, clock: u64, offset: u32, value: u32) {
        let clear_list = (CLEAR_LIST as u32) << 4;
        let value = match offset.checked_sub(clear_list) {
            Some(0x8 | 0xC) => clear_list_control(value),
            _ => value,
        };
        if self.dma.write(offset, value) {
            self.irq.request(TRANSFER);
        }
        self.transfers_changed(clock);
    }

    pub(crate) fn read_timers(&mut self, clock: u64, offset: u32) -> u32 {
        self.advance_counters(clock);
        self.timers.read(offset, clock, &self.video)
    }

    pub(crate) fn write_timers(&mut self, clock: u64, offset: u32, value: u32) {
        self.advance_counters(clock);
        self.timers.write(offset, value, clock, &self.video);
        self.due.timers = self.timers.next_event(&self.video);
    }

    pub(crate) fn read_gpu(&mut self, clock: u64, status: bool) -> u32 {
        if status {
            return self.gpu.status(&self.video);
        }
        let word = self.gpu.read_data(&self.vram);
        self.transfers_changed(clock);
        word
    }

    /// `clock` moves on if the processor has to wait for the chip.
    pub(crate) fn write_gpu(&mut self, clock: &mut u64, control: bool, word: u32) {
        if control {
            // The commands are there four times over (psx-spx).
            let command = word >> 24 & 0x3F;
            self.gpu.control(command, word);
            if matches!(command, 0x00 | 0x03 | 0x05..=0x08) {
                // The dots change their length here, so the counters go first.
                self.advance_counters(*clock);
                self.video.sync(*clock);
                if command == 0 {
                    self.video.reset();
                } else {
                    self.video.set(command, word);
                }
                self.due.video = self.video.next_event();
                self.due.timers = self.timers.next_event(&self.video);
            }
        } else if self.gpu.write_data(clock, word) {
            self.irq.request(GRAPHICS);
        }
        self.transfers_changed(*clock);
    }
}

/// The controller after a reset, with the fixed bits of the last channel.
pub(crate) fn new_dma() -> Dma<7> {
    let mut dma = Dma::default();
    dma.channels[CLEAR_LIST].control = CLEAR_LIST_FIXED;
    dma
}

const _: () = assert!(LIST_END >= RAM_WINDOW, "the end of a list is no address in RAM");
