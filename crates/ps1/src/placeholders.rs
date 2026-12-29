//! What stands in for devices that are not built yet, so that a program touching
//! them goes on instead of getting a bus error or waiting for ever. Each has a
//! card that replaces it, and none may be adjusted to make a test pass.

/// Reads a word of a device that is not built. Writes to them are ignored.
///
/// Controller and serial ports, 1F801040h; CD-ROM, 1F801800h; video decoder,
/// 1F801820h; sound, 1F801C00h (their own cards): all read 0.
pub(crate) fn read(_offset: u32) -> u32 {
    0
}

/// The start-up ROM: zeros, except the instructions "return" and "no operation"
/// at BFC10000h. nugget's `icache` looks for that pair to see whether code in ROM
/// is cached. They are ordinary opcodes, not taken from any BIOS.
pub(crate) fn rom() -> Box<[u8; crate::memory::ROM_SIZE]> {
    let mut rom = crate::memory::zeroed();
    rom[0x1_0000..0x1_0004].copy_from_slice(&0x03E0_0008u32.to_le_bytes());
    rom
}
