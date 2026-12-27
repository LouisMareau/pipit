//! The interrupt controller. No device requests an interrupt at this stage.

use serde::{Deserialize, Serialize};

/// Eleven sources exist (psx-spx).
const SOURCES: u32 = 0x7FF;

#[derive(Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Irq {
    /// `I_STAT`, 1F801070h: which sources have asked.
    pub(crate) stat: u32,
    /// `I_MASK`, 1F801074h: which may interrupt the processor.
    pub(crate) mask: u32,
}

impl Irq {
    /// A device asks for interrupt `source`, 0 to 10.
    pub fn request(&mut self, source: u32) {
        self.stat |= 1 << source & SOURCES;
    }

    /// The line to the processor. It follows both registers at once (nugget
    /// `cop0-sr`).
    #[inline]
    pub fn line(&self) -> bool {
        self.stat & self.mask != 0
    }

    /// The upper bits are leftovers of the bus on a console, 0 here.
    pub(crate) fn read(&self, mask: bool) -> u32 {
        if mask {
            self.mask
        } else {
            self.stat
        }
    }

    /// Writing 0 to a bit of `I_STAT` takes the request back; 1 leaves it.
    pub(crate) fn write(&mut self, mask: bool, value: u32) {
        if mask {
            self.mask = value & SOURCES;
        } else {
            self.stat &= value;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_follows_requests_mask_and_acknowledge() {
        let mut irq = Irq::default();
        irq.request(3);
        assert!(!irq.line(), "masked");
        irq.write(true, 1 << 3 | 1 << 4);
        assert!(irq.line());
        irq.write(false, !(1 << 4));
        assert!(irq.line(), "another source was acknowledged");
        irq.write(false, !(1 << 3));
        assert!(!irq.line());
        irq.write(false, 0xFFFF_FFFF);
        assert_eq!(irq.read(false), 0, "writing 1 requests nothing");
        irq.write(true, 0xFFFF_FFFF);
        assert_eq!(irq.read(true), 0x7FF);
    }
}
