//! The controller port, byte by byte, and the controllers: their services, and the
//! handler that reads them at every vertical blank.

use super::super::asm::{reg::*, Assembler};
use super::card_ram::*;
use super::exceptions::{DEVICES_AT, MASK, REQUESTS};
use super::ram::{ENDS_AT_ONCE, PADS_ACKNOWLEDGE};

/// The port's registers (PSF-3002 to PSF-3006).
pub(super) const DATA: i16 = 0x1040;
const STATE: i16 = 0x1044;
const MODE: i16 = 0x1048;
const CONTROL: i16 = 0x104A;
const SPEED: i16 = 0x104E;
/// Bits of the status register (PSF-3003).
const RECEIVED: u16 = 1 << 1;
const ACK_IS_LOW: u16 = 1 << 7;
/// Bits of the control register (PSF-3005): send, select, interrupt on `/ACK`.
const TALK: u32 = 1 << 0 | 1 << 1 | 1 << 12;
const CLEAR: u16 = 1 << 4;
const RESET: u32 = 1 << 6;
const SECOND_SLOT_SHIFT: u32 = 13;
/// 8 bits without parity, clock idle high, factor 1; and the usual speed (PSF-3004,
/// PSF-3006).
const EIGHT_BITS: u32 = 1 | 3 << 2;
const USUAL_SPEED: u32 = 0x88;

/// The port's interrupt and the vertical blank's (PSF-2003).
pub(super) const PORT_BIT: u16 = 1 << 7;
pub(super) const BLANK_BIT: u16 = 1 << 0;

/// Turns of a loop of 13 cycles in 100 µs of 33.8688 MHz, after which the original
/// gives up as well (PSF-3009). A byte itself takes a third of it (PSF-3006).
const PATIENCE: u32 = 3387 / 13;

/// The room for a controller in a buffer (PSF-3203).
const ROOM: u32 = 0x22;
/// What the status byte of a buffer says (PSF-3202).
const NO_ANSWER: u32 = 0xFF;
/// What a read sends, and the second identity byte (PSF-3101, PSF-3102).
const PAD_ADDRESS: u32 = 0x01;
const PAD_READ: u32 = 0x42;
const IDENTITY: i16 = 0x5A;
/// Low identity bytes (PSF-3103).
const DIGITAL: i16 = 0x41;
const TWIST: i16 = 0x23;
/// PSF-3207.
const TWIST_BITS: u16 = 0x07C7;
const NO_BUTTONS: u32 = 0xFFFF;

/// PSF-3205: this and the next.
const PAD_TYPE: u32 = 0x2000_0000;

pub(super) fn write(a: &mut Assembler) {
    port(a);
    read(a);
    values(a);
    services(a);
    blank(a);
}

fn port(a: &mut Assembler) {
    // Selects slot `A0`, 0 or 1, after bringing the port to a known state.
    a.label("select the slot");
    a.lui(T8, DEVICES_AT);
    a.li(T0, RESET);
    a.sh(T0, CONTROL, T8);
    a.li(T0, EIGHT_BITS);
    a.sh(T0, MODE, T8);
    a.li(T0, USUAL_SPEED);
    a.sh(T0, SPEED, T8);
    a.li(T0, !u32::from(PORT_BIT));
    a.sw(T0, REQUESTS, T8);
    a.li(T0, TALK);
    a.sll(T1, A0, SECOND_SLOT_SHIFT);
    a.or(T0, T0, T1);
    a.sh(T0, CONTROL, T8);
    a.ret();

    a.label("release the port");
    a.lui(T8, DEVICES_AT);
    a.sh(ZERO, CONTROL, T8);
    a.li(T0, !u32::from(PORT_BIT));
    a.sw(T0, REQUESTS, T8);
    a.ret();

    // Sends `A0` and gives back the answer in `V0`. If `A1` is not 0 the device
    // has to be ready for another byte afterwards. `V1` is 0 if it did not come
    // to that in time (PSF-3009).
    a.label("exchange a byte");
    a.lui(T8, DEVICES_AT);
    a.sb(A0, DATA, T8);
    a.li(T0, PATIENCE);
    a.label("wait for the answer");
    a.get(T1, STATE, T8);
    a.andi(T1, T1, RECEIVED);
    a.unless_zero(T1, "answered");
    a.bgtz(T0, "wait for the answer");
    a.addiu(T0, T0, -1);
    a.label("nobody there");
    a.jr(RA);
    a.li(V1, 0);
    a.label("answered");
    a.lbu(V0, DATA, T8);
    a.if_zero(A1, "exchanged");
    a.li(T0, PATIENCE);
    a.label("wait until it is ready");
    a.get(T1, REQUESTS, T8);
    a.andi(T1, T1, PORT_BIT);
    a.unless_zero(T1, "take the interrupt");
    a.bgtz(T0, "wait until it is ready");
    a.addiu(T0, T0, -1);
    a.go("nobody there");

    // Acknowledges the port's interrupt: first here, then at the port (PSF-2006),
    // which has to wait for `/ACK` to rise (PSF-3011).
    a.label("take the interrupt");
    a.lui(T8, DEVICES_AT);
    a.li(T0, !u32::from(PORT_BIT));
    a.sw(T0, REQUESTS, T8);
    a.li(T0, PATIENCE);
    a.label("wait for the line to rise");
    a.get(T1, STATE, T8);
    a.andi(T1, T1, ACK_IS_LOW);
    a.if_zero(T1, "it rose");
    a.bgtz(T0, "wait for the line to rise");
    a.addiu(T0, T0, -1);
    a.label("it rose");
    a.lhu(T0, CONTROL, T8);
    a.nop();
    a.ori(T0, T0, CLEAR);
    a.sh(T0, CONTROL, T8);
    a.label("exchanged");
    a.jr(RA);
    a.li(V1, 1);
}

/// Reads the controller in slot `A0` into the buffer `A1`, if there is a buffer
/// (PSF-3101, PSF-3102, PSF-3202, PSF-3203). The status byte comes last, so that a
/// program that watches it finds the rest there (PSF-2508).
fn read(a: &mut Assembler) {
    let frame = a.enter("read a controller", &[S0, S1, S2], 0);
    a.if_zero(A1, "no buffer");
    a.mov(S0, A1);
    a.call("select the slot");
    a.li(A0, PAD_ADDRESS);
    a.li(A1, 1);
    a.call("exchange a byte");
    a.if_zero(V1, "no controller");
    a.li(A0, PAD_READ);
    a.li(A1, 1);
    a.call("exchange a byte");
    a.if_zero(V1, "no controller");
    a.mov(S1, V0);
    a.li(A0, 0);
    a.li(A1, 1);
    a.call("exchange a byte");
    a.if_zero(V1, "no controller");
    a.addiu(T0, V0, -IDENTITY);
    a.unless_zero(T0, "no controller");
    a.sb(S1, 1, S0);
    // Two bytes for each word there is; 0 means 16 words. `S1` counts what is left
    // and `S2` is where it goes.
    a.andi(S1, S1, 0xF);
    a.unless_zero(S1, "words counted");
    a.li(S1, 16);
    a.label("words counted");
    a.sll(S1, S1, 1);
    a.addiu(S2, S0, 2);
    a.label("next byte of the controller");
    a.addiu(S1, S1, -1);
    a.li(A0, 0);
    a.mov(A1, S1);
    a.call("exchange a byte");
    a.if_zero(V1, "no controller");
    a.sb(V0, 0, S2);
    a.addiu(S2, S2, 1);
    a.unless_zero(S1, "next byte of the controller");
    a.j("controller read");
    a.sb(ZERO, 0, S0);
    a.label("no controller");
    a.li(T0, NO_ANSWER);
    a.sb(T0, 0, S0);
    a.label("controller read");
    a.call("release the port");
    a.label("no buffer");
    a.leave(&frame);
}

/// The value of PAD_dr (PSF-3206, PSF-3207).
fn values(a: &mut Assembler) {
    let frame = a.enter("both controllers' buttons", &[S0], 0);
    a.li(A0, PAD_BUFFERS);
    a.get(A0, 0, A0);
    a.call("buttons in a buffer");
    a.mov(S0, V0);
    a.li(A0, PAD_BUFFERS);
    a.get(A0, 4, A0);
    a.call("buttons in a buffer");
    a.sll(V0, V0, 16);
    a.or(V0, V0, S0);
    a.leave(&frame);

    // Of the buffer at `A0`, with the two bytes swapped.
    a.label("buttons in a buffer");
    a.if_zero(A0, "no buttons");
    a.lbu(T0, 0, A0);
    a.li(T1, NO_ANSWER);
    a.beq(T0, T1, "no buttons");
    a.lbu(T0, 1, A0);
    a.lbu(T1, 2, A0);
    a.lbu(V0, 3, A0);
    a.sll(T1, T1, 8);
    a.or(V0, V0, T1);
    a.addiu(T1, T0, -DIGITAL);
    a.if_zero(T1, "buttons known");
    a.addiu(T1, T0, -TWIST);
    a.unless_zero(T1, "no buttons");
    // Own choice: PSF-3207 leaves unknown which input clears which of bits 6 and 7;
    // none does, and the two are never pressed. The bits are taken to be those of
    // the value PAD_dr gives.
    a.ori(V0, V0, TWIST_BITS);
    a.label("buttons known");
    a.ret();
    a.label("no buttons");
    a.ret_with(NO_BUTTONS);
}

fn services(a: &mut Assembler) {
    // B 12h (PSF-3201). Own choice: the result is unknown; 0, as for the next two.
    let frame = a.enter("InitPAD2", &[S0, S1, S2], 0);
    a.mov(S0, A0);
    a.mov(S1, A2);
    a.mov(S2, A3);
    a.call("bzero");
    a.mov(A0, S1);
    a.mov(A1, S2);
    a.call("bzero");
    a.li(T0, PAD_BUFFERS);
    a.sw(S0, 0, T0);
    a.sw(S1, 4, T0);
    a.li(T1, NOWHERE);
    a.sw(T1, (PAD_VALUE_TO - PAD_BUFFERS) as i16, T0);
    a.mov(V0, ZERO);
    a.leave(&frame);

    // B 13h (PSF-3203).
    a.label("StartPAD2");
    a.li(T0, 1);
    a.li(T1, PADS_ON);
    a.sw(T0, 0, T1);
    a.li(T1, u32::from(BLANK_BIT));
    // Lets the interrupts in `T1` through.
    a.label("let interrupts through");
    a.lui(T8, DEVICES_AT);
    a.get(T0, MASK, T8);
    a.or(T0, T0, T1);
    a.sw(T0, MASK, T8);
    a.ret_with(0);

    // B 14h (PSF-3204): the cards stop too.
    a.label("StopPAD2");
    a.li(T1, PADS_ON);
    a.sw(ZERO, 0, T1);
    a.go("StopCARD2");

    // B 15h (PSF-3205, PSF-3208). The two unused arguments go where the caller
    // left room for them.
    let frame = a.enter("PAD_init2", &[S0], 0);
    a.sw(A2, frame.size() + 8, SP);
    a.sw(A3, frame.size() + 0xC, SP);
    a.srl(T0, A0, 1);
    a.li(T1, PAD_TYPE >> 1);
    a.bne(T0, T1, "no such type");
    a.mov(S0, A1);
    a.li(A0, OWN_BUFFERS);
    a.li(A1, ROOM);
    a.li(A2, OWN_BUFFERS + 0x24);
    a.li(A3, ROOM);
    a.call("InitPAD2");
    a.li(T0, PAD_VALUE_TO);
    a.sw(S0, 0, T0);
    a.call("StartPAD2");
    a.li(V0, 2);
    a.leave(&frame);
    a.label("no such type");
    a.mov(V0, ZERO);
    a.leave(&frame);

    // B 16h (PSF-3206, PSF-3208).
    let frame = a.enter("PAD_dr", &[], 0);
    a.call("both controllers' buttons");
    a.li(T0, PAD_VALUE_TO);
    a.get(T0, 0, T0);
    a.unless_zero(T0, "not to address 0");
    a.sw(V0, 0, ZERO);
    a.label("not to address 0");
    a.leave(&frame);
}

/// The handler of the vertical blank in chain 2 (PSF-2102): the controllers, then
/// the card whose turn it is.
///
/// A handler in chain 1 acknowledges the blank and ends the exception if it was told
/// to (PSF-2506). While this one has something to do it leaves both to it.
fn blank(a: &mut Assembler) {
    let frame = a.enter("handle the controllers", &[], 0);
    a.lui(T8, DEVICES_AT);
    a.lw(T0, REQUESTS, T8);
    a.lw(T1, MASK, T8);
    a.nop();
    a.and(T0, T0, T1);
    a.andi(T0, T0, BLANK_BIT);
    a.if_zero(T0, "no controllers now");
    a.li(T2, PADS_ON);
    a.lw(T0, 0, T2);
    a.lw(T1, (CARDS_ON - PADS_ON) as i16, T2);
    a.nop();
    a.or(T1, T0, T1);
    a.if_zero(T1, "no controllers now");
    a.if_zero(T0, "controllers read");
    // A card still at work has the line. A sector fits into a frame, so that is
    // rare.
    a.li(T1, ON_THE_LINE);
    a.get(T1, 0, T1);
    a.unless_zero(T1, "controllers read");
    for slot in [0, 1] {
        a.li(T0, PAD_BUFFERS);
        a.lw(A1, 4 * slot, T0);
        a.li(A0, slot as u32);
        a.call("read a controller");
    }
    // PSF-3208: a destination, but not 0.
    a.li(T0, PAD_VALUE_TO);
    a.get(T0, 0, T0);
    a.addiu(T0, T0, 1);
    a.sltiu(T0, T0, 2);
    a.unless_zero(T0, "controllers read");
    a.call("both controllers' buttons");
    a.li(T0, PAD_VALUE_TO);
    a.get(T0, 0, T0);
    a.sw(V0, 0, T0);
    a.label("controllers read");
    a.li(T0, CARDS_ON);
    a.get(T0, 0, T0);
    a.if_zero(T0, "cards had their turn");
    a.call("give a card its turn");
    a.label("cards had their turn");

    a.lui(T8, DEVICES_AT);
    a.li(T1, !u32::from(BLANK_BIT));
    a.var(T0, ENDS_AT_ONCE + 4 * 3);
    a.if_zero(T0, "chain 1 did not end it");
    a.sw(T1, REQUESTS, T8);
    a.go("ReturnFromException");
    a.label("chain 1 did not end it");
    a.var(T0, PADS_ACKNOWLEDGE);
    a.if_zero(T0, "no controllers now");
    a.sw(T1, REQUESTS, T8);
    a.label("no controllers now");
    a.mov(V0, ZERO);
    a.leave(&frame);
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::Ps1;

    /// Two buffers in a program.
    const FIRST: u32 = KEPT + 0x100;
    const SECOND: u32 = KEPT + 0x140;

    fn init() -> Ask {
        ask(0xB0, 0x12, &[FIRST, 0x22, SECOND, 0x22])
    }

    /// Waits for the next read the way games do (PSF-2508).
    fn wait_for_a_read(a: &mut Assembler, name: &str) {
        a.li(T0, FIRST);
        a.li(T1, 0x55);
        a.sb(T1, 0, T0);
        a.label(name);
        a.lbu(T2, 0, T0);
        a.nop();
        a.beq(T2, T1, name);
        a.nop();
    }

    /// Passes time: about three picture frames.
    fn wait_long(a: &mut Assembler, name: &str) {
        a.li(T0, 600_000);
        a.label(name);
        a.bgtz(T0, name);
        a.addiu(T0, T0, -1);
    }

    fn kept(console: &Ps1, count: u32) -> Vec<u32> {
        (0..count).map(|i| word(console, KEPT + 4 * i)).collect()
    }

    /// PSF-3201, PSF-3202: zeros, and nothing is read yet. The result is a choice.
    #[test]
    fn the_buffers_are_cleared() {
        let console = run(|a| {
            call(a, &ask(0xA0, 0x2B, &[FIRST, 0xEE, 0x80]));
            call(a, &init());
            keep(a, V0, 0);
            wait_long(a, "wait");
        });
        assert_eq!(kept(&console, 1), [0]);
        for buffer in [FIRST, SECOND] {
            assert_eq!(bytes(&console, buffer, 0x22), [0; 0x22]);
            assert_eq!(bytes(&console, buffer + 0x22, 2), [0xEE; 2]);
        }
    }

    /// PSF-3101 to PSF-3104, PSF-3202, PSF-3203, PSF-2508, PSF-3009.
    #[test]
    fn both_slots_are_read_at_every_blank() {
        for second in [false, true] {
            let prepare = |console: &mut Ps1| {
                console.set_keys(0, 1 << 14 | 1 << 3);
                console.plug_pad(1, second);
                console.set_keys(1, 1 << 4);
            };
            let console = run_on(prepare, |a| {
                call(a, &init());
                call(a, &ask(0xB0, 0x13, &[]));
                wait_for_a_read(a, "once");
                wait_for_a_read(a, "again");
            });
            assert_eq!(bytes(&console, FIRST, 5), [0, 0x41, 0xF7, 0xBF, 0]);
            let other = if second { [0, 0x41, 0xEF, 0xFF] } else { [0xFF, 0, 0, 0] };
            assert_eq!(bytes(&console, SECOND, 4), other);
        }
    }

    /// PSF-3204. What the buffer holds after the stop stays.
    #[test]
    fn reading_stops() {
        let console = run(|a| {
            call(a, &init());
            call(a, &ask(0xB0, 0x13, &[]));
            wait_for_a_read(a, "once");
            call(a, &ask(0xB0, 0x14, &[]));
            a.li(T0, FIRST);
            a.li(T1, 0x55);
            a.sb(T1, 0, T0);
            wait_long(a, "wait");
        });
        assert_eq!(bytes(&console, FIRST, 2), [0x55, 0x41]);
    }

    /// PSF-3205, PSF-3206, PSF-3208, with a destination.
    #[test]
    fn the_older_way_to_read() {
        const TO: u32 = KEPT + 0x80;
        let console = run_on(
            |console| console.set_keys(0, 1 << 14),
            |a| {
                call(a, &ask(0xB0, 0x15, &[0x2000_0002, TO, 7, 8]));
                keep(a, V0, 0);
                call(a, &ask(0xB0, 0x15, &[0x2000_0001, TO, 7, 8]));
                keep(a, V0, 1);
                a.lw(T0, 8, SP);
                a.lw(T1, 0xC, SP);
                keep(a, T0, 2);
                keep(a, T1, 3);
                wait_long(a, "wait");
                call(a, &ask(0xB0, 0x16, &[]));
                keep(a, V0, 4);
            },
        );
        // Cross is bit 14, and the two bytes change places.
        assert_eq!(kept(&console, 5), [0, 2, 7, 8, 0xFFFF_FFBF]);
        assert_eq!(word(&console, TO), 0xFFFF_FFBF);
    }

    /// PSF-3208: with destination 0 the value goes to address 0 when PAD_dr is
    /// called, and not by itself.
    #[test]
    fn the_value_at_address_0() {
        let console = run(|a| {
            call(a, &ask(0xB0, 0x15, &[0x2000_0000, 0, 0, 0]));
            wait_long(a, "wait");
            a.get(T0, 0, ZERO);
            keep(a, T0, 0);
            call(a, &ask(0xB0, 0x16, &[]));
            a.get(T0, 0, ZERO);
            keep(a, T0, 1);
        });
        let kept = kept(&console, 2);
        assert_ne!(kept[0], u32::MAX);
        assert_eq!(kept[1], u32::MAX);
    }

    /// PSF-3206, PSF-3207, with buffers as other controllers leave them. That bits 6
    /// and 7 stay set for a twist controller is a choice.
    #[test]
    fn buttons_of_other_controllers() {
        for (buffer, value) in [
            ([0x00, 0x41, 0x12, 0x34], 0x1234),
            ([0x00, 0x73, 0x12, 0x34], 0xFFFF),
            ([0xFF, 0x41, 0x12, 0x34], 0xFFFF),
            ([0x00, 0x00, 0x00, 0x00], 0xFFFF),
            ([0x00, 0x23, 0x00, 0x00], 0x07C7),
            ([0x00, 0x23, 0x10, 0x08], 0x17CF),
        ] {
            let word = u32::from_le_bytes(buffer);
            let console = run(|a| {
                call(a, &init());
                a.li(T0, FIRST);
                a.li(T1, word);
                a.sw(T1, 0, T0);
                call(a, &ask(0xB0, 0x16, &[]));
                keep(a, V0, 0);
            });
            assert_eq!(kept(&console, 1), [0xFFFF_0000 | value], "{buffer:X?}");
        }
    }

    /// PSF-2507 and PSF-2506: a program's own handler behind the BIOS's sees the
    /// blank only if both were told to leave it. That 0 is the value for it is a
    /// choice for ChangeClearPAD.
    #[test]
    fn who_acknowledges_the_blank() {
        for (chain_1, pads, seen) in [(1, 1, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)] {
            let console = run(|a| {
                a.la(A1, "element");
                a.li(A0, 3);
                ask_with_registers(a, 0xC0, 0x02);
                call(a, &ask(0xC0, 0x0A, &[3, chain_1]));
                call(a, &ask(0xB0, 0x5B, &[pads]));
                call(a, &init());
                call(a, &ask(0xB0, 0x13, &[]));
                wait_for_a_read(a, "once");
                wait_for_a_read(a, "again");
                a.beq(ZERO, ZERO, "over");
                a.nop();
                a.label("element");
                a.word(0);
                a.word(0);
                a.address_of("look at the blank");
                a.word(0);
                a.label("look at the blank");
                a.lui(T0, DEVICES_AT);
                a.get(T1, REQUESTS, T0);
                a.andi(T1, T1, BLANK_BIT);
                a.if_zero(T1, "not there");
                keep(a, T1, 0);
                a.li(T1, !u32::from(BLANK_BIT));
                a.sw(T1, REQUESTS, T0);
                a.label("not there");
                a.ret_with(0);
                a.label("over");
            });
            assert_eq!(kept(&console, 1), [seen], "{chain_1} {pads}");
            assert_eq!(bytes(&console, FIRST, 2), [0, 0x41]);
        }
    }

    /// A state holds all of it, also in the middle of a read.
    #[test]
    fn a_restored_run_reads_the_same() {
        let file = program(|a| {
            call(a, &init());
            call(a, &ask(0xB0, 0x13, &[]));
            wait_for_a_read(a, "once");
            wait_for_a_read(a, "again");
        });
        let mut whole = Ps1::with_bios(&file).unwrap();
        while whole.machine.bus.port.next_event() == u64::MAX {
            assert_eq!(whole.step(), None);
        }
        let mut restored = Ps1::with_bios(&file).unwrap();
        restored.load_state(&whole.save_state()).unwrap();
        assert_eq!(whole.run(10_000_000), crate::Stop::Returned);
        assert_eq!(restored.run(10_000_000), crate::Stop::Returned);
        assert_eq!(whole.state_hash(), restored.state_hash());
    }
}
