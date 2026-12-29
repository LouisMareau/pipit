//! Pipit's own BIOS: a program for the console, kept in its ROM, with Rust behind
//! it for the slow parts. How it is built and what its writer may read is in
//! `docs/ps1-bios/building.md` and `docs/ps1-bios/rules.md`.
//!
//! It starts the player's program and answers its requests: ordinary services, files,
//! events, threads, timers, controllers and memory cards. The disc is not built.
//!
//! The program is written in Rust as calls of an assembler (`asm.rs`) and put
//! together whenever a console is made, so it needs no other compiler and leaves
//! no binary file in the project.
//!
//! The way from the program into Rust, the seam, is a `break` with a number of
//! Pipit's own. It counts only in the ROM and only while the ROM is this one.
//! Everywhere else such a `break` is the exception it is on a console.

mod asm;
mod host;
mod parts;
mod program;

use crate::memory::{zeroed, Bus, ROM_SIZE};
use pipit_mips::Cpu;
use std::ops::Range;

/// Where the ROM is, and where the processor starts (psx-spx).
const ROM: u32 = 0xBFC0_0000;
const ROM_PHYSICAL: Range<u32> = 0x1FC0_0000..0x1FC0_0000 + ROM_SIZE as u32;

/// The code of a seam `break`, which has 20 bits: this number of Pipit's own, with
/// the service in the low 8.
const SEAM: u32 = 0x9_1000;
/// Services from here on are the BIOS's own slow parts, those below the console's.
const FIRST_PART: u32 = 0x10;
const SERVICES: u32 = 0x100;

/// The most cycles one call may take. The clock jumps by them, and an interrupt
/// due on the way waits for the end. **A choice:** about two lines of the screen.
const MOST_CYCLES: u64 = 4096;

/// The instruction that calls `service`.
const fn seam(service: u32) -> u32 {
    (SEAM | service) << 6 | 0x0D
}

/// The ROM with the program in it.
pub(crate) fn rom() -> Box<[u8; ROM_SIZE]> {
    let mut rom = zeroed();
    let words = program::assemble();
    assert!(words.len() * 4 <= ROM_SIZE, "the BIOS does not fit into its ROM");
    for (bytes, word) in rom.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *bytes = word.to_le_bytes();
    }
    rom
}

/// A `break` ran on a console with this ROM. Returns whether it was a call through
/// the seam, and then has dealt with it.
pub(crate) fn call(cpu: &mut Cpu, bus: &mut Bus, opcode: u32) -> bool {
    // `pc` is already the following instruction.
    let at = cpu.pc.wrapping_sub(4) & 0x1FFF_FFFF;
    let service = opcode >> 6 ^ SEAM;
    if !ROM_PHYSICAL.contains(&at) || service >= SERVICES {
        return false;
    }
    let cycles = if service < FIRST_PART {
        host::run(service, cpu, bus)
    } else {
        parts::run(service, cpu, bus)
    };
    let Some(cycles) = cycles else {
        return false;
    };
    debug_assert!(cycles <= MOST_CYCLES, "service {service:X}h has to be cut into pieces");
    cpu.clock += cycles;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Ps1, Stop};
    use pipit_mips::code;

    const LOAD: u32 = 0x8001_0000;

    /// More instructions than start-up and these programs take.
    const PLENTY: u64 = 1_000_000;

    /// A program file with `words` loaded and entered at `LOAD`.
    fn file(words: &[u32]) -> Vec<u8> {
        let mut file = b"PS-X EXE".to_vec();
        file.resize(0x800, 0);
        for (at, value) in [(0x10, LOAD), (0x18, LOAD), (0x1C, 4 * words.len() as u32)] {
            file[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        file.extend(words.iter().flat_map(|word| word.to_le_bytes()));
        file
    }

    fn console(words: &[u32]) -> Ps1 {
        Ps1::with_bios(&file(words)).unwrap()
    }

    /// `jr $ra` and nothing in its slot.
    const RETURN: [u32; 2] = [0x03E0_0008, 0];

    #[test]
    fn the_console_starts_in_the_rom_and_the_rom_starts_the_program() {
        let mut console = console(&RETURN);
        assert_eq!(console.machine.cpu.pc, ROM);
        assert_eq!(console.machine.bus.peek_word(LOAD), Some(0), "nothing is loaded yet");
        while console.machine.cpu.pc != LOAD {
            assert_eq!(console.step(), None);
        }
        assert_eq!(console.machine.bus.peek_word(LOAD), Some(RETURN[0]));
        assert_eq!(console.run(PLENTY), Stop::Returned);
    }

    #[test]
    fn a_state_saved_before_the_program_is_loaded_goes_on_the_same() {
        let mut whole = console(&RETURN);
        let mut restored = console(&RETURN);
        whole.step();
        let state = whole.save_state();
        whole.run(PLENTY);
        restored.load_state(&state).unwrap();
        assert_eq!(restored.run(PLENTY), Stop::Returned);
        assert_eq!(restored.state_hash(), whole.state_hash());
    }

    #[test]
    fn a_state_belongs_to_the_bios_it_was_saved_with() {
        let mut other = Ps1::new(&file(&RETURN)).unwrap();
        assert!(console(&RETURN).load_state(&other.save_state()).is_err());
        assert!(other.load_state(&console(&RETURN).save_state()).is_err());
    }

    #[test]
    fn the_seam_is_only_in_the_rom() {
        // The same `break` in a program is an exception.
        let stop = console(&[seam(host::STOP)]).run(PLENTY);
        assert_eq!(stop, Stop::Exception { code: code::BREAK, epc: LOAD, bad_vaddr: 0 });
    }

    #[test]
    fn a_service_nobody_has_is_an_exception_and_others_take_time() {
        let mut console = console(&RETURN);
        let crate::Machine { cpu, bus } = &mut *console.machine;
        cpu.jump(ROM + 4);
        assert!(!call(cpu, bus, seam(SERVICES - 2)));
        assert!(!call(cpu, bus, 0x0D), "a plain break");
        assert_eq!(cpu.clock, 0);
        assert!(call(cpu, bus, seam(parts::TEST)));
        assert_eq!(cpu.clock, 100);
    }
}
