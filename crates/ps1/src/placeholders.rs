//! What stands in for devices that are not built yet, so that a program touching
//! them goes on instead of getting a bus error or waiting for ever. Each has a
//! card that replaces it, and none may be adjusted to make a test pass.

use serde::{Deserialize, Serialize};

/// Reads a word of a device that is not built. Writes to them are ignored.
///
/// - Graphics, 1F801810h-1F801817h (the card for pictures, timers and memory
///   transfers): the status at 1F801814h always says "ready", for commands (bit
///   26), for reading (27) and for DMA (28); programs wait for these.
/// - Timers, 1F801100h (the same card); controller and serial ports, 1F801040h;
///   CD-ROM, 1F801800h; video decoder, 1F801820h; sound, 1F801C00h (their own
///   cards): 0.
pub(crate) fn read(offset: u32) -> u32 {
    if offset == 0x814 {
        1 << 26 | 1 << 27 | 1 << 28
    } else {
        0
    }
}

/// The start-up ROM: zeros, except the instructions "return" and "no operation"
/// at BFC10000h. nugget's `icache` looks for that pair to see whether code in ROM
/// is cached. They are ordinary opcodes, not taken from any BIOS.
pub(crate) fn rom() -> Box<[u8; crate::memory::ROM_SIZE]> {
    let mut rom = crate::memory::zeroed();
    rom[0x1_0000..0x1_0004].copy_from_slice(&0x03E0_0008u32.to_le_bytes());
    rom
}

/// Coprocessor 2: its registers keep what is written, all 32 bits, and commands
/// do nothing. The card for the geometry coprocessor replaces it.
#[derive(Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Cop2 {
    pub(crate) data: [u32; 32],
    pub(crate) control: [u32; 32],
}

impl Cop2 {
    pub(crate) fn register(&mut self, reg: u32, control: bool) -> &mut u32 {
        let bank = if control { &mut self.control } else { &mut self.data };
        &mut bank[reg as usize & 31]
    }
}
