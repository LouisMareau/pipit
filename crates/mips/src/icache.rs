//! The instruction cache: 256 lines of four words, each line with one tag.
//! There is no data cache on a PlayStation.
//!
//! Stores and DMA never touch it, so a program that changes its own code keeps
//! running the old one until it clears the line. It does that by isolating the
//! cache (a bit in the status register): loads and stores then reach the cache
//! instead of memory.

use crate::{BusError, BCC_ICACHE, BCC_REFILL, BCC_TAG};
use pipit_common::snapshot;
use serde::{Deserialize, Serialize};

const LINES: usize = 256;

/// The address bits a tag holds. Bits 12-28 are the physical page. Bit 29 is
/// here because a tag written through A0000000h does not match the same address
/// at 80000000h (nugget `bcc-store`, five models), while 00000000h and 80000000h
/// do match each other (nugget `aliases`).
const PAGE: u32 = 0x3FFF_F000;
/// One valid bit for each word of the line.
const VALID: u32 = 0xF;
/// In a tag read back by a program: the page is the one asked for (psx-spx).
const MATCH: u32 = 1 << 4;

#[repr(C)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ICache {
    /// The page in bits 12-29, the valid bits in bits 0-3.
    #[serde(with = "snapshot::array")]
    pub tags: [u32; LINES],
    /// Four words a line.
    #[serde(with = "snapshot::array")]
    pub code: [u32; LINES * 4],
}

impl Default for ICache {
    fn default() -> Self {
        Self { tags: [0; LINES], code: [0; LINES * 4] }
    }
}

#[inline]
fn line(addr: u32) -> usize {
    (addr >> 4) as usize % LINES
}

#[inline]
fn word(addr: u32) -> usize {
    (addr >> 2) as usize % (LINES * 4)
}

impl ICache {
    /// Whether code at `addr` goes through the cache. The regions other than
    /// 00000000h and 80000000h never do; without that limit an address such as
    /// 40000000h could hit a line that belongs to RAM.
    #[inline]
    pub(crate) fn covers(addr: u32, bcc: u32) -> bool {
        bcc & BCC_ICACHE != 0 && matches!(addr >> 29, 0 | 4)
    }

    /// The instruction at `addr`, from the cache or, on a miss, through `fetch`,
    /// which is asked for the words from this one to the end of the line and says
    /// how many it delivered.
    #[inline]
    pub(crate) fn fetch(
        &mut self,
        addr: u32,
        bcc: u32,
        fetch: impl FnOnce(u32, &mut [u32; 4]) -> Result<u32, BusError>,
    ) -> Result<u32, BusError> {
        let first = addr >> 2 & 3;
        let tag = self.tags[line(addr)];
        let same_page = (tag ^ addr) & PAGE == 0;
        if same_page && tag >> first & 1 != 0 {
            return Ok(self.code[word(addr)]);
        }
        // The two-word setting only shortens a fill from the start of the line (psx-spx).
        let want = if first == 0 && bcc & BCC_REFILL == 0 { 2 } else { 4 - first };
        let mut words = [0; 4];
        let count = fetch(want, &mut words)?.clamp(1, want);
        let mut valid = 0;
        for i in 0..count {
            self.code[word(addr) + i as usize] = words[i as usize];
            valid |= 1 << (first + i);
        }
        // Words already there stay valid (nugget `late_entry_keeps_earlier_words`).
        let kept = if same_page { tag & VALID } else { 0 };
        self.tags[line(addr)] = addr & PAGE | kept | valid;
        Ok(words[0])
    }

    /// The instruction a fetch from `addr` would find here, if any. Changes nothing;
    /// for tools that show what the processor runs.
    pub fn peek(&self, addr: u32, bcc: u32) -> Option<u32> {
        let tag = self.tags[line(addr)];
        let hit = (tag ^ addr) & PAGE == 0 && tag >> (addr >> 2 & 3) & 1 != 0;
        (Self::covers(addr, bcc) && hit).then(|| self.code[word(addr)])
    }

    /// A load with the cache isolated: the tag with cache control bit 2 set, else
    /// the code word. Bits 5-31 of a tag read 0 (nugget `bcc-store`).
    pub(crate) fn isolated_read(&self, addr: u32, bcc: u32) -> u32 {
        if bcc & BCC_TAG == 0 {
            return self.code[word(addr)];
        }
        let tag = self.tags[line(addr)];
        let matches = if (tag ^ addr) & PAGE == 0 { MATCH } else { 0 };
        tag & VALID | matches
    }

    /// A store with the cache isolated. A tag takes its valid bits from the value
    /// and its page from the address. Byte and halfword stores write a tag like a
    /// word store does (nugget `bcc-store`), and replace all of a code word
    /// (nugget `isc-bus`), both measured on consoles.
    ///
    /// Known difference: with cache control bits 11 and 2 clear, `isc-bus` measured
    /// on five consoles that these stores leave the cache untouched. Here they
    /// still write the code word.
    pub(crate) fn isolated_write(&mut self, addr: u32, bcc: u32, value: u32) {
        if bcc & BCC_TAG == 0 {
            self.code[word(addr)] = value;
        } else {
            self.tags[line(addr)] = addr & PAGE | value & VALID;
        }
    }

    /// Makes every word invalid, as the console's own flush call does.
    pub fn invalidate(&mut self) {
        self.tags = [0; LINES];
    }
}
