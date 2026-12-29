//! Start-up, and entering programs. There is no disc drive yet, so a program can
//! only be the one the player opened, and services that load one by name go to the
//! log.

use super::super::asm::{reg::*, Assembler};
use super::super::{host, parts};
use super::exceptions::{DEVICES_AT, MASK, REQUESTS};
use super::memory::{DEFAULT_EVENTS, DEFAULT_STACK, DEFAULT_THREADS};
use super::ram::{self, *};
use super::STATUS;

/// Exceptions go to the ROM while this bit of the status register is set (IDT).
const TO_THE_ROM: u32 = 1 << 22;
/// A `break`. It is what the first word of memory holds: the lower half is not 0,
/// as one game needs (PSF-1015), and a program that jumps to address 0 stops there.
const BREAK: u32 = 0x0D;

/// Header fields as Exec gets them, from offset `10h` of the file on (PSF-1008,
/// PSF-1851).
const ENTRY: i16 = 0;
const GLOBAL: i16 = 0x14 - 0x10;
const CLEAR_START: i16 = 0x28 - 0x10;
const CLEAR_SIZE: i16 = 0x2C - 0x10;
const STACK_BASE: i16 = 0x30 - 0x10;
const STACK_OFFSET: i16 = 0x34 - 0x10;
/// Five words for the caller's registers (PSF-1853).
const CALLER: i16 = 0x38 - 0x10;
const CALLER_KEEPS: [u32; 5] = [RA, SP, FP, GP, S0];

pub(super) fn write(a: &mut Assembler) {
    start(a);
    a.service("FlushCache", parts::EMPTY_CACHE);
    exec(a);

    // A 51h (PSF-1854, PSF-1855). Nothing can be loaded by name yet, and then the
    // first program runs again. The reported fault of PSF-1856 is left out: when it
    // happens is unknown.
    a.label("LoadExec");
    a.li(T0, ASK_A);
    a.seam(host::UNKNOWN);
    a.go("start the program");

    // Clears from `A0` up to `A1`, both multiples of 4.
    a.label("clear words");
    a.sltu(T0, A0, A1);
    a.if_zero(T0, "words cleared");
    a.sw(ZERO, 0, A0);
    a.j("clear words");
    a.addiu(A0, A0, 4);
    a.label("words cleared");
    a.ret();
}

/// From power-on, and from A A0h (PSF-1951), to the first program.
fn start(a: &mut Assembler) {
    a.label("start");
    a.li(T0, TO_THE_ROM);
    a.mtc0(T0, STATUS);
    a.lui(T0, DEVICES_AT);
    // Own choice: PSF-2115 leaves unknown what the mask is when the first program
    // starts; 0, so no interrupt comes that nobody asked for.
    a.sw(ZERO, MASK, T0);
    a.sw(ZERO, REQUESTS, T0);
    // The handlers' stack does for the start, while no exception can come.
    a.li(SP, ram::address(HANDLER_STACK_START));
    a.li(A0, ram::address(0));
    a.li(A1, ram::address(PROGRAMS));
    a.call("clear words");

    a.li(T1, BREAK);
    a.lui(T0, ram::UPPER);
    a.sw(T1, 0, T0);
    a.li(T1, 2);
    a.set_var(T1, MEGABYTES);
    a.la(T3, "the tables");
    a.li(T4, ram::address(TABLE_A));
    a.li(T5, super::services::A_COUNT + super::services::B_COUNT + super::services::C_COUNT);
    a.call("copy words");
    a.call("install the ways in");
    a.call("install the exception jump");
    a.mtc0(ZERO, STATUS);

    // Own choice: PSF-2506 leaves the flags at the start unknown; the interrupt is
    // acknowledged and ends the exception. Otherwise it would come for ever to a
    // program that only waits for its event.
    a.li(T1, 1);
    for t in 0..4 {
        a.set_var(T1, ENDS_AT_ONCE + 4 * t);
    }
    // Likewise PSF-2507: the controllers' handler acknowledges the blank.
    a.set_var(T1, PADS_ACKNOWLEDGE);
    a.call("cards are ready");
    a.call("ResetEntryInt");
    // There is no start-up file, and so the settings are the default ones.
    a.li(A0, DEFAULT_EVENTS);
    a.li(A1, DEFAULT_THREADS);
    a.li(A2, DEFAULT_STACK);
    a.call("set up");
    // PSF-1012.
    a.li(A0, 0);
    a.call("KernelRedirect");
    // Closing what was not open yet was no error of the program's.
    a.set_var(ZERO, ERROR);

    // Own choice: PSF-1019 leaves unknown whose stack values win; the program's, if
    // it has any, as there is no start-up file.
    a.label("start the program");
    a.li(SP, DEFAULT_STACK);
    a.mov(FP, SP);
    a.li(A0, ram::address(HEADER));
    a.seam(host::LOAD_PROGRAM);
    a.if_zero(V0, "the program is over");
    a.call("FlushCache");
    a.li(T0, START_STATUS);
    a.mtc0(T0, STATUS);
    a.li(A0, ram::address(HEADER));
    a.li(A1, 1);
    a.li(A2, 0);
    a.call("Exec");
    // PSF-1013: the machine stops. Own choice: PSF-1013 leaves unknown which call
    // reports the stop; none is made, and Pipit's own stop says that the program
    // returned.
    a.label("the program is over");
    a.li(A0, 0);
    a.seam(host::STOP);
    a.go("the program is over");
}

/// A 43h (PSF-1009, PSF-1010, PSF-1853).
fn exec(a: &mut Assembler) {
    a.label("Exec");
    for (i, register) in CALLER_KEEPS.into_iter().enumerate() {
        a.sw(register, CALLER + 4 * i as i16, A0);
    }
    a.mov(S0, A0);
    a.mov(T4, A1);
    a.mov(T5, A2);
    a.lw(A0, CLEAR_START, S0);
    a.lw(A1, CLEAR_SIZE, S0);
    a.nop();
    a.addu(A1, A0, A1);
    a.call("clear words");
    a.lw(T0, STACK_BASE, S0);
    a.lw(T1, STACK_OFFSET, S0);
    a.if_zero(T0, "keep the stack");
    a.addu(SP, T0, T1);
    a.mov(FP, SP);
    a.label("keep the stack");
    a.lw(GP, GLOBAL, S0);
    a.lw(T0, ENTRY, S0);
    a.mov(A0, T4);
    a.jalr(RA, T0);
    a.mov(A1, T5);
    for (i, register) in CALLER_KEEPS.into_iter().enumerate() {
        a.lw(register, CALLER + 4 * i as i16, S0);
    }
    a.ret_with(1);
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::{Ps1, Stop};
    use pipit_mips::code;

    fn with_header(file: &mut [u8], fields: &[(usize, u32)]) {
        for &(at, value) in fields {
            file[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
    }

    /// Steps to the program's first instruction.
    fn at_the_entry(file: &[u8]) -> Ps1 {
        let mut console = Ps1::with_bios(file).unwrap();
        while console.machine.cpu.pc != LOAD {
            assert_eq!(console.step(), None);
        }
        console
    }

    /// PSF-1002, PSF-1009, PSF-1010, PSF-1015 to PSF-1018. PSF-1014 and PSF-1019
    /// leave the interrupts and the header's stack to choice.
    #[test]
    fn what_the_first_program_finds() {
        let mut file = file(&[0xAA; 0x40]);
        with_header(&mut file, &[(0x14, 0x1234), (0x28, LOAD + 0x20), (0x2C, 8)]);
        let console = at_the_entry(&file);
        let cpu = &console.machine.cpu;
        assert_eq!([A0, A1, GP].map(|r| cpu.gpr[r as usize]), [1, 0, 0x1234]);
        assert_eq!([SP, FP].map(|r| cpu.gpr[r as usize]), [0x801F_FF00; 2]);
        assert_eq!(cpu.sr, START_STATUS);
        assert_eq!(console.machine.bus.irq.mask, 0, "a choice (PSF-2115)");
        let there = [0x1C, 0x20, 0x24, 0x28].map(|at| word(&console, LOAD + at));
        assert_eq!(there, [0xAAAA_AAAA, 0, 0, 0xAAAA_AAAA]);
        assert_ne!(word(&console, 0) & 0xFFFF, 0);
        assert_eq!(word(&console, 0x60), 2);
        assert_eq!(word(&console, 0x180), 0, "no argument");
        let scratchpad = (0..0x100).map(|i| word(&console, 0x1F80_0000 + 4 * i));
        assert!(scratchpad.into_iter().all(|word| word == 0), "not used");

        with_header(&mut file, &[(0x30, 0x8010_0000), (0x34, 0x20)]);
        let console = at_the_entry(&file);
        let cpu = &console.machine.cpu;
        assert_eq!([SP, FP].map(|r| cpu.gpr[r as usize]), [0x8010_0020; 2]);
    }

    /// PSF-1013, PSF-1950.
    #[test]
    fn how_a_program_ends() {
        assert_eq!(stopped(|_| {}).0, Stop::Returned);
        for (through, number) in [(0xA0, 0x06), (0xA0, 0x3A), (0xB0, 0x38)] {
            let (stop, _) = stopped(|a| call(a, &ask(through, number, &[42])));
            assert_eq!(stop, Stop::Exited(42));
        }
    }

    /// PSF-1015: address 0 is a place to stop at, not to run on from.
    #[test]
    fn a_jump_to_address_0() {
        let (stop, _) = stopped(|a| a.ret_to_0());
        assert_eq!(stop, Stop::Exception { code: code::BREAK, epc: 0, bad_vaddr: 0 });
    }

    impl Assembler {
        fn ret_to_0(&mut self) {
            self.jr(ZERO);
            self.nop();
        }
    }

    /// PSF-1009, PSF-1010, PSF-1853: a program inside the program, which spoils what
    /// it can, and its caller.
    #[test]
    fn exec() {
        let console = run(|a| {
            let cleared = put_words(&[7; 3]);
            let mut header = [0; 15];
            header[1] = 0x4321;
            header[6] = cleared;
            header[7] = 8;
            header[8] = KEPT + 0x800;
            header[9] = 0x10;
            let header = put_words(&header);
            a.la(T0, "inside");
            a.li(T1, header);
            a.sw(T0, 0, T1);
            a.li(S0, 0x55);
            call(a, &ask(0xA0, 0x43, &[header, 3, 4]));
            keep(a, V0, 0);
            keep(a, S0, 1);
            a.li(T0, cleared);
            for i in 0..3 {
                a.get(T1, 4 * i, T0);
                keep(a, T1, 2 + i as u32);
            }
            a.beq(ZERO, ZERO, "over");
            a.nop();
            a.label("inside");
            for (i, register) in [A0, A1, GP, SP, FP].into_iter().enumerate() {
                keep(a, register, 5 + i as u32);
            }
            a.li(GP, 0);
            a.li(FP, 0);
            a.ret();
            a.label("over");
        });
        let kept: Vec<_> = (0..10).map(|i| word(&console, KEPT + 4 * i)).collect();
        assert_eq!(kept[..5], [1, 0x55, 0, 0, 7]);
        assert_eq!(kept[5..], [3, 4, 0x4321, KEPT + 0x810, KEPT + 0x810]);
    }

    /// PSF-1857: code changed after it ran.
    #[test]
    fn flush_cache() {
        let console = run(|a| {
            call(a, &ask(0xA0, 0x44, &[]));
            for index in 0..2 {
                a.call("changed");
                keep(a, V0, index);
                a.la(T0, "changed");
                a.li(T1, 0x2402_0002); // addiu $v0, $zero, 2
                a.sw(T1, 4, T0);
                call(a, &ask(0xA0, 0x44, &[]));
            }
            a.beq(ZERO, ZERO, "over");
            a.nop();
            a.label("changed");
            a.jr(RA);
            a.li(V0, 1);
            a.label("over");
        });
        assert_eq!([0, 1].map(|i| word(&console, KEPT + 4 * i)), [1, 2]);
    }

    /// PSF-1855, PSF-1951: the first program again, after LoadExec with what the
    /// BIOS knows, after `_boot` from the beginning. Something at a place that no
    /// start touches tells the two runs apart.
    #[test]
    fn starting_over() {
        for (number, logged, events) in [(0x51, 1, 1), (0xA0, 0, 0)] {
            let console = run(|a| {
                call(a, &ask(0xB0, 0x08, &[1, 2, 0x2000, 0]));
                a.lui(T0, (KEPT >> 16) as u16);
                a.get(T1, 0, T0);
                a.sw(V0, 4, T0);
                a.unless_zero(T1, "second time");
                a.li(T1, 1);
                a.sw(T1, 0, T0);
                call(a, &ask(0xA0, number, &[put(b"cdrom:\\B.EXE;1\0"), 0x801F_0000, 0]));
                a.label("second time");
            });
            assert_eq!(word(&console, KEPT + 4), 0xF100_0005 + events, "{number:X}h");
            assert_eq!(console.unknown_requests().list().len(), logged);
        }
    }
}
