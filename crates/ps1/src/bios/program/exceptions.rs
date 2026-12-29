//! Exceptions and interrupts: keeping and restoring a thread's registers, the four
//! chains of handlers, the BIOS's own handlers in them, and system calls.

use super::super::asm::{reg::*, Assembler};
use super::super::host;
use super::ram::{self, *};
use super::threads::block;
use super::STATUS;

/// Registers of the system coprocessor (IDT).
const CAUSE: u32 = 13;
const POSITION: u32 = 14;
/// Codes in the cause register (IDT).
const INTERRUPT: u32 = 0;
const SYSTEM_CALL: i16 = 8;
/// The upper bits of every command to coprocessor 2: `COP2` with bit 25 (IDT).
const GEOMETRY_BITS: u32 = 7;
const GEOMETRY_COMMAND: i16 = 0x12 << 1 | 1;

/// The interrupt registers are at `1F801070h` and `1F801074h` (PSF-2001, PSF-2002).
pub(super) const DEVICES_AT: u16 = 0x1F80;
pub(super) const REQUESTS: i16 = 0x1070;
pub(super) const MASK: i16 = 0x1074;

/// The two bits of the status register that turn interrupts on, inside an
/// exception (PSF-2202).
const INTERRUPTS_ON: u16 = 1 << 10 | 1 << 2;

/// A chain element: link, second routine, first routine (PSF-2103).
const NEXT: i16 = 0;
const SECOND: i16 = 4;
const FIRST: i16 = 8;

/// The registers of a structure for `HookEntryInt` or `setjmp`, from its start on
/// (PSF-1505, PSF-2107).
pub(super) const JUMP_REGISTERS: [u32; 12] = [RA, SP, FP, S0, S1, S2, S3, S4, S5, S6, S7, GP];

/// The class of the event the last handler delivers for each interrupt
/// (PSF-2003, PSF-2320, PSF-2324).
const CLASSES: [u32; 11] = [1, 2, 3, 4, 5, 6, 6, 8, 0xB, 9, 0xA];
const HARDWARE: u32 = 0xF000_0000;
/// The class for what the processor itself reports, and the specs with it
/// (PSF-2204, PSF-2205).
const PROCESSOR: u32 = HARDWARE | 0x10;
const GENERAL: u32 = 0x1000;
const BY_SYSTEM_CALL: u32 = 0x4000;

pub(super) fn write(a: &mut Assembler) {
    exception(a);
    leave_exception(a);
    system_calls(a);
    last_handler(a);
    chains(a);
    exits(a);
}

/// C 06h, where the processor arrives for every exception (PSF-2101, PSF-2112).
/// It needs only `K0`, so a program's own code at the exception address can jump
/// here.
fn exception(a: &mut Assembler) {
    a.label("exception");
    a.var(K0, CURRENT);
    for register in (1..32).filter(|&register| register != K0) {
        a.sw(register, block::register(register), K0);
    }
    a.mfhi(T0);
    a.sw(T0, block::HI, K0);
    a.mflo(T0);
    a.sw(T0, block::LO, K0);
    a.mfc0(T0, STATUS);
    a.mfc0(T1, POSITION);
    a.sw(T0, block::STATUS, K0);
    a.sw(T1, block::POSITION, K0);
    // An interrupt at a command of the geometry processor comes when the command is
    // already on its way, so the program goes on behind it (PSF-2114). In a branch's
    // delay slot the position is the branch's, and nothing can be done. `T0` keeps
    // the cause.
    a.mfc0(T0, CAUSE);
    a.nop();
    a.andi(T0, T0, 0x1F << 2);
    a.unless_zero(T0, "position known");
    a.get(T2, 0, T1);
    a.srl(T2, T2, 32 - GEOMETRY_BITS);
    a.addiu(T2, T2, -GEOMETRY_COMMAND);
    a.unless_zero(T2, "position known");
    a.addiu(T1, T1, 4);
    a.sw(T1, block::POSITION, K0);
    a.label("position known");

    // Exceptions cannot be nested (PSF-2109). Whoever is on the handlers' stack is a
    // handler, and there is no way back for it: what was kept is overwritten. The
    // run ends and says where, instead of going round for ever.
    a.li(T0, ram::address(HANDLER_STACK));
    a.subu(T0, SP, T0);
    a.sltiu(T0, T0, HANDLER_STACK_SIZE as i16 + 1);
    a.unless_zero(T0, "unresolved exception");

    // The handlers' own stack (PSF-2109), with room for four arguments.
    a.li(SP, ram::address(HANDLER_STACK_START));
    // `S0` goes through the chains and `S1` through one chain. The link is read
    // before the element's routines run, which may take it out.
    a.li(S0, ram::address(CHAINS));
    a.label("next chain");
    a.get(S1, 0, S0);
    a.label("next element");
    a.if_zero(S1, "chain done");
    a.lw(T0, FIRST, S1);
    a.lw(S2, NEXT, S1);
    a.if_zero(T0, "element done");
    // Own choice: PSF-2104 leaves unknown what the routines receive; 0.
    a.jalr(RA, T0);
    a.li(A0, 0);
    a.lw(T0, SECOND, S1);
    a.if_zero(V0, "element done");
    a.if_zero(T0, "element done");
    a.jalr(RA, T0);
    a.li(A0, 0);
    a.label("element done");
    a.j("next element");
    a.mov(S1, S2);
    a.label("chain done");
    a.addiu(S0, S0, 4);
    a.li(T0, ram::address(CHAINS) + 4 * 4);
    a.bne(S0, T0, "next chain");
    a.nop();

    // Nobody has ended it: the program's exit, or the BIOS's own (PSF-2107).
    a.var(T0, AFTER_CHAINS);
    for (i, register) in JUMP_REGISTERS.into_iter().enumerate() {
        a.lw(register, 4 * i as i16, T0);
    }
    a.li(V0, 1);
    a.ret();
}

/// B 17h (PSF-2106). `K0` is the one register a thread does not get back.
fn leave_exception(a: &mut Assembler) {
    a.label("ReturnFromException");
    a.var(K0, CURRENT);
    // Bit 0 has to be 0 until the jump, or an interrupt could come in between. It
    // is lost at the end anyway (IDT, "RFE").
    a.get(T0, block::STATUS, K0);
    a.srl(T0, T0, 1);
    a.sll(T0, T0, 1);
    a.mtc0(T0, STATUS);
    a.lw(T0, block::HI, K0);
    a.lw(T1, block::LO, K0);
    a.mthi(T0);
    a.mtlo(T1);
    for register in (1..32).filter(|&register| register != K0) {
        a.lw(register, block::register(register), K0);
    }
    a.get(K0, block::POSITION, K0);
    a.jr(K0);
    a.rfe();
}

/// The handler of system calls in chain 0 (PSF-2102): PSF-1104, PSF-2201 to
/// PSF-2204, PSF-2404 and PSF-2406. Each ends the exception at once.
///
/// One behind a branch would not go where the branch does. Nothing says that a
/// program does that.
fn system_calls(a: &mut Assembler) {
    let frame = a.enter("handle a system call", &[], 0);
    a.mfc0(T0, CAUSE);
    a.nop();
    a.andi(T0, T0, 0x1F << 2);
    a.li(T1, (SYSTEM_CALL as u32) << 2);
    a.bne(T0, T1, "not a system call");
    a.var(T2, CURRENT);
    a.get(T0, block::POSITION, T2);
    a.addiu(T0, T0, 4);
    a.sw(T0, block::POSITION, T2);
    a.lw(T1, block::register(A0), T2);
    a.lw(T3, block::STATUS, T2);
    a.if_zero(T1, "ReturnFromException");
    a.li(T0, 1);
    a.beq(T1, T0, "enter critical section");
    a.li(T0, 2);
    a.beq(T1, T0, "leave critical section");
    a.li(T0, 3);
    a.beq(T1, T0, "change thread");
    a.nop();

    a.li(A0, PROCESSOR);
    a.li(A1, BY_SYSTEM_CALL);
    a.call("DeliverEvent");
    a.go("ReturnFromException");

    a.label("not a system call");
    a.mov(V0, ZERO);
    a.leave(&frame);

    // PSF-2202: 1 only if both bits were set.
    a.label("enter critical section");
    a.andi(T0, T3, INTERRUPTS_ON);
    a.xori(T0, T0, INTERRUPTS_ON);
    a.sltiu(T0, T0, 1);
    a.sw(T0, block::register(V0), T2);
    a.li(T0, !u32::from(INTERRUPTS_ON));
    a.and(T3, T3, T0);
    a.sw(T3, block::STATUS, T2);
    a.go("ReturnFromException");

    // PSF-2203.
    a.label("leave critical section");
    a.ori(T3, T3, INTERRUPTS_ON);
    a.sw(T3, block::STATUS, T2);
    a.go("ReturnFromException");

    // Own choice: PSF-2406 leaves unknown what the address in R5 must point to; it
    // is that of a thread's block, and with any other nothing changes.
    a.label("change thread");
    a.lw(T1, block::register(A1), T2);
    a.var(T3, THREADS);
    a.var(T4, THREAD_COUNT);
    a.label("look for the thread");
    a.if_zero(T4, "ReturnFromException");
    a.addiu(T4, T4, -1);
    a.bne(T3, T1, "look for the thread");
    a.addiu(T3, T3, block::SIZE as i16);
    a.get(T0, block::USED, T1);
    a.if_zero(T0, "ReturnFromException");
    // What the stopped thread sees when it runs again (PSF-2404).
    a.li(T0, 1);
    a.sw(T0, block::register(V0), T2);
    a.set_var(T1, CURRENT);
    a.go("ReturnFromException");
}

/// The last handler, in chain 3: PSF-2102, PSF-2111, PSF-2324, and for anything
/// but an interrupt PSF-2205 and PSF-2206.
fn last_handler(a: &mut Assembler) {
    let frame = a.enter("handle the rest", &[S0, S1, S2], 0);
    a.mfc0(T0, CAUSE);
    a.nop();
    a.andi(T0, T0, 0x1F << 2);
    a.li(T1, INTERRUPT << 2);
    a.bne(T0, T1, "nobody handles it");
    a.lui(T2, DEVICES_AT);
    a.lw(T0, REQUESTS, T2);
    a.lw(T1, MASK, T2);
    a.nop();
    // `S0` has the interrupts, `S1` those still to deliver, `S2` their classes.
    a.and(S0, T0, T1);
    a.andi(S0, S0, (1 << CLASSES.len()) - 1);
    a.mov(S1, S0);
    a.la(S2, "the classes");
    a.label("next interrupt");
    a.if_zero(S1, "interrupts delivered");
    a.andi(T0, S1, 1);
    a.if_zero(T0, "interrupt delivered");
    a.lw(A0, 0, S2);
    a.li(A1, GENERAL);
    a.call("DeliverEvent");
    a.label("interrupt delivered");
    a.srl(S1, S1, 1);
    a.j("next interrupt");
    a.addiu(S2, S2, 4);
    a.label("interrupts delivered");
    a.var(T0, ACKNOWLEDGED);
    a.and(T0, T0, S0);
    // Writing 0 takes a request back and 1 leaves it (PSF-2001).
    a.nor(T0, T0, ZERO);
    a.lui(T2, DEVICES_AT);
    a.sw(T0, REQUESTS, T2);
    a.mov(V0, ZERO);
    a.leave(&frame);

    a.label("nobody handles it");
    a.li(A0, PROCESSOR);
    a.li(A1, GENERAL);
    a.call("DeliverEvent");
    // A 40h (PSF-1952). The processor's registers still tell what happened.
    a.label("unresolved exception");
    a.li(A0, 2);
    a.seam(host::STOP);
    a.go("unresolved exception");

    a.label("the classes");
    CLASSES.iter().for_each(|class| a.word(HARDWARE | class));

    // C 0Dh. Own choice: PSF-2111 leaves the result unknown; 0. Interrupts above
    // 10 do not exist, and nothing changes for them.
    a.label("SetIrqAutoAck");
    a.sltiu(T0, A0, CLASSES.len() as i16);
    a.if_zero(T0, "nothing");
    a.li(T1, 1);
    a.sllv(T1, T1, A0);
    a.var(T0, ACKNOWLEDGED);
    a.or(T0, T0, T1);
    a.unless_zero(A1, "keep what is acknowledged");
    a.xor(T0, T0, T1);
    a.label("keep what is acknowledged");
    a.set_var(T0, ACKNOWLEDGED);
    a.ret_with(0);
}

/// Adding to and removing from the chains.
fn chains(a: &mut Assembler) {
    // C 02h (PSF-2103). Own choice: PSF-2104 leaves the result unknown; 0. An
    // element that is first already stays so, instead of following itself for ever.
    a.label("SysEnqIntRP");
    a.sltiu(T0, A0, 4);
    a.if_zero(T0, "nothing");
    a.sll(T0, A0, 2);
    a.lui(T1, ram::UPPER);
    a.addu(T0, T0, T1);
    a.get(T1, ram::lower(CHAINS), T0);
    a.beq(T1, A1, "nothing");
    a.nop();
    a.sw(T1, NEXT, A1);
    a.sw(A1, ram::lower(CHAINS), T0);
    a.ret_with(0);

    // C 03h. PSF-2105 vouches only for the first element of a chain; here any is
    // removed. Own choice: the result is unknown; 0.
    a.label("SysDeqIntRP");
    a.sltiu(T0, A0, 4);
    a.if_zero(T0, "nothing");
    a.sll(T0, A0, 2);
    a.li(T1, ram::address(CHAINS));
    // `T0` is where the link to the element under `T1` is kept.
    a.addu(T0, T0, T1);
    a.label("look for the element");
    a.get(T1, 0, T0);
    a.if_zero(T1, "nothing");
    a.beq(T1, A1, "take the element out");
    a.nop();
    a.j("look for the element");
    a.addiu(T0, T1, NEXT);
    a.label("take the element out");
    a.get(T2, NEXT, T1);
    a.sw(T2, 0, T0);
    a.ret_with(0);

    // C 00h, 01h and 0Ch: the BIOS's own elements, into the chain in `A0`
    // (PSF-2113). Each is taken out first, so that none is there twice. The last two
    // have no number.
    // Own choice: the facts leave the order inside a chain unknown (PSF-2102 gives
    // only the chains); timers 0, 1 and 2, then the blank. Each goes in front
    // (PSF-2103), so they are put in from the blank back to timer 0.
    let timers: Vec<_> =
        (0..4).map(|t| (OF_TIMERS + 4 * 4 * t, format!("handle timer {t}"))).rev().collect();
    let system = vec![(OF_SYSTEM_CALLS, "handle a system call".to_string())];
    let rest = vec![(OF_THE_REST, "handle the rest".to_string())];
    for (name, elements) in [
        ("EnqueueTimerAndVblankIrqs", timers),
        ("EnqueueSyscallHandler", system),
        ("InitDefInt", rest),
        ("enqueue the card", vec![(OF_THE_CARDS, "handle the card".to_string())]),
        ("enqueue the controllers", vec![(OF_THE_PADS, "handle the controllers".to_string())]),
    ] {
        let frame = a.enter(name, &[S0], 0);
        a.mov(S0, A0);
        for (element, routine) in elements {
            a.li(A1, ram::address(element));
            a.la(T0, &routine);
            a.sw(T0, FIRST, A1);
            a.sw(ZERO, SECOND, A1);
            a.mov(A0, S0);
            a.call("SysDeqIntRP");
            a.call("SysEnqIntRP");
        }
        a.leave(&frame);
    }
}

/// What runs when the chains are through.
fn exits(a: &mut Assembler) {
    // B 19h (PSF-2107).
    a.label("HookEntryInt");
    a.set_var(A0, AFTER_CHAINS);
    a.ret();

    // B 18h (PSF-2108).
    a.label("ResetEntryInt");
    a.li(V0, ram::address(PLAIN_EXIT));
    a.la(T0, "ReturnFromException");
    a.sw(T0, 0, V0);
    a.li(T0, ram::address(HANDLER_STACK_START));
    a.sw(T0, 4, V0);
    a.sw(T0, 8, V0);
    a.set_var(V0, AFTER_CHAINS);
    a.ret();
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::Stop;

    const BREAK: u32 = 0x0D;

    /// Lets timer 2 ask for one interrupt soon, and nothing else (PSF-2010,
    /// PSF-2012).
    fn start_timer_2(a: &mut Assembler) {
        a.lui(T0, DEVICES_AT);
        a.li(T1, 0x200);
        a.sw(T1, 0x1128, T0);
        a.li(T1, 0x18);
        a.sw(T1, 0x1124, T0);
        a.sw(ZERO, REQUESTS, T0);
        a.li(T1, 1 << 6);
        a.sw(T1, MASK, T0);
    }

    fn acknowledge_timer_2(a: &mut Assembler) {
        a.lui(T0, DEVICES_AT);
        a.li(T1, !(1 << 6));
        a.sw(T1, REQUESTS, T0);
    }

    /// Waits until the word `index` at `KEPT` is not 0.
    fn wait_for(a: &mut Assembler, index: u32) {
        a.lui(T0, (KEPT >> 16) as u16);
        a.label("wait");
        a.get(T1, 4 * index as i16, T0);
        a.if_zero(T1, "wait");
    }

    fn count(a: &mut Assembler, index: u32) {
        a.lui(T0, (KEPT >> 16) as u16);
        a.get(T1, 4 * index as i16, T0);
        a.addiu(T1, T1, 1);
        a.sw(T1, 4 * index as i16, T0);
    }

    /// A chain element whose routines are labels of the program.
    fn element(a: &mut Assembler, name: &str, first: &str, second: Option<&str>) {
        a.label(name);
        a.word(0);
        match second {
            Some(second) => a.address_of(second),
            None => a.word(0),
        }
        a.address_of(first);
        a.word(0);
    }

    /// PSF-2113: C 00h, 01h and 0Ch put the BIOS's own handlers in front of a
    /// chain. That none is there twice is this BIOS's own way.
    #[test]
    fn the_own_handlers_can_be_added_again() {
        for (number, chain, own) in [
            (0x00, 1, vec![OF_TIMERS, OF_TIMERS + 0x10, OF_TIMERS + 0x20, OF_TIMERS + 0x30]),
            (0x01, 0, vec![OF_SYSTEM_CALLS]),
            (0x0C, 3, vec![OF_THE_REST]),
        ] {
            let element = put_words(&[0; 4]);
            let (_, console) = results(&[
                ask(0xC0, 0x02, &[chain, element]),
                ask(0xC0, number, &[chain]),
                ask(0xC0, number, &[chain]),
                // Handled as before.
                ask(0xB0, 0x08, &[1, 2, 0x2000, 0]),
                ask(0xA0, 0x44, &[]),
            ]);
            let mut at = word(&console, ram::address(CHAINS + 4 * chain));
            let mut found = Vec::new();
            while at != 0 && found.len() < 20 {
                found.push(at);
                at = word(&console, at);
            }
            let mut wanted: Vec<_> = own.into_iter().map(ram::address).collect();
            wanted.push(element);
            if chain == 1 {
                wanted.push(ram::address(OF_THE_CARDS));
            }
            assert_eq!(found, wanted, "C {number:02X}h");
        }
    }

    /// PSF-2106, PSF-2405: an interrupt leaves no trace in any register but R26.
    #[test]
    fn an_interrupt_is_not_seen_by_what_it_interrupts() {
        let console = run(|a| {
            start_timer_2(a);
            // Every register that may hold anything gets a number of its own.
            let registers: Vec<_> = (1..32).filter(|r| ![AT, K0, SP].contains(r)).collect();
            a.li(T0, 0x1234);
            a.mthi(T0);
            a.li(T0, 0x5678);
            a.mtlo(T0);
            for &register in &registers {
                a.li(register, 0x0101 * register);
            }
            (0..2000).for_each(|_| a.nop());
            for &register in &registers {
                keep(a, register, register);
            }
            a.mfhi(T0);
            keep(a, T0, 32);
            a.mflo(T0);
            keep(a, T0, 33);
        });
        for register in (1..32).filter(|r| ![AT, K0, SP].contains(r)) {
            assert_eq!(word(&console, KEPT + 4 * register), 0x0101 * register, "R{register}");
        }
        assert_eq!([32, 33].map(|i| word(&console, KEPT + 4 * i)), [0x1234, 0x5678]);
        assert!(console.machine.cpu.epc >= LOAD, "there was one");
    }

    /// PSF-2114: after an interrupt at a command of the geometry processor the program
    /// goes on behind it, and at any other instruction with that instruction.
    #[test]
    fn a_geometry_command_runs_once() {
        for (instruction, further) in [(0x4A00_0001, 4), (0, 0)] {
            let console = run(|a| {
                call(a, &ask(0xC0, 0x0A, &[2, 0]));
                a.la(A1, "element");
                a.li(A0, 3);
                ask_with_registers(a, 0xC0, 0x02);
                start_timer_2(a);
                (0..2000).for_each(|_| a.word(instruction));
                a.beq(ZERO, ZERO, "over");
                a.nop();
                a.label("where it was");
                a.mfc0(T0, POSITION);
                keep(a, T0, 0);
                a.var(T0, CURRENT);
                a.get(T0, block::POSITION, T0);
                keep(a, T0, 1);
                acknowledge_timer_2(a);
                a.ret_with(0);
                element(a, "element", "where it was", None);
                a.label("over");
            });
            let [came, goes_on] = [0, 4].map(|i| word(&console, KEPT + i));
            assert_eq!(word(&console, came), instruction, "the interrupt met one");
            assert_eq!(goes_on, came + further);
        }
    }

    /// PSF-2101, PSF-2103, PSF-2106, PSF-2109: the order of the chains and inside
    /// one, both routines, the stack, and one that ends the exception.
    #[test]
    fn chains_run_in_order_and_a_handler_can_end_it() {
        let console = run(|a| {
            // The timers' own handler would end it before chain 3.
            call(a, &ask(0xC0, 0x0A, &[2, 0]));
            for (chain, name) in [(3, "third"), (1, "second"), (1, "first")] {
                a.la(A1, name);
                a.li(A0, chain);
                ask_with_registers(a, 0xC0, 0x02);
            }
            start_timer_2(a);
            wait_for(a, 3);
            keep(a, SP, 4);
            a.beq(ZERO, ZERO, "after");
            a.nop();

            // Each notes the order in which it came.
            for (index, (name, result)) in [("one", 1), ("two", 0)].into_iter().enumerate() {
                a.label(name);
                count(a, 0);
                keep(a, T1, 1 + index as u32);
                a.ret_with(result);
            }
            a.label("one, again");
            count(a, 5);
            keep(a, SP, 6);
            a.ret_with(0);
            a.label("two, again");
            count(a, 7);
            a.ret_with(0);
            a.label("three");
            count(a, 0);
            keep(a, T1, 3);
            acknowledge_timer_2(a);
            a.li(T1, 0x17);
            a.li(T2, 0xB0);
            a.jr(T2);
            a.nop();
            element(a, "first", "one", Some("one, again"));
            element(a, "second", "two", Some("two, again"));
            element(a, "third", "three", None);
            a.label("after");
        });
        let kept: Vec<_> = (0..8).map(|i| word(&console, KEPT + 4 * i)).collect();
        assert_eq!(kept[..4], [3, 1, 2, 3], "one, two and three, once each");
        assert_eq!((kept[5], kept[7]), (1, 0), "only the first of \"two\" ran");
        let stack = ram::address(HANDLER_STACK_TOP) - 0x1000..ram::address(HANDLER_STACK_TOP);
        assert!(stack.contains(&kept[6]) && !stack.contains(&kept[4]), "{kept:X?}");
        // PSF-1102: room for four arguments above the routine's stack pointer.
        assert_eq!(kept[6], ram::address(HANDLER_STACK_TOP) - 0x10);
    }

    /// PSF-2102: chain 1 holds the card, the timers and the blank. Their order is a
    /// choice, not a fact.
    #[test]
    fn the_order_in_chain_1() {
        let console = run(|_| {});
        let mut order = Vec::new();
        let mut at = word(&console, ram::address(CHAINS + 4));
        while at != 0 {
            order.push(at);
            at = word(&console, at + NEXT as u32);
        }
        let timers = (0..4).map(|t| ram::address(OF_TIMERS + 4 * 4 * t));
        let wanted: Vec<_> = [ram::address(OF_THE_CARDS)].into_iter().chain(timers).collect();
        assert_eq!(order, wanted);
    }

    /// PSF-2105.
    #[test]
    fn an_element_can_be_taken_out() {
        let element = put_words(&[0, 0, 0, 0]);
        let (results, console) = results(&[
            ask(0xC0, 0x02, &[1, element]),
            ask(0xC0, 0x03, &[1, element]),
            ask(0xC0, 0x03, &[1, element]),
        ]);
        assert_eq!(results, [0; 3], "a choice, not a fact");
        assert_ne!(word(&console, ram::address(CHAINS + 4)), element);
    }

    /// PSF-1105, PSF-2112: a program asks for the C table, and its own code at the
    /// exception address hands the exception on through entry 06h.
    #[test]
    fn a_program_can_go_in_front_of_the_handler() {
        let console = run(|a| {
            ask_with_registers(a, 0xB0, 0x56);
            a.get(T0, 4 * 6, V0);
            keep(a, T0, 0);
            a.la(T1, "mine");
            a.lui(T2, 0x8000);
            for i in 0..8 {
                a.get(T3, 4 * i, T1);
                a.sw(T3, 0x80 + 4 * i, T2);
            }
            call(a, &ask(0xA0, 0x44, &[]));
            a.li(A0, 1);
            a.syscall();
            keep(a, V0, 2);
            a.beq(ZERO, ZERO, "over");
            a.nop();
            a.label("mine");
            a.lui(K0, (KEPT >> 16) as u16);
            a.sw(K0, 4, K0);
            a.get(K0, 0, K0);
            a.jr(K0);
            a.nop();
            a.nop();
            a.nop();
            a.label("over");
        });
        assert_eq!([1, 2].map(|i| word(&console, KEPT + 4 * i)), [KEPT, 1]);
    }

    /// PSF-2107, PSF-2108.
    #[test]
    fn a_program_can_say_what_runs_after_the_chains() {
        let console = run(|a| {
            call(a, &ask(0xC0, 0x0A, &[2, 0]));
            a.la(A0, "exit");
            a.la(T0, "at the exit");
            a.sw(T0, 0, A0);
            ask_with_registers(a, 0xB0, 0x19);
            start_timer_2(a);
            wait_for(a, 0);
            ask_with_registers(a, 0xB0, 0x18);
            keep(a, V0, 5);
            // The exit handed back works as well.
            a.mov(A0, V0);
            ask_with_registers(a, 0xB0, 0x19);
            a.li(A0, 0);
            a.syscall();
            a.beq(ZERO, ZERO, "over");
            a.nop();
            a.label("at the exit");
            keep(a, V0, 0);
            keep(a, SP, 1);
            keep(a, S7, 2);
            keep(a, GP, 3);
            acknowledge_timer_2(a);
            ask_with_registers(a, 0xB0, 0x17);
            a.label("exit");
            for value in [0, KEPT + 0x800, 0, 0, 0, 0, 0, 0, 0, 0, 0x77, 0x66] {
                a.word(value);
            }
            a.label("over");
        });
        let kept = [0, 1, 2, 3].map(|i| word(&console, KEPT + 4 * i));
        assert_eq!(kept, [1, KEPT + 0x800, 0x77, 0x66]);
        assert_eq!(word(&console, KEPT + 20), ram::address(PLAIN_EXIT));
        // PSF-1102: the plain exit's stack leaves room for four arguments.
        let stack = ram::address(HANDLER_STACK_TOP) - 0x10;
        assert_eq!([4, 8].map(|at| word(&console, ram::address(PLAIN_EXIT) + at)), [stack; 2]);
    }

    /// PSF-2111, PSF-2324: the last handler's events, and that it acknowledges
    /// only when told to.
    #[test]
    fn the_last_handler_delivers_and_acknowledges() {
        for (flag, asked_for) in [(1, 0), (0, 1 << 6)] {
            let console = run(|a| {
                call(a, &ask(0xC0, 0x0A, &[2, 0]));
                call(a, &ask(0xC0, 0x0D, &[6, flag]));
                // The routine masks the interrupt, or without the flag it would come
                // for ever.
                a.la(A3, "note it");
                for (i, value) in [0xF000_0006, 0x1000, 0x1000].into_iter().enumerate() {
                    a.li(A0 + i as u32, value);
                }
                ask_with_registers(a, 0xB0, 0x08);
                a.mov(A0, V0);
                ask_with_registers(a, 0xB0, 0x0C);
                start_timer_2(a);
                wait_for(a, 0);
                a.lui(T0, DEVICES_AT);
                a.get(T1, REQUESTS, T0);
                a.andi(T1, T1, 1 << 6);
                keep(a, T1, 1);
                a.beq(ZERO, ZERO, "over");
                a.nop();
                a.label("note it");
                a.lui(T0, DEVICES_AT);
                a.sw(ZERO, MASK, T0);
                a.li(T0, 1);
                keep(a, T0, 0);
                a.ret();
                a.label("over");
            });
            assert_eq!(word(&console, KEPT + 4), asked_for, "flag {flag}");
        }
    }

    /// PSF-2109: an exception in a handler ends the run where it happened. That it
    /// ends, and does not hang, is Pipit's own arrangement.
    #[test]
    fn an_exception_in_a_handler() {
        let (stop, _) = stopped(|a| {
            a.li(A0, 0xF000_0010);
            a.li(A1, 0x1000);
            a.li(A2, 0x1000);
            a.la(A3, "bad address");
            ask_with_registers(a, 0xB0, 0x08);
            a.mov(A0, V0);
            ask_with_registers(a, 0xB0, 0x0C);
            a.word(BREAK);
            a.label("bad address");
            a.li(T0, 0x8000_0001);
            a.lw(T0, 0, T0);
        });
        let Stop::Exception { code, bad_vaddr, .. } = stop else {
            panic!("{stop:?}");
        };
        assert_eq!((code, bad_vaddr), (pipit_mips::code::ADDRESS_LOAD, 0x8000_0001));
    }

    /// PSF-2201, PSF-2202, PSF-2203.
    #[test]
    fn critical_sections() {
        let console = run(|a| {
            a.li(V0, 0x1234);
            a.li(A0, 0);
            a.syscall();
            keep(a, V0, 0);
            for (i, number) in [1, 1, 2, 1].into_iter().enumerate() {
                a.li(V0, 0x55);
                a.li(A0, number);
                a.syscall();
                a.mfc0(T0, STATUS);
                a.nop();
                a.andi(T0, T0, 0x401);
                keep(a, V0, 1 + 2 * i as u32);
                keep(a, T0, 2 + 2 * i as u32);
            }
        });
        let kept: Vec<_> = (0..9).map(|i| word(&console, KEPT + 4 * i)).collect();
        assert_eq!(kept, [0x1234, 1, 0, 0, 0, 0x55, 0x401, 1, 0]);
    }

    /// PSF-2204, PSF-2205: the events of a system call and of a `break`, which then
    /// stops the machine.
    #[test]
    fn events_of_the_processor() {
        let (stop, console) = stopped(|a| {
            for (spec, index) in [(0x4000, 0), (0x1000, 1)] {
                call(a, &ask(0xB0, 0x08, &[0xF000_0010, spec, 0x2000, 0]));
                keep(a, V0, index);
                a.mov(A0, V0);
                ask_with_registers(a, 0xB0, 0x0C);
            }
            a.li(A0, 4);
            a.syscall();
            a.lui(T0, (KEPT >> 16) as u16);
            a.get(A0, 0, T0);
            ask_with_registers(a, 0xB0, 0x0B);
            keep(a, V0, 2);
            // Division by zero, as programs report it (PSF-2206).
            a.word(0x1C00 << 6 | BREAK);
        });
        assert!(matches!(stop, Stop::Exception { code: 9, .. }), "{stop:?}");
        assert_eq!(word(&console, KEPT + 8), 1);
        let ready = super::super::events::READY;
        let event = word(&console, ram::address(EVENTS)) + 6 * super::super::events::SIZE;
        assert_eq!(word(&console, event), ready, "the seventh: five are the disc's");
    }
}
