//! The timers and the vertical blank: services, and the BIOS's own handlers for
//! their interrupts.

use super::super::asm::{reg::*, Assembler};
use super::card_ram::{CARDS_ON, PADS_ON};
use super::exceptions::{DEVICES_AT, MASK, REQUESTS};
use super::ram::{self, *};

/// The registers of timer 0. The next timer's are `10h` on (PSF-2010).
const COUNT: i16 = 0x1100;
const MODE: i16 = 0x1104;
const TARGET: i16 = 0x1108;

/// The interrupt bits of the three timers and of the vertical blank (PSF-2003).
const BITS: [u16; 4] = [1 << 4, 1 << 5, 1 << 6, 1 << 0];
/// The class of the first timer's event, and the spec of all four (PSF-2323).
const CLASS: u32 = 0xF200_0000;
const SPEC: u32 = 2;

pub(super) fn write(a: &mut Assembler) {
    services(a);
    // PSF-2102, PSF-2323, PSF-2506.
    for (t, bit) in BITS.into_iter().enumerate() {
        let t = t as u32;
        let not = format!("not timer {t}");
        let frame = a.enter(&format!("handle timer {t}"), &[], 0);
        a.lui(T2, DEVICES_AT);
        a.lw(T0, REQUESTS, T2);
        a.lw(T1, MASK, T2);
        a.nop();
        a.and(T0, T0, T1);
        a.andi(T0, T0, bit);
        a.if_zero(T0, &not);
        a.li(A0, CLASS + t);
        a.li(A1, SPEC);
        a.call("DeliverEvent");
        a.var(T0, ENDS_AT_ONCE + 4 * t);
        a.if_zero(T0, &not);
        if t == 3 {
            // The controllers and cards, if they are read, still need this blank
            // (PSF-3203); their handler in chain 2 does the rest.
            a.li(T1, PADS_ON);
            a.lw(T0, 0, T1);
            a.lw(T1, (CARDS_ON - PADS_ON) as i16, T1);
            a.nop();
            a.or(T0, T0, T1);
            a.unless_zero(T0, &not);
        }
        a.lui(T2, DEVICES_AT);
        a.li(T0, !u32::from(bit));
        a.sw(T0, REQUESTS, T2);
        a.go("ReturnFromException");
        a.label(&not);
        a.mov(V0, ZERO);
        a.leave(&frame);
    }
}

fn services(a: &mut Assembler) {
    // For timers 0 to 2, `T2` is the base of the registers. For more, 0 at once.
    let timer_only = |a: &mut Assembler| {
        a.sltiu(T0, A0, 3);
        a.if_zero(T0, "nothing");
        a.sll(T0, A0, 4);
        a.lui(T2, DEVICES_AT);
        a.addu(T2, T2, T0);
    };

    // B 02h (PSF-2501, PSF-2502).
    a.label("init_timer");
    timer_only(a);
    a.sw(ZERO, MODE, T2);
    a.sw(A1, TARGET, T2);
    // Flags bit 4 becomes bit 0, the opposite of bit 0 bit 8, and bit 12 bit 4.
    a.srl(T0, A2, 4);
    a.andi(T0, T0, 1);
    a.nor(T1, A2, ZERO);
    a.andi(T1, T1, 1);
    a.sll(T1, T1, 8);
    a.or(T0, T0, T1);
    a.srl(T1, A2, 8);
    a.andi(T1, T1, 1 << 4);
    a.or(T0, T0, T1);
    a.ori(T0, T0, 0x48);
    a.sw(T0, MODE, T2);
    a.ret_with(1);

    // B 03h (PSF-2503).
    a.label("get_timer");
    timer_only(a);
    a.lhu(V0, COUNT, T2);
    a.ret();

    // B 06h (PSF-2505).
    a.label("restart_timer");
    timer_only(a);
    a.sw(ZERO, COUNT, T2);
    a.ret_with(1);

    // B 04h and 05h (PSF-2504). Above 3 the fact is that the mask changes
    // unpredictably; here it does not change.
    a.label("enable_timer_irq");
    a.sltiu(T0, A0, 4);
    a.if_zero(T0, "nothing");
    a.la(T1, "the timers' bits");
    a.sll(T0, A0, 2);
    a.addu(T1, T1, T0);
    a.lw(T1, 0, T1);
    a.lui(T2, DEVICES_AT);
    a.get(T0, MASK, T2);
    a.or(T0, T0, T1);
    a.sw(T0, MASK, T2);
    a.jr(RA);
    a.sltiu(V0, A0, 3);

    a.label("disable_timer_irq");
    a.sltiu(T0, A0, 4);
    a.if_zero(T0, "timer disabled");
    a.la(T1, "the timers' bits");
    a.sll(T0, A0, 2);
    a.addu(T1, T1, T0);
    a.lw(T1, 0, T1);
    a.lui(T2, DEVICES_AT);
    a.get(T0, MASK, T2);
    a.nor(T1, T1, ZERO);
    a.and(T0, T0, T1);
    a.sw(T0, MASK, T2);
    a.label("timer disabled");
    a.ret_with(1);
    a.label("the timers' bits");
    BITS.iter().for_each(|&bit| a.word(u32::from(bit)));

    // C 0Ah (PSF-2506).
    a.label("ChangeClearRCnt");
    a.sltiu(T0, A0, 4);
    a.if_zero(T0, "nothing");
    a.sll(T0, A0, 2);
    a.lui(T1, ram::UPPER);
    a.addu(T0, T0, T1);
    a.lw(V0, ram::lower(ENDS_AT_ONCE), T0);
    a.jr(RA);
    a.sw(A1, ram::lower(ENDS_AT_ONCE), T0);

    // B 5Bh. Own choice: PSF-2507 leaves unknown which value does what and what is
    // returned; as with ChangeClearRCnt 0 is the one that stops it, and 0.
    a.label("ChangeClearPAD");
    a.set_var(A0, PADS_ACKNOWLEDGE);
    a.ret_with(0);
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::Ps1;

    fn register(console: &mut Ps1, at: u32) -> u32 {
        use pipit_mips::Bus as _;
        let mut clock = console.machine.cpu.clock;
        console.machine.bus.read(&mut clock, 0x1F80_0000 + at, 4).unwrap()
    }

    /// PSF-2501, PSF-2502. The target is far, so that the timer has not met it.
    #[test]
    fn a_timer_gets_target_and_mode() {
        for (flags, mode) in
            [(0, 0x148), (1, 0x48), (0x11, 0x49), (0x1001, 0x58), (0x1010, 0x159), (!0, 0x59)]
        {
            let (results, mut console) = results(&[ask(0xB0, 0x02, &[1, 0xFFF0, flags])]);
            assert_eq!(results, [1]);
            assert_eq!(register(&mut console, 0x1118) & 0xFFFF, 0xFFF0);
            assert_eq!(register(&mut console, 0x1114) & 0x3FF, mode, "flags {flags:X}h");
        }
        let (results, mut console) = results(&[ask(0xB0, 0x02, &[3, 0xFFF0, 0])]);
        assert_eq!((results[0], register(&mut console, 0x1134)), (0, 0));
    }

    /// PSF-2503, PSF-2505.
    #[test]
    fn a_count_is_read_and_set_back() {
        let console = run(|a| {
            call(a, &ask(0xB0, 0x02, &[2, 0xFFFF, 1]));
            (0..1000).for_each(|_| a.nop());
            call(a, &ask(0xB0, 0x03, &[2]));
            keep(a, V0, 0);
            call(a, &ask(0xB0, 0x06, &[2]));
            keep(a, V0, 1);
            call(a, &ask(0xB0, 0x03, &[2]));
            keep(a, V0, 2);
            for (i, number) in [3, 6].into_iter().enumerate() {
                call(a, &ask(0xB0, number, &[3]));
                keep(a, V0, 3 + i as u32);
            }
        });
        let kept: Vec<_> = (0..5).map(|i| word(&console, KEPT + 4 * i)).collect();
        assert!((1000..0x1_0000).contains(&kept[0]) && kept[2] < 1000, "{kept:?}");
        assert_eq!((kept[1], kept[3], kept[4]), (1, 0, 0));
    }

    /// PSF-2504. Interrupts are off, so that none comes.
    #[test]
    fn the_mask_bits() {
        let console = run(|a| {
            a.li(A0, 1);
            a.syscall();
            a.lui(T0, DEVICES_AT);
            a.li(T1, 8);
            a.sw(T1, MASK, T0);
            let mut index = 0;
            for number in [4, 5] {
                for t in 0..4 {
                    call(a, &ask(0xB0, number, &[t]));
                    keep(a, V0, index);
                    a.lui(T0, DEVICES_AT);
                    a.get(T0, MASK, T0);
                    keep(a, T0, index + 1);
                    index += 2;
                }
            }
        });
        let kept: Vec<_> = (0..16).map(|i| word(&console, KEPT + 4 * i)).collect();
        assert_eq!(kept[..8], [1, 0x18, 1, 0x38, 1, 0x78, 0, 0x79]);
        assert_eq!(kept[8..], [1, 0x69, 1, 0x49, 1, 9, 1, 8]);
    }

    /// PSF-2506: the earlier flag comes back. That it is 1 at first is a choice.
    #[test]
    fn whether_an_interrupt_ends_at_once() {
        let (results, _) = results(&[
            ask(0xC0, 0x0A, &[3, 0]),
            ask(0xC0, 0x0A, &[3, 1]),
            ask(0xC0, 0x0A, &[3, 1]),
            ask(0xC0, 0x0A, &[0, 1]),
        ]);
        assert_eq!(results, [1, 0, 1, 1]);
    }

    /// PSF-2323, PSF-2506: each timer has its event, and the BIOS acknowledges.
    #[test]
    fn each_timer_has_its_event() {
        let mut console = run(|a| {
            for t in 0..3 {
                call(a, &ask(0xB0, 0x08, &[0xF200_0000 + t, 2, 0x2000, 0]));
                a.mov(S0, V0);
                a.mov(A0, V0);
                ask_with_registers(a, 0xB0, 0x0C);
                call(a, &ask(0xB0, 0x02, &[t, 0x4000, 0x1001]));
                call(a, &ask(0xB0, 0x04, &[t]));
                a.mov(A0, S0);
                ask_with_registers(a, 0xB0, 0x0A);
                keep(a, V0, t);
                call(a, &ask(0xB0, 0x05, &[t]));
                a.lui(T0, DEVICES_AT);
                a.sw(ZERO, MODE + 0x10 * t as i16, T0);
                a.sw(ZERO, REQUESTS, T0);
            }
        });
        assert_eq!([0, 1, 2].map(|t| word(&console, KEPT + 4 * t)), [1, 1, 1]);
        assert_eq!(register(&mut console, 0x1070) & 0x70, 0);
    }

    /// PSF-2507: a choice, not a fact.
    #[test]
    fn what_the_pad_service_does_with_the_blank() {
        let (results, console) = results(&[ask(0xB0, 0x5B, &[1]), ask(0xB0, 0x5B, &[0])]);
        assert_eq!(results, [0, 0]);
        assert!(console.unknown_requests().list().is_empty());
    }
}
