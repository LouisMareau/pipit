//! The DMA controller's registers.
//!
//! Only channel 6 moves data at this stage: it writes the empty list the
//! graphics commands are later sorted into, and `memory.rs` does the writing.
//! **Placeholder:** the other channels say they are done at once and move
//! nothing, and no DMA interrupt is raised. The card for pictures, timers and
//! memory transfers replaces that.

use serde::{Deserialize, Serialize};

/// The channel that clears the graphics list.
const CLEAR_LIST: usize = 6;
/// Channel control: running (24), and start without waiting for the device (28).
const START: u32 = 1 << 24;
const FORCE: u32 = 1 << 28;
/// The control bits that exist (psx-spx): 0, 1, 8-10, 16-18, 20-22, 24, 28-30.
const CONTROL: u32 = 0x7177_0703;
/// For channel 6 only 24, 28 and 30 can be written, and bit 1 (downwards) is
/// always set (psx-spx).
const CONTROL_6: u32 = 0x5100_0000;
const DOWNWARDS: u32 = 1 << 1;
/// Addresses are 24 bits; this one also ends a list (psx-spx).
pub(crate) const LIST_END: u32 = 0x00FF_FFFF;
/// The interrupt register's writable settings: 0-6, 15-23 (psx-spx). Its flags,
/// 24-31, stay 0 because nothing here raises them.
const INTERRUPT: u32 = 0x00FF_807F;

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Channel {
    pub(crate) address: u32,
    pub(crate) count: u32,
    pub(crate) control: u32,
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
pub struct Dma {
    pub(crate) channels: [Channel; 7],
    /// `DPCR`: a priority and an on switch for each channel.
    pub(crate) enable: u32,
    /// `DICR`.
    pub(crate) interrupt: u32,
}

impl Default for Dma {
    fn default() -> Self {
        let mut channels = [Channel::default(); 7];
        channels[CLEAR_LIST].control = DOWNWARDS;
        // The value of DPCR after a reset (psx-spx): all off, priorities in order.
        Self { channels, enable: 0x0765_4321, interrupt: 0 }
    }
}

/// A list for `memory.rs` to write, from `address` downwards.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ClearList {
    pub(crate) address: u32,
    pub(crate) words: u32,
}

impl Dma {
    /// `offset` is a multiple of 4, from 1F801080h.
    pub(crate) fn read(&self, offset: u32) -> u32 {
        match (offset >> 4, offset & 0xC) {
            (7, 0) => self.enable,
            (7, 4) => self.interrupt,
            // Two registers of unknown use, 0 here.
            (7, _) => 0,
            (n, 0) => self.channels[n as usize].address,
            (n, 4) => self.channels[n as usize].count,
            // The control register is there twice (psx-spx).
            (n, _) => self.channels[n as usize].control,
        }
    }

    /// Writes a whole register, and returns the list to clear if that started it.
    pub(crate) fn write(&mut self, offset: u32, value: u32) -> Option<ClearList> {
        match (offset >> 4, offset & 0xC) {
            (7, 0) => self.enable = value,
            (7, 4) => self.interrupt = value & INTERRUPT,
            (7, _) => {}
            (n, 0) => self.channels[n as usize].address = value & 0x00FF_FFFF,
            (n, 4) => self.channels[n as usize].count = value,
            (n, _) if n as usize == CLEAR_LIST => {
                self.channels[CLEAR_LIST].control = value & CONTROL_6 | DOWNWARDS;
            }
            (n, _) => self.channels[n as usize].control = value & CONTROL,
        }
        let mut list = None;
        for (n, channel) in self.channels.iter_mut().enumerate() {
            let enabled = self.enable >> (4 * n + 3) & 1 != 0;
            if !enabled || channel.control & START == 0 {
                continue;
            }
            channel.control &= !(START | FORCE);
            if n == CLEAR_LIST {
                // A count of 0 means 10000h (psx-spx).
                let words = match channel.count & 0xFFFF {
                    0 => 0x1_0000,
                    words => words,
                };
                list = Some(ClearList { address: channel.address & !3, words });
            }
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_6_starts_when_enabled_and_is_done_at_once() {
        let mut dma = Dma::default();
        assert_eq!(dma.write(0x60, 0x1234), None);
        assert_eq!(dma.write(0x64, 0), None);
        assert_eq!(dma.write(0x68, 0x1100_0002), None, "switched off");
        assert_eq!(dma.read(0x68), 0x1100_0002, "it waits");
        let list = dma.write(0x70, 1 << 27);
        assert_eq!(list, Some(ClearList { address: 0x1234, words: 0x1_0000 }));
        assert_eq!((dma.read(0x68), dma.read(0x6C)), (2, 2));
        assert_eq!(dma.write(0x70, 1 << 27), None, "only once");
    }

    #[test]
    fn other_channels_finish_without_doing_anything() {
        let mut dma = Dma::default();
        dma.write(0x70, 0x0888_8888);
        for n in 0..6 {
            assert_eq!(dma.write(n << 4 | 8, 0x1100_0201), None);
            assert_eq!(dma.read(n << 4 | 8), 0x201);
        }
    }
}
