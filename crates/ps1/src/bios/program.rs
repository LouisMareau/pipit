//! The program in the ROM: Pipit's own BIOS. It is independently written from the
//! facts in `docs/ps1-bios/`, whose numbers (`PSF-…`) stand at each routine, from
//! the processor's manual (IDT) and from Pipit's own code. The records are in
//! `docs/provenance/ps1-bios/`.
//!
//! The code stays in the ROM and runs there through the cache. In RAM are its
//! data ([`ram`]), the tables of services and four short jumps into the ROM: from
//! the exception address and from the three addresses services are asked through.
//!
//! `Own choice:` marks what a fact leaves unknown.

pub(super) mod card_ram;
mod cards;
mod code;
mod events;
mod exceptions;
mod files;
mod graphics;
mod library;
mod memory;
mod pads;
mod ram;
mod running;
mod services;
mod system;
#[cfg(test)]
mod testing;
mod text;
mod threads;
mod timers;

use super::asm::{reg::*, Assembler};
use super::{host, ROM, ROM_PHYSICAL};

/// For the parts in Rust: the bytes strtok has for its copy, and how many devices
/// there can be.
pub(super) const TOKEN_ROOM: u32 = 4 * ram::TOKEN_WORDS;
pub(super) const DEVICE_PLACES: u32 = ram::DEVICE_COUNT;
/// Likewise the open files and the last error, for the memory card's.
pub(super) const HANDLES_AT: u32 = ram::address(ram::HANDLES);
pub(super) const ERROR_AT: u32 = ram::address(ram::ERROR);

/// The ROM as the cache covers it (IDT: 80000000h to 9FFFFFFFh is cached, the
/// same memory from A0000000h on is not).
const CODE: u32 = 0x8000_0000 + ROM_PHYSICAL.start;
/// Where exceptions go until RAM is set up for them (IDT).
const EXCEPTION: u32 = CODE + ROM_EXCEPTION;
const ROM_EXCEPTION: u32 = 0x180;
/// The status register of the system coprocessor (IDT).
const STATUS: u32 = 12;

pub(super) fn assemble() -> Vec<u32> {
    // The processor begins at `ROM`, the same place without the cache.
    debug_assert_eq!(CODE & 0x1FFF_FFFF, ROM & 0x1FFF_FFFF);
    let mut a = Assembler::new(CODE);
    a.la(T0, "start");
    a.jr(T0);
    a.nop();

    a.skip_to(EXCEPTION);
    a.li(A0, 2);
    a.seam(host::STOP);

    services::write(&mut a);
    exceptions::write(&mut a);
    events::write(&mut a);
    threads::write(&mut a);
    timers::write(&mut a);
    memory::write(&mut a);
    library::write(&mut a);
    text::write(&mut a);
    files::write(&mut a);
    pads::write(&mut a);
    cards::write(&mut a);
    running::write(&mut a);
    graphics::write(&mut a);
    system::write(&mut a);
    a.finish()
}
