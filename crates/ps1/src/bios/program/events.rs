//! Events: something that happens is delivered by class and spec, and a program
//! waits for it, asks whether it came, or has a routine run.

use super::super::asm::{reg::*, Assembler};
use super::ram::*;

/// An event as the BIOS keeps it.
const STATE: i16 = 0;
const CLASS: i16 = 4;
const SPEC: i16 = 8;
const MODE: i16 = 0xC;
const ROUTINE: i16 = 0x10;
pub(super) const SIZE: u32 = 0x14;

/// Its states, in this order so that "on" is one comparison.
const FREE: u32 = 0;
const OFF: u32 = 1;
const WAITING: u32 = 2;
pub(super) const READY: u32 = 3;

/// Modes: run the routine, or become ready (PSF-2302).
const RUNS: u32 = 0x1000;
const BECOMES_READY: u32 = 0x2000;

/// The upper half of a handle (PSF-2301).
const HANDLE: u16 = 0xF100;

/// The five events of the BIOS's own: class and specs (PSF-2325).
const DISC: u32 = 0xF000_0003;
const DISC_SPECS: [u32; 5] = [0x10, 0x20, 0x40, 0x80, 0x8000];

pub(super) fn write(a: &mut Assembler) {
    open_and_close(a);
    deliver(a);
    ask_and_wait(a);
}

fn open_and_close(a: &mut Assembler) {
    // C 04h. Own choice: PSF-2309 leaves unknown what it returns in detail; the
    // event's number, or -1. `V1` is its address, for OpenEvent.
    a.label("get_free_EvCB_slot");
    a.var(V1, EVENTS);
    a.var(T1, EVENT_COUNT);
    a.li(V0, 0);
    a.label("look for a free event");
    a.beq(V0, T1, "no free event");
    a.nop();
    a.get(T0, STATE, V1);
    a.if_zero(T0, "event found");
    a.addiu(V0, V0, 1);
    a.j("look for a free event");
    a.addiu(V1, V1, SIZE as i16);
    a.label("no free event");
    a.li(V0, 0xFFFF_FFFF);
    a.label("event found");
    a.ret();

    // B 08h (PSF-2301).
    let frame = a.enter("OpenEvent", &[], 0);
    a.call("get_free_EvCB_slot");
    a.bltz(V0, "event opened");
    a.lui(T0, HANDLE);
    a.or(V0, V0, T0);
    a.sw(A0, CLASS, V1);
    a.sw(A1, SPEC, V1);
    a.sw(A2, MODE, V1);
    a.sw(A3, ROUTINE, V1);
    a.li(T0, OFF);
    a.sw(T0, STATE, V1);
    a.label("event opened");
    a.leave(&frame);

    // The event of the handle in `A0`: its address in `V1` and state in `V0`, 0 for
    // a handle that is none.
    a.label("event of a handle");
    a.lui(T0, HANDLE);
    a.subu(T0, A0, T0);
    a.var(T1, EVENT_COUNT);
    a.sltu(V0, T0, T1);
    a.if_zero(V0, "no such event");
    // Times `SIZE`, which is 20.
    a.sll(T1, T0, 4);
    a.sll(T0, T0, 2);
    a.addu(T0, T0, T1);
    a.var(V1, EVENTS);
    a.addu(V1, V1, T0);
    a.lw(V0, STATE, V1);
    a.label("no such event");
    a.ret();

    // B 0Ch, 0Dh and 09h (PSF-2303): 1 whatever the handle is.
    for (name, state) in [("EnableEvent", WAITING), ("DisableEvent", OFF), ("CloseEvent", FREE)] {
        let frame = a.enter(name, &[], 0);
        a.call("event of a handle");
        a.if_zero(V0, &format!("{name}, done"));
        a.li(T0, state);
        a.sw(T0, STATE, V1);
        a.label(&format!("{name}, done"));
        a.li(V0, 1);
        a.leave(&frame);
    }

    // PSF-1005, PSF-2325. Nobody delivers them before the disc drive is built.
    let frame = a.enter("open the disc's events", &[], 0);
    for spec in DISC_SPECS {
        a.li(A0, DISC);
        a.li(A1, spec);
        a.li(A2, BECOMES_READY);
        a.li(A3, 0);
        a.call("OpenEvent");
    }
    a.leave(&frame);
}

/// B 07h (PSF-2302, PSF-2304) and B 20h (PSF-2305).
fn deliver(a: &mut Assembler) {
    let frame = a.enter("DeliverEvent", &[S0, S1, S2, S3], 0);
    a.var(S0, EVENTS);
    a.var(S1, EVENT_COUNT);
    a.mov(S2, A0);
    a.mov(S3, A1);
    a.label("next event");
    a.blez(S1, "all delivered");
    a.addiu(S1, S1, -1);
    a.lw(T0, STATE, S0);
    a.lw(T1, CLASS, S0);
    a.lw(T2, SPEC, S0);
    a.sltiu(T0, T0, WAITING as i16);
    a.unless_zero(T0, "event done");
    a.bne(T1, S2, "event done");
    a.nop();
    a.bne(T2, S3, "event done");
    a.lw(T0, MODE, S0);
    a.li(T1, BECOMES_READY);
    a.beq(T0, T1, "make it ready");
    a.li(T1, RUNS);
    a.bne(T0, T1, "event done");
    // Own choice: PSF-2302 leaves unknown what no routine means, and what one
    // receives; nothing is run, and 0.
    a.get(T0, ROUTINE, S0);
    a.if_zero(T0, "event done");
    a.jalr(RA, T0);
    a.li(A0, 0);
    a.go("event done");
    a.label("make it ready");
    a.li(T0, READY);
    a.sw(T0, STATE, S0);
    a.label("event done");
    a.j("next event");
    a.addiu(S0, S0, SIZE as i16);
    // Own choice: PSF-2310 leaves the result unknown; 0.
    a.label("all delivered");
    a.mov(V0, ZERO);
    a.leave(&frame);

    a.label("UnDeliverEvent");
    a.var(T3, EVENTS);
    a.var(T4, EVENT_COUNT);
    a.li(T5, READY);
    a.li(T6, BECOMES_READY);
    a.li(T7, WAITING);
    a.label("next event to take back");
    a.blez(T4, "nothing");
    a.addiu(T4, T4, -1);
    // Own choice: PSF-2305 leaves the result unknown; 0, from "nothing".
    for (field, wanted) in [(STATE, T5), (CLASS, A0), (SPEC, A1), (MODE, T6)] {
        a.get(T0, field, T3);
        a.bne(T0, wanted, "taken back");
        a.nop();
    }
    a.sw(T7, STATE, T3);
    a.label("taken back");
    a.j("next event to take back");
    a.addiu(T3, T3, SIZE as i16);
}

fn ask_and_wait(a: &mut Assembler) {
    // B 0Bh (PSF-2306).
    let frame = a.enter("TestEvent", &[], 0);
    a.call("event of a handle");
    a.li(T0, READY);
    a.bne(V0, T0, "not ready");
    a.li(T0, WAITING);
    a.sw(T0, STATE, V1);
    a.li(V0, 1);
    a.leave(&frame);
    a.label("not ready");
    a.mov(V0, ZERO);
    a.leave(&frame);

    // B 0Ah (PSF-2307). An event that is switched off or closed meanwhile ends the
    // wait too. The fault of PSF-2308 "can" happen; here it does not.
    let frame = a.enter("WaitEvent", &[], 0);
    a.call("event of a handle");
    a.label("wait for the event");
    a.sltiu(T0, V0, WAITING as i16);
    a.unless_zero(T0, "not ready, and off");
    a.li(T0, READY);
    a.beq(V0, T0, "it came");
    a.nop();
    a.lw(V0, STATE, V1);
    a.go("wait for the event");
    a.label("it came");
    a.li(T0, WAITING);
    a.sw(T0, STATE, V1);
    a.li(V0, 1);
    a.leave(&frame);
    a.label("not ready, and off");
    a.mov(V0, ZERO);
    a.leave(&frame);
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::{Ps1, Stop};

    const FIRST: u32 = 0xF100_0005;

    /// PSF-1005, PSF-2301, PSF-2309, PSF-2325: with the default 16, a game gets 11.
    #[test]
    fn eleven_events_can_be_opened() {
        let mut asks = vec![ask(0xC0, 0x04, &[])];
        asks.resize(13, ask(0xB0, 0x08, &[1, 2, 0x2000, 0]));
        asks.push(ask(0xC0, 0x04, &[]));
        asks.push(ask(0xB0, 0x09, &[FIRST + 3]));
        asks.push(ask(0xB0, 0x08, &[1, 2, 0x2000, 0]));
        let (results, _) = results(&asks);
        assert_eq!(results[0], 5, "a choice: its number");
        let opened: Vec<_> = (0..11).map(|i| FIRST + i).collect();
        assert_eq!(results[1..12], opened);
        assert_eq!(results[12..], [u32::MAX, u32::MAX, 1, FIRST + 3]);
    }

    /// PSF-2302 to PSF-2307 with mode 2000h.
    #[test]
    fn an_event_that_becomes_ready() {
        let (class, spec) = (0xF400_0001, 4);
        let deliver = ask(0xB0, 0x07, &[class, spec]);
        let test = ask(0xB0, 0x0B, &[FIRST]);
        let (results, _) = results(&[
            ask(0xB0, 0x08, &[class, spec, 0x2000, 0]),
            // Off: it is not delivered, and waiting for it ends at once.
            deliver.clone(),
            test.clone(),
            ask(0xB0, 0x0A, &[FIRST]),
            // On, but another spec and another class.
            ask(0xB0, 0x0C, &[FIRST]),
            ask(0xB0, 0x07, &[class, spec + 1]),
            ask(0xB0, 0x07, &[class + 1, spec]),
            test.clone(),
            // Delivered, and seen once.
            deliver.clone(),
            test.clone(),
            test.clone(),
            deliver.clone(),
            ask(0xB0, 0x0A, &[FIRST]),
            test.clone(),
            // Delivered and taken back.
            deliver.clone(),
            ask(0xB0, 0x20, &[class, spec]),
            test.clone(),
            // Switched off.
            deliver.clone(),
            ask(0xB0, 0x0D, &[FIRST]),
            test,
        ]);
        let seen = [2, 3, 7, 9, 10, 12, 13, 16, 19].map(|i| results[i]);
        assert_eq!(seen, [0, 0, 0, 1, 0, 1, 0, 0, 0]);
        assert_eq!([4, 18].map(|i| results[i]), [1, 1]);
        assert_eq!(results[15], 0, "a choice, not a fact");
    }

    /// PSF-2303, PSF-2306, PSF-2307: handles that are none.
    #[test]
    fn a_handle_that_is_none() {
        for handle in [0, FIRST, FIRST + 11, u32::MAX, 0xFF00_0000] {
            let asks: Vec<_> = (0x09..=0x0D).map(|number| ask(0xB0, number, &[handle])).collect();
            let (results, _) = results(&asks);
            assert_eq!(results, [1, 0, 0, 1, 1], "{handle:X}h");
        }
    }

    /// PSF-2302: mode 1000h runs the routine and is never ready. With routine 0
    /// nothing is run, which is a choice.
    #[test]
    fn an_event_that_runs_a_routine() {
        let console = run(|a| {
            for index in 0..2 {
                a.li(A0, 9);
                a.li(A1, 1);
                a.li(A2, 0x1000);
                if index == 0 {
                    a.la(A3, "routine");
                } else {
                    a.li(A3, 0);
                }
                ask_with_registers(a, 0xB0, 0x08);
                a.mov(A0, V0);
                ask_with_registers(a, 0xB0, 0x0C);
            }
            call(a, &ask(0xB0, 0x07, &[9, 1]));
            call(a, &ask(0xB0, 0x0B, &[FIRST]));
            keep(a, V0, 1);
            a.beq(ZERO, ZERO, "over");
            a.nop();
            a.label("routine");
            a.lui(T0, (KEPT >> 16) as u16);
            a.get(T1, 0, T0);
            a.addiu(T1, T1, 1);
            a.sw(T1, 0, T0);
            a.ret();
            a.label("over");
        });
        assert_eq!([0, 1].map(|i| word(&console, KEPT + 4 * i)), [1, 0]);
    }

    /// Waits for five vertical blanks (PSF-2307, PSF-2323).
    fn waiting(a: &mut Assembler) {
        call(a, &ask(0xB0, 0x08, &[0xF200_0003, 2, 0x2000, 0]));
        a.mov(S0, V0);
        a.mov(A0, V0);
        ask_with_registers(a, 0xB0, 0x0C);
        call(a, &ask(0xB0, 0x04, &[3]));
        a.li(S1, 5);
        a.label("again");
        a.mov(A0, S0);
        ask_with_registers(a, 0xB0, 0x0A);
        a.addiu(S1, S1, -1);
        a.unless_zero(S1, "again");
        keep(a, V0, 0);
    }

    #[test]
    fn waiting_for_an_interrupt() {
        let console = run(waiting);
        assert_eq!(word(&console, KEPT), 1);
        let frames = console.machine.bus.video.frames;
        assert!((4..=6).contains(&frames), "{frames}");
    }

    /// All the BIOS knows is in the state: a run restored anywhere, start-up and
    /// interrupts included, continues the same.
    #[test]
    fn a_restored_run_continues_the_same() {
        let file = program(waiting);
        let mut whole = Ps1::with_bios(&file).unwrap();
        assert_eq!(whole.run(10_000_000), Stop::Returned);
        let end = whole.state_hash();
        let mut console = Ps1::with_bios(&file).unwrap();
        let mut restored = Ps1::with_bios(&file).unwrap();
        let mut points = 0;
        while console.run(19_997) == Stop::Limit {
            points += 1;
            restored.load_state(&console.save_state()).unwrap();
            assert_eq!(restored.run(10_000_000), Stop::Returned);
            assert_eq!(restored.state_hash(), end, "saved at point {points}");
        }
        assert!(points > 10, "{points}");
    }
}
