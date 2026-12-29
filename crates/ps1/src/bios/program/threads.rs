//! Threads: each has a block with all its registers, and the exception handler
//! keeps them in the block of the current one.

use super::super::asm::{reg::*, Assembler};
use super::ram::*;

/// A thread's block.
pub(super) mod block {
    pub const USED: i16 = 0;
    pub const POSITION: i16 = 4;
    pub const STATUS: i16 = 8;
    pub const HI: i16 = 0xC;
    pub const LO: i16 = 0x10;
    const REGISTERS: i16 = 0x14;
    pub const SIZE: u32 = 0x14 + 32 * 4;

    /// Where a register is kept.
    pub const fn register(number: u32) -> i16 {
        REGISTERS + 4 * number as i16
    }
}

/// The upper half of a handle (PSF-2401).
const HANDLE: u16 = 0xFF00;

pub(super) fn write(a: &mut Assembler) {
    // C 05h (PSF-2407). `V1` is the block, for OpenTh.
    a.label("get_free_TCB_slot");
    a.var(V1, THREADS);
    a.var(T1, THREAD_COUNT);
    a.li(V0, 0);
    a.label("look for a free thread");
    a.beq(V0, T1, "no free thread");
    a.nop();
    a.get(T0, block::USED, V1);
    a.if_zero(T0, "free thread found");
    a.addiu(V0, V0, 1);
    a.j("look for a free thread");
    a.addiu(V1, V1, block::SIZE as i16);
    a.label("no free thread");
    a.li(V0, 0xFFFF_FFFF);
    a.label("free thread found");
    a.ret();

    // B 0Eh (PSF-2401). Its other registers stay as they are, the status register
    // included (PSF-2402).
    let frame = a.enter("OpenTh", &[], 0);
    a.call("get_free_TCB_slot");
    a.bltz(V0, "thread opened");
    a.lui(T0, HANDLE);
    a.or(V0, V0, T0);
    a.sw(A0, block::POSITION, V1);
    a.sw(A1, block::register(SP), V1);
    a.sw(A1, block::register(FP), V1);
    a.sw(A2, block::register(GP), V1);
    a.li(T0, 1);
    a.sw(T0, block::USED, V1);
    a.label("thread opened");
    a.leave(&frame);

    // The block of the handle in `A0`: its address in `V1`, and in `V0` whether it
    // is in use.
    a.label("thread of a handle");
    a.lui(T0, HANDLE);
    a.subu(T0, A0, T0);
    a.var(T1, THREAD_COUNT);
    a.sltu(V0, T0, T1);
    a.if_zero(V0, "no such thread");
    a.li(T1, block::SIZE);
    a.multu(T0, T1);
    a.var(V1, THREADS);
    a.mflo(T0);
    a.addu(V1, V1, T0);
    a.lw(V0, block::USED, V1);
    a.label("no such thread");
    a.ret();

    // B 0Fh (PSF-2403).
    let frame = a.enter("CloseTh", &[], 0);
    a.call("thread of a handle");
    a.if_zero(V0, "thread closed");
    a.sw(ZERO, block::USED, V1);
    a.label("thread closed");
    a.li(V0, 1);
    a.leave(&frame);

    // B 10h (PSF-2404), by way of system call 3 (PSF-2406). `T1` still has the
    // number for whoever reads why the machine stopped.
    let frame = a.enter("ChangeTh", &[], 0);
    a.call("thread of a handle");
    a.if_zero(V0, "no thread to change to");
    a.li(A0, 3);
    a.mov(A1, V1);
    a.syscall();
    a.leave(&frame);
    a.label("no thread to change to");
    a.li(T1, 0x10);
    a.go("stop, B");
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::Stop;

    /// PSF-1004, PSF-2401, PSF-2403, PSF-2407: four places, one of them taken.
    #[test]
    fn three_threads_can_be_opened() {
        let open = ask(0xB0, 0x0E, &[LOAD, KEPT, 0]);
        let (results, _) = results(&[
            open.clone(),
            open.clone(),
            open.clone(),
            open.clone(),
            ask(0xC0, 0x05, &[]),
            ask(0xB0, 0x0F, &[0xFF00_0002]),
            ask(0xC0, 0x05, &[]),
            open,
            ask(0xB0, 0x0F, &[0x1234]),
        ]);
        let expected =
            [0xFF00_0001, 0xFF00_0002, 0xFF00_0003, u32::MAX, u32::MAX, 1, 2, 0xFF00_0002, 1];
        assert_eq!(results, expected);
    }

    /// PSF-2401, PSF-2404, PSF-2405: a thread starts with what it was given, and
    /// each keeps its registers.
    #[test]
    fn changing_back_and_forth() {
        let console = run(|a| {
            a.la(A0, "other");
            a.li(A1, KEPT + 0x800);
            a.li(A2, 0x4321);
            ask_with_registers(a, 0xB0, 0x0E);
            a.li(S0, 11);
            for index in [0, 1] {
                a.li(V0, 0);
                call(a, &ask(0xB0, 0x10, &[0xFF00_0001]));
                keep(a, V0, index);
            }
            keep(a, S0, 2);
            a.beq(ZERO, ZERO, "over");
            a.nop();
            a.label("other");
            keep(a, SP, 3);
            keep(a, FP, 4);
            keep(a, GP, 5);
            a.li(S0, 12);
            call(a, &ask(0xB0, 0x10, &[0xFF00_0000]));
            keep(a, V0, 6);
            keep(a, S0, 7);
            call(a, &ask(0xB0, 0x10, &[0xFF00_0000]));
            a.label("over");
        });
        let kept: Vec<_> = (0..8).map(|i| word(&console, KEPT + 4 * i)).collect();
        let stack = KEPT + 0x800;
        assert_eq!(kept, [1, 1, 11, stack, stack, 0x4321, 1, 12]);
    }

    /// PSF-2402: a place keeps the status register of the thread before, here with
    /// interrupts off. In one never used they are on, which is a choice.
    #[test]
    fn a_new_thread_finds_the_status_of_the_old() {
        let console = run(|a| {
            for index in 0..2 {
                a.la(A0, "other");
                a.li(A1, KEPT + 0x800);
                a.li(A2, index);
                ask_with_registers(a, 0xB0, 0x0E);
                call(a, &ask(0xB0, 0x10, &[0xFF00_0001]));
                call(a, &ask(0xB0, 0x0F, &[0xFF00_0001]));
            }
            a.beq(ZERO, ZERO, "over");
            a.nop();
            a.label("other");
            a.mfc0(T0, super::super::STATUS);
            a.sll(T1, GP, 2);
            a.lui(T2, (KEPT >> 16) as u16);
            a.addu(T2, T2, T1);
            a.sw(T0, 0, T2);
            a.li(A0, 1);
            a.syscall();
            call(a, &ask(0xB0, 0x10, &[0xFF00_0000]));
            a.label("over");
        });
        let on = [0, 1].map(|i| word(&console, KEPT + 4 * i) & 0x401);
        assert_eq!(on, [0x401, 0]);
    }

    /// PSF-2404: the machine does not survive a handle that is none.
    #[test]
    fn no_such_thread() {
        for handle in [0xFF00_0001, 0xFF00_0004, 0] {
            let (stop, _) = stopped(|a| call(a, &ask(0xB0, 0x10, &[handle])));
            assert_eq!(stop, Stop::UnknownCall { vector: 0xB0, function: 0x10 });
        }
    }

    /// PSF-2406 leaves open what the address is. A choice: nothing happens with
    /// one that is not a thread's.
    #[test]
    fn system_call_3_with_any_address() {
        let console = run(|a| {
            a.li(A0, 3);
            a.li(A1, 0x1234);
            a.syscall();
            a.li(T0, 7);
            keep(a, T0, 0);
        });
        assert_eq!(word(&console, KEPT), 7);
    }
}
