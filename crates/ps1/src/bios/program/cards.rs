//! Memory cards: the services for single sectors, the card as a device for files
//! (`files.rs`), and the handler that carries a sector over the line. What the bytes
//! mean and what is in the directory is worked out in Rust (`parts/cards.rs`).

use super::super::asm::{reg::*, Assembler};
use super::super::parts;
use super::card_ram::*;
use super::exceptions::{DEVICES_AT, MASK, REQUESTS};
use super::pads::{BLANK_BIT, DATA, PORT_BIT};

/// Nothing is under way (PSF-4212).
const READY: u32 = 1;

pub(super) fn write(a: &mut Assembler) {
    transfer(a);
    service(a);
    sectors(a);
    status_and_modes(a);
    device(a);
}

/// Reads one of the words of `card_ram`.
fn load(a: &mut Assembler, register: u32, at: u32) {
    a.li(register, at);
    a.get(register, 0, register);
}

/// Writes one, by way of `AT`.
fn store(a: &mut Assembler, register: u32, at: u32) {
    a.li(AT, at);
    a.sw(register, 0, AT);
}

fn transfer(a: &mut Assembler) {
    // At the vertical blank (PSF-4205). A sector that is no further than at the last
    // blank gets no answer any more; otherwise it goes on. If none is on its way the
    // turn passes, and the slot whose turn it is begins with what waits there.
    let frame = a.enter("give a card its turn", &[S0], 0);
    load(a, S0, ON_THE_LINE);
    a.if_zero(S0, "the line is free");
    a.lw(T0, slot::NUMBER as i16, S0);
    a.lw(T1, slot::SEEN as i16, S0);
    a.nop();
    a.sw(T0, slot::SEEN as i16, S0);
    a.beq(T0, T1, "no card answers");
    a.nop();
    a.leave(&frame);

    a.label("the line is free");
    load(a, T0, TURN);
    a.xori(T1, T0, 1);
    store(a, T1, TURN);
    a.li(S0, SLOTS);
    a.if_zero(T0, "the turn is known");
    a.li(S0, SLOTS + slot::SIZE);
    a.label("the turn is known");
    a.get(T1, slot::PHASE as i16, S0);
    a.addiu(T1, T1, -(phase::WAITS as i16));
    a.unless_zero(T1, "nothing waits");
    a.mov(A0, T0);
    a.call("select the slot");
    a.lw(A0, slot::ADDRESS as i16, S0);
    a.li(A1, 1);
    a.call("exchange a byte");
    a.if_zero(V1, "no card answers");
    a.li(T0, phase::ON_ITS_WAY);
    a.sw(T0, slot::PHASE as i16, S0);
    a.li(T0, u32::MAX);
    a.sw(T0, slot::SEEN as i16, S0);
    store(a, S0, ON_THE_LINE);
    a.mov(A0, V0);
    a.mov(A1, S0);
    a.call("go on with the card");
    a.label("nothing waits");
    a.leave(&frame);
    a.label("no card answers");
    a.mov(A0, S0);
    a.li(A1, 1);
    a.call("the sector is over");
    a.leave(&frame);

    // The card of the slot at `A1` answered `A0`: sends what comes next. No
    // interrupt follows the last byte (PSF-3010), so its answer is waited for.
    let frame = a.enter("go on with the card", &[S0], 0);
    a.mov(S0, A1);
    a.label("the card answered");
    a.mov(A1, S0);
    a.seam(parts::CARD_BYTE);
    a.andi(T0, V0, NO_BYTE as u16);
    a.unless_zero(T0, "nothing more to send");
    a.andi(A0, V0, 0xFF);
    a.andi(T0, V0, LAST_BYTE as u16);
    a.unless_zero(T0, "send the last byte");
    a.lui(T8, DEVICES_AT);
    a.sb(A0, DATA, T8);
    a.leave(&frame);
    a.label("send the last byte");
    a.li(A1, 0);
    a.call("exchange a byte");
    a.j("the card answered");
    a.mov(A0, V0);
    a.label("nothing more to send");
    a.mov(A0, S0);
    a.li(A1, 0);
    a.call("the sector is over");
    a.leave(&frame);

    // The sector of the slot at `A0` is over, because nobody answered if `A1` is not
    // 0. All is settled before the first event, whose routine may ask for more.
    let frame = a.enter("the sector is over", &[S0], 0);
    a.call("release the port");
    store(a, ZERO, ON_THE_LINE);
    a.seam(parts::CARD_OVER);
    a.li(S0, NEWS);
    a.label("next news");
    a.lw(A0, 0, S0);
    a.lw(A1, 4, S0);
    a.if_zero(A0, "no more news");
    a.call("DeliverEvent");
    a.j("next news");
    a.addiu(S0, S0, 8);
    a.label("no more news");
    a.leave(&frame);

    // The handler of interrupt 7 in chain 1 (PSF-2102). Without a card at work the
    // interrupt is somebody else's.
    let frame = a.enter("handle the card", &[], 0);
    a.lui(T8, DEVICES_AT);
    a.lw(T0, REQUESTS, T8);
    a.lw(T1, MASK, T8);
    a.nop();
    a.and(T0, T0, T1);
    a.andi(T0, T0, PORT_BIT);
    a.if_zero(T0, "not the card");
    load(a, T0, ON_THE_LINE);
    a.if_zero(T0, "not the card");
    a.call("take the interrupt");
    a.lui(T8, DEVICES_AT);
    a.lbu(A0, DATA, T8);
    load(a, A1, ON_THE_LINE);
    a.call("go on with the card");
    a.go("ReturnFromException");
    a.label("not the card");
    a.mov(V0, ZERO);
    a.leave(&frame);
}

/// Has Rust do the action in `T0` with the arguments in `A0` to `A2`, and waits
/// between its stages (PSF-4206).
fn service(a: &mut Assembler) {
    let frame = a.enter("ask the card", &[S0, S1, S2, S3, S4], 0);
    a.mov(S0, A0);
    a.mov(S1, A1);
    a.mov(S2, A2);
    a.mov(S3, T0);
    a.mov(S4, ZERO);
    a.label("next stage");
    a.mov(A0, S0);
    a.mov(A1, S1);
    a.mov(A2, S2);
    a.mov(T0, S3);
    a.mov(T1, S4);
    a.seam(parts::CARD_SERVICE);
    a.blez(V0, "the card has done it");
    a.nop();
    a.mov(S4, V0);
    a.label("the slot is busy");
    a.lw(T0, slot::JOB as i16, V1);
    a.lw(T1, slot::PHASE as i16, V1);
    a.nop();
    a.or(T0, T0, T1);
    a.unless_zero(T0, "the slot is busy");
    a.go("next stage");
    a.label("the card has done it");
    a.bltz(V0, "the card has not done it");
    a.nop();
    a.mov(V0, V1);
    a.leave(&frame);
    a.label("the card has not done it");
    a.mov(A0, V1);
    a.call("file error");
    a.leave(&frame);
}

/// The services for a card without files.
fn sectors(a: &mut Assembler) {
    // Each has the command in `A3` and the classes to tell in `T0`.
    for (name, command, tells) in [
        // B 4Fh and 4Eh (PSF-4210).
        ("_card_read", command::READ, tells::LOWER),
        ("_card_write", command::WRITE, tells::LOWER),
        // B 4Dh and A ABh (PSF-4213). Own choice: the result is unknown; 1 if it
        // was started, as with _card_read.
        ("_card_info_subfunc", command::ASK, tells::LOWER),
        ("_card_info", command::ASK, tells::LOWER | tells::HIGHER),
        // A AFh (PSF-4214). Own choice: PSF-4222 leaves the result unknown; as above.
        ("card_write_test", command::TEST, tells::LOWER),
    ] {
        a.label(name);
        if matches!(command, command::ASK | command::TEST) {
            a.li(A1, 0);
        }
        a.li(A3, command);
        a.j("start a sector");
        a.li(T0, tells);
    }

    // Events of an earlier operation are taken back first (PSF-4208), but not if
    // the new one cannot start: they may be those of the one under way.
    let frame = a.enter("start a sector", &[S0, S1, S2, S3, S4, S5], 0);
    for (kept, given) in [(S0, A0), (S1, A1), (S2, A2), (S3, A3), (S4, T0)] {
        a.mov(kept, given);
    }
    a.srl(T0, A0, 4);
    a.sltiu(T1, T0, 2);
    a.if_zero(T1, "ask for the sector");
    a.li(T2, SLOTS);
    a.if_zero(T0, "slot to look at");
    a.li(T2, SLOTS + slot::SIZE);
    a.label("slot to look at");
    a.lw(T0, slot::JOB as i16, T2);
    a.lw(T1, slot::PHASE as i16, T2);
    a.nop();
    a.or(T0, T0, T1);
    a.unless_zero(T0, "ask for the sector");
    a.la(S5, "specs taken back");
    a.label("take back the next");
    a.get(A1, 0, S5);
    a.if_zero(A1, "ask for the sector");
    a.li(A0, LOWER_CLASS);
    a.call("UnDeliverEvent");
    a.j("take back the next");
    a.addiu(S5, S5, 4);
    a.label("ask for the sector");
    for (kept, given) in [(S0, A0), (S1, A1), (S2, A2), (S3, A3), (S4, T0)] {
        a.mov(given, kept);
    }
    a.seam(parts::CARD_START);
    a.leave(&frame);
    a.label("specs taken back");
    TAKEN_BACK.iter().chain(&[0]).for_each(|&spec| a.word(spec));

    // A ACh (PSF-4215), without waiting.
    a.label("_card_load");
    a.li(T0, action::LOAD);
    a.mov(T1, ZERO);
    a.seam(parts::CARD_SERVICE);
    a.bltz(V0, "nothing");
    a.nop();
    a.jr(RA);
    a.mov(V0, V1);
}

fn status_and_modes(a: &mut Assembler) {
    // B 4Ah (PSF-4202). Own choice, as for the next two: the result is unknown; 0.
    a.label("InitCARD2");
    store(a, A0, CARDS_WITH_PADS);
    a.ret_with(0);

    // B 4Bh. Own choice: PSF-4202 leaves unknown what it does beyond its name.
    // Controllers are read too if InitCARD2 was told so, and go on being read if
    // StartPAD2 was called (PSF-3203).
    a.label("StartCARD2");
    a.li(T0, 1);
    store(a, T0, CARDS_ON);
    load(a, T1, CARDS_WITH_PADS);
    a.if_zero(T1, "no controllers with them");
    store(a, T0, PADS_ON);
    a.label("no controllers with them");
    a.j("let interrupts through");
    a.li(T1, u32::from(BLANK_BIT | PORT_BIT));

    // B 4Ch (PSF-4228). Own choice: controllers go on.
    let frame = a.enter("StopCARD2", &[], 0);
    load(a, T0, ON_THE_LINE);
    a.if_zero(T0, "the line was free");
    // First, so that no interrupt is left over for nobody.
    a.call("release the port");
    a.label("the line was free");
    a.seam(parts::CARD_STOP);
    a.mov(V0, ZERO);
    a.leave(&frame);

    // Before anything was asked for.
    a.label("cards are ready");
    a.li(T0, READY);
    store(a, T0, SLOTS + slot::STATUS);
    store(a, T0, SLOTS + slot::SIZE + slot::STATUS);
    a.ret();

    // B 5Dh and 5Ch (PSF-4212). Slots are 0 and 1.
    for (name, waits) in [("_card_wait", true), ("_card_status", false)] {
        let known = format!("{name}, slot known");
        a.label(name);
        a.andi(T0, A0, 1);
        a.li(T1, SLOTS);
        a.if_zero(T0, &known);
        a.li(T1, SLOTS + slot::SIZE);
        a.label(&known);
        if waits {
            a.get(T0, slot::PHASE as i16, T1);
            a.unless_zero(T0, &known);
        }
        a.lw(V0, slot::STATUS as i16, T1);
        a.ret();
    }

    // B 50h (PSF-4214), A ADh (PSF-4216) and C 1Ah (PSF-4217). Own choice: PSF-4222
    // leaves the results unknown; 0.
    a.label("_new_card");
    a.li(T0, 1);
    store(a, T0, NEW_CARD);
    a.ret_with(0);
    a.label("_card_auto");
    store(a, A0, AUTO_FORMAT);
    a.ret_with(0);
    a.label("set_card_find_mode");
    store(a, A0, FIND_MODE);
    a.ret_with(0);

    // C 1Dh (PSF-4217).
    a.label("get_card_find_mode");
    load(a, V0, FIND_MODE);
    a.ret();
    // B 58h (PSF-4218). Own choice: PSF-4223 leaves unknown whether it is the slot's
    // number or its port; the number.
    a.label("_card_chan");
    load(a, V0, LAST_SLOT);
    a.ret();
}

/// The device of the files on cards (PSF-1712, PSF-4201).
fn device(a: &mut Assembler) {
    // A 55h and 70h (PSF-4201, PSF-4216). Own choice: PSF-4202 leaves the result
    // unknown; 0.
    a.label("_bu_init");
    store(a, ZERO, AUTO_FORMAT);
    // A 97h (PSF-1963). Own choice: what adding a device twice does is unknown, as
    // is the result; it is there once, and 0.
    let frame = a.enter("add the memory card", &[], 0);
    a.la(A0, "memory card's name");
    a.call("DelDrv");
    a.la(A0, "memory card");
    a.call("add device");
    a.leave(&frame);

    // In the order of `files::device`.
    a.label("memory card");
    for field in [
        "memory card's name",
        "memory card's long name",
        "card, open",
        "card, read",
        "card, write",
        "no such command",
        "card, close",
        "card, format",
        "card, erase",
        "card, undelete",
        "card, rename",
        "card, first",
        "card, next",
    ] {
        a.address_of(field);
    }
    a.label("memory card's name");
    a.bytes(b"bu\0");
    a.label("memory card's long name");
    a.bytes(b"memory card\0");
    for (name, action) in [
        ("card, open", action::OPEN),
        ("card, read", action::READ),
        ("card, write", action::WRITE),
        ("card, close", action::CLOSE),
        ("card, format", action::FORMAT),
        ("card, erase", action::ERASE),
        ("card, undelete", action::UNDELETE),
        ("card, rename", action::RENAME),
        ("card, first", action::FIRST),
        ("card, next", action::NEXT),
    ] {
        a.label(name);
        a.j("ask the card");
        a.li(T0, action);
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::{Card, Ps1, Stop};

    const NONE: u32 = u32::MAX;
    /// Memory of the program's.
    const BUFFER: u32 = KEPT + 0x1000;
    const CREATE: u32 = 1 << 9;
    const AT_ONCE: u32 = 1 << 15;

    /// What a program calls first (PSF-4201).
    fn begin() -> Vec<Ask> {
        vec![ask(0xB0, 0x4A, &[0]), ask(0xB0, 0x4B, &[]), ask(0xA0, 0x70, &[])]
    }

    /// The results behind those of [`begin`].
    fn on_card(prepare: impl FnOnce(&mut Ps1), asks: &[Ask]) -> (Vec<u32>, Ps1) {
        let all: Vec<_> = begin().into_iter().chain(asks.iter().cloned()).collect();
        let (results, console) = results_on(prepare, &all);
        assert_eq!(results[..3], [0; 3], "choices, not facts");
        (results[3..].to_vec(), console)
    }

    fn open(name: &str, mode: u32) -> Ask {
        ask(0xB0, 0x32, &[text(name), mode])
    }

    fn text(text: &str) -> u32 {
        put(format!("{text}\0").as_bytes())
    }

    fn create(name: &str, blocks: u32) -> Ask {
        open(name, CREATE | blocks << 16 | 2)
    }

    fn close() -> Ask {
        ask(0xB0, 0x36, &[2])
    }

    fn error() -> Ask {
        ask(0xB0, 0x54, &[])
    }

    fn wait(slot: u32) -> Ask {
        ask(0xB0, 0x5D, &[slot])
    }

    fn sector(console: &Ps1, sector: usize) -> &[u8] {
        &console.save_data().unwrap()[128 * sector..][..128]
    }

    /// A formatted card that was already written to, so that its flag is clear, with
    /// this in one sector.
    fn used(sector: usize, content: &[u8]) -> Card {
        let mut data = Card::formatted().bytes().to_vec();
        data[128 * sector..][..content.len()].copy_from_slice(content);
        let mut card = Card::from_bytes(&data).unwrap();
        card.flag = 0;
        card
    }

    fn pattern(count: u32) -> Vec<u8> {
        (0..count).map(|i| (i * 7 + i / 128) as u8).collect()
    }

    /// The text a program finds at `at`.
    fn found(console: &Ps1, at: u32) -> String {
        let name = bytes(console, at, 20).into_iter().take_while(|&byte| byte != 0);
        name.map(char::from).collect()
    }

    /// PSF-4210, PSF-4211, PSF-4212: a sector written and read back.
    #[test]
    fn a_sector_goes_there_and_back() {
        let data = put(&pattern(128));
        let prepare = |console: &mut Ps1| console.insert_card(0, Some(used(100, &[])));
        let (results, console) = on_card(
            prepare,
            &[
                ask(0xB0, 0x5C, &[0]),
                ask(0xB0, 0x4E, &[0, 100, data]),
                ask(0xB0, 0x5C, &[0]),
                wait(0),
                ask(0xB0, 0x4F, &[0, 100, BUFFER]),
                ask(0xB0, 0x5C, &[0]),
                wait(0),
                ask(0xB0, 0x5C, &[0]),
            ],
        );
        assert_eq!(results, [1, 1, 4, 1, 1, 2, 1, 1]);
        assert_eq!(sector(&console, 100), pattern(128));
        assert_eq!(bytes(&console, BUFFER, 128), pattern(128));
    }

    /// PSF-4210, PSF-4002, PSF-4003: 400h is accepted, but no card has it. A bad
    /// port gives 0 as a bad sector does.
    #[test]
    fn sectors_that_are_none() {
        let prepare = |console: &mut Ps1| console.insert_card(0, Some(used(100, &[])));
        let (results, _) = on_card(
            prepare,
            &[
                ask(0xB0, 0x4F, &[0, 0x401, BUFFER]),
                ask(0xB0, 0x4E, &[0, NONE, BUFFER]),
                ask(0xB0, 0x4F, &[0x20, 1, BUFFER]),
                ask(0xB0, 0x4F, &[0, 0x400, BUFFER]),
                wait(0),
                ask(0xB0, 0x4E, &[0, 0x400, BUFFER]),
                wait(0),
            ],
        );
        assert_eq!(results, [0, 0, 0, 1, 0x21, 1, 0x21]);
    }

    /// Opens an event for each spec of a class and gives the handles. The disc has
    /// the first five.
    fn events(class: u32, specs: &[u32]) -> Vec<Ask> {
        let open = specs.iter().map(|&spec| ask(0xB0, 0x08, &[class, spec, 0x2000, 0]));
        let on = (0..specs.len() as u32).map(|i| ask(0xB0, 0x0C, &[0xF100_0005 + i]));
        open.chain(on).collect()
    }

    fn tests(count: u32) -> impl Iterator<Item = Ask> {
        (0..count).map(|i| ask(0xB0, 0x0B, &[0xF100_0005 + i]))
    }

    const SPECS: [u32; 5] = [4, 0x100, 0x2000, 0x8000, 0x8001];

    /// PSF-4208, PSF-4209, PSF-4212, PSF-4214, PSF-4220: how a read ends, with its
    /// status. Which event comes for which end is a choice.
    #[test]
    fn a_read_and_its_events() {
        let new = || Some(Card::formatted());
        let failed_before = || {
            let mut card = used(1, &[]);
            card.flag = 1 << 2;
            Some(card)
        };
        for (card, before, status, came) in [
            (Some(used(1, &[])), None, 1, [1, 0, 0, 0, 0]),
            (None, None, 0x11, [0, 1, 0, 0, 0]),
            (new(), None, 0x21, [0, 0, 1, 0, 0]),
            (new(), Some(ask(0xB0, 0x50, &[])), 1, [1, 0, 0, 0, 0]),
            (failed_before(), None, 1, [1, 0, 0, 0, 1]),
        ] {
            let mut asks = events(LOWER_CLASS, &SPECS);
            asks.extend(before);
            asks.extend([ask(0xB0, 0x4F, &[0, 1, BUFFER]), wait(0)]);
            asks.extend(tests(5));
            let (results, _) = on_card(|console| console.insert_card(0, card), &asks);
            let [.., a, b, c, d, e] = results[..] else { panic!() };
            assert_eq!([a, b, c, d, e], came);
            assert_eq!(results[results.len() - 6], status);
        }
    }

    /// PSF-4208: an event nobody asked about is taken back before the next operation,
    /// but `8001h` stays.
    #[test]
    fn events_are_taken_back() {
        let mut asks = events(LOWER_CLASS, &SPECS);
        asks.extend(SPECS.map(|spec| ask(0xB0, 0x07, &[LOWER_CLASS, spec])));
        asks.push(ask(0xB0, 0x4F, &[0, 1, BUFFER]));
        asks.extend(tests(5));
        let (results, _) = on_card(|_| {}, &asks);
        assert_eq!(results[results.len() - 5..], [0, 0, 0, 0, 1]);
    }

    /// PSF-4207, PSF-4208, PSF-4213, PSF-4214, PSF-4006: asking about a changed card,
    /// the test write that takes the flag back, and asking again. Results and events
    /// are choices.
    #[test]
    fn asking_about_a_card() {
        let info = || ask(0xA0, 0xAB, &[0]);
        let mut asks = events(HIGHER, &[4, 0x2000]);
        asks.extend([info(), wait(0)]);
        asks.extend(tests(2));
        asks.extend([ask(0xA0, 0xAF, &[0]), wait(0), info(), wait(0)]);
        asks.extend(tests(2));
        asks.extend([ask(0xB0, 0x4D, &[0x10]), ask(0xB0, 0x5C, &[1]), wait(1)]);
        let (results, console) = on_card(|_| {}, &asks);
        assert_eq!(results[4..], [1, 0x21, 0, 1, 1, 1, 1, 1, 1, 0, 1, 8, 0x11]);
        assert_eq!(sector(&console, 63), sector(&console, 0));
    }
    const HIGHER: u32 = 0xF400_0001;

    /// PSF-4210, PSF-4213: the card says with the next exchange that a write failed.
    #[test]
    fn asking_after_a_failed_write() {
        let mut card = used(1, &[]);
        card.flag = 1 << 2;
        let mut asks = events(LOWER_CLASS, &SPECS);
        asks.extend([ask(0xB0, 0x4D, &[0]), wait(0)]);
        asks.extend(tests(5));
        let (results, _) = on_card(|console| console.insert_card(0, Some(card)), &asks);
        assert_eq!(results[10..], [1, 0x21, 0, 0, 0, 0, 1]);
    }

    /// PSF-4221, PSF-4223, PSF-4205: choices, but that the slots take turns.
    #[test]
    fn two_operations_at_once() {
        let data = put(&pattern(128));
        let prepare = |console: &mut Ps1| {
            console.insert_card(0, Some(used(100, &[1; 128])));
            console.insert_card(1, Some(used(100, &[2; 128])));
        };
        let (results, console) = on_card(
            prepare,
            &[
                ask(0xB0, 0x4F, &[0x10, 100, BUFFER + 0x80]),
                ask(0xB0, 0x4F, &[0, 100, BUFFER]),
                ask(0xB0, 0x4E, &[0, 100, data]),
                ask(0xA0, 0xAB, &[0]),
                ask(0xA0, 0xAC, &[0]),
                wait(0),
                ask(0xB0, 0x58, &[]),
                wait(1),
                ask(0xB0, 0x58, &[]),
            ],
        );
        assert_eq!(results, [1, 1, 0, 0, 0, 1, 0, 1, 1]);
        assert_eq!(bytes(&console, BUFFER, 128), [1; 128]);
        assert_eq!(bytes(&console, BUFFER + 0x80, 128), [2; 128]);
    }

    /// PSF-4201, PSF-4203 to PSF-4206, PSF-1804, PSF-1805, PSF-1810, PSF-1813,
    /// PSF-4104, PSF-4105: a file saved to a card, then found and read back on
    /// another console, which has nothing of the first but the card's content.
    #[test]
    fn a_saved_file_after_a_restart() {
        const NAME: &str = "BESLES-12345SAVE";
        const SIZE: u32 = 2 * 0x2000;
        let content = pattern(SIZE);
        let from = put(&content);
        let name = format!("bu00:{NAME}");
        let asks = [create(&name, 2), ask(0xB0, 0x35, &[2, from, SIZE]), close()];
        let (results, mut console) = on_card(|_| {}, &asks);
        assert_eq!(results, [2, SIZE, 2]);
        assert!(console.take_save_dirty());
        let saved = console.save_data().unwrap().to_vec();
        drop(console);

        let entry = BUFFER;
        let to = BUFFER + 0x100;
        let (results, console) = on_card(
            |console| assert!(console.load_save_data(&saved)),
            &[
                ask(0xB0, 0x42, &[text("bu00:BESLES*"), entry]),
                ask(0xB0, 0x43, &[entry + 0x40]),
                open(&name, 1),
                ask(0xB0, 0x34, &[2, to, SIZE]),
                error(),
            ],
        );
        assert_eq!(results, [entry, 0, 2, SIZE, 0]);
        assert_eq!(found(&console, entry), NAME);
        assert_eq!([0x14, 0x18, 0x20].map(|at| word(&console, entry + at)), [0x50, SIZE, 64]);
        assert_eq!(bytes(&console, to, SIZE), content);
    }

    /// PSF-4103 to PSF-4105, PSF-4203: the entries of a file with three blocks that
    /// are not next to each other.
    #[test]
    fn what_a_new_file_writes_into_the_directory() {
        let name = text("bu00:B");
        let (results, console) = on_card(
            |_| {},
            &[
                create("bu00:A", 1),
                create("bu00:B", 1),
                create("bu00:C", 1),
                ask(0xB0, 0x45, &[name]),
                create("bu00:DATA", 3),
            ],
        );
        assert_eq!(results, [2, 3, 4, 1, 5]);
        for (frame, state, size, next, name) in [
            (1, 0x51, 0x2000, 0xFFFF, "A"),
            (2, 0x51, 0x6000, 3, "DATA"),
            (3, 0x51, 0x2000, 0xFFFF, "C"),
            (4, 0x52, 0, 4, ""),
            (5, 0x53, 0, 0xFFFF, ""),
        ] {
            let mut wanted = vec![0; 128];
            wanted[..4].copy_from_slice(&u32::to_le_bytes(state));
            wanted[4..8].copy_from_slice(&u32::to_le_bytes(size));
            wanted[8..10].copy_from_slice(&u16::to_le_bytes(next));
            wanted[10..10 + name.len()].copy_from_slice(name.as_bytes());
            wanted[127] = wanted.iter().fold(0, |sum, byte| sum ^ byte);
            assert_eq!(sector(&console, frame), wanted, "frame {frame}");
        }
    }

    /// PSF-1802, PSF-1817, PSF-4203, PSF-4219, PSF-4226, PSF-4227, PSF-4231,
    /// PSF-4232. Checks choices as well as facts: the error without a card
    /// (PSF-4226) and the `10h` for a file of no blocks (PSF-4232) or a name over 20
    /// characters (PSF-4231).
    #[test]
    fn files_that_cannot_be_opened() {
        let (results, _) = on_card(
            |_| {},
            &[
                open("bu00:NONE", 1),
                error(),
                create("bu00:A", 15),
                create("bu00:A", 1),
                error(),
                create("bu00:B", 1),
                error(),
                create("bu00:B", 0),
                error(),
                create("bu10:A", 1),
                error(),
                open("bu20:A", 1),
                error(),
                open("bu04:A", 1),
                error(),
                open("bu01:A", 1),
                error(),
            ],
        );
        let wanted = [
            [NONE, 2, 2, NONE, 0x11, NONE, 0x1C, NONE],
            [0x10, NONE, 0x10, NONE, 6, NONE, 6, NONE],
        ];
        assert_eq!(results[..16], wanted.concat());
        assert_eq!(results[16], 0x10);
        // Over 20 characters, by one and by more than the BIOS keeps of a name.
        for name in ["bu00:123456789012345678901", "bu00:123456789012345678901234567890"] {
            let (results, console) = on_card(|_| {}, &[create(name, 1), error()]);
            assert_eq!(results, [NONE, 0x10], "{name}");
            assert_eq!(sector(&console, 1)[0], 0xA0, "the card is not touched");
        }
    }

    /// PSF-1810, PSF-1813, PSF-4104, PSF-4233. A name of 20 characters fits on the
    /// card; that the entry buffer gets 19 of them and the zero is a choice (PSF-4233).
    #[test]
    fn a_found_name_of_20_characters() {
        let (results, console) = on_card(
            |_| {},
            &[create("bu00:ABCDEFGHIJKLMNOPQRST", 1), ask(0xB0, 0x42, &[text("bu00:*"), BUFFER])],
        );
        assert_eq!(results, [2, BUFFER]);
        assert_eq!(sector(&console, 1)[10..30], *b"ABCDEFGHIJKLMNOPQRST");
        assert_eq!(found(&console, BUFFER), "ABCDEFGHIJKLMNOPQRS");
        assert_eq!(word(&console, BUFFER + 0x14), 0x50, "the attribute stays whole");
    }

    /// PSF-1814, PSF-1817, PSF-4104, PSF-4231. A new name over 20 characters, by one
    /// and by more than the BIOS keeps of a name: that rename then gives 0 and `10h`
    /// and leaves the old name is a choice (PSF-4231).
    #[test]
    fn renaming_to_a_name_too_long() {
        for new in ["bu00:123456789012345678901", "bu00:123456789012345678901234567890"] {
            let (results, console) = on_card(
                |_| {},
                &[create("bu00:OLD", 1), ask(0xB0, 0x44, &[text("bu00:OLD"), text(new)]), error()],
            );
            assert_eq!(results, [2, 0, 0x10], "{new}");
            assert_eq!(sector(&console, 1)[10..14], *b"OLD\0", "{new}");
        }
    }

    /// PSF-4206, PSF-4224, PSF-1817: a read that does not wait, while the directory
    /// is not known (a program wrote to block 0 itself), fails. Its error, `10h`, is
    /// a choice.
    #[test]
    fn a_read_that_does_not_wait_for_the_directory() {
        let header = put(&Card::formatted().bytes()[..128]);
        let (results, _) = on_card(
            |_| {},
            &[
                create("bu00:A", 1),
                close(),
                open("bu00:A", AT_ONCE | 1),
                ask(0xB0, 0x4E, &[0, 0, header]),
                wait(0),
                ask(0xB0, 0x34, &[2, BUFFER, 128]),
                error(),
            ],
        );
        assert_eq!(results[2], 2, "opened");
        assert_eq!(results[5..], [NONE, 0x10]);
    }

    /// PSF-1803, PSF-1817, PSF-4204, PSF-4225. For an odd length, and one past the
    /// end, the error is a choice.
    #[test]
    fn places_and_lengths_in_a_file() {
        let data = put(&pattern(256));
        let seek = |at| ask(0xB0, 0x33, &[2, at, 0]);
        let write = |count| ask(0xB0, 0x35, &[2, data, count]);
        let (results, console) = on_card(
            |_| {},
            &[
                create("bu00:A", 1),
                seek(0x1F00),
                write(256),
                // The position is the end now.
                write(128),
                error(),
                seek(0x1F80),
                write(256),
                seek(64),
                write(128),
                seek(0),
                write(100),
                ask(0xB0, 0x55, &[2]),
                ask(0xB0, 0x3A, &[2]),
            ],
        );
        assert_eq!(results, [2, 0, 256, NONE, 0x16, 0, NONE, 0, NONE, 0, NONE, 0x16, NONE]);
        assert_eq!([126, 127].map(|i| sector(&console, i).to_vec()).concat(), pattern(256));
    }

    /// PSF-1814, PSF-1816, PSF-4216, PSF-4108: a card without content. The error of
    /// open is that of an unformatted card (PSF-1817).
    #[test]
    fn formatting() {
        let blank = || Card::from_bytes(&[0; crate::card::CARD_SIZE]);
        let (results, console) = on_card(
            |console| console.insert_card(0, blank()),
            &[
                create("bu00:A", 1),
                error(),
                ask(0xB0, 0x41, &[text("bu00:")]),
                create("bu00:A", 1),
                ask(0xB0, 0x41, &[text("bu00:")]),
                ask(0xB0, 0x41, &[text("bu10:")]),
            ],
        );
        assert_eq!(results, [NONE, 0x10, 1, 2, 1, 0]);
        // The frames that stand in for broken sectors are left as they were.
        let same =
            |frame| sector(&console, frame) == &Card::formatted().bytes()[128 * frame..][..128];
        assert!((0..64).filter(|frame| !(36..56).contains(frame)).all(same));

        // PSF-4216: by itself, once it was told to.
        let (results, _) = on_card(
            |console| console.insert_card(0, blank()),
            &[ask(0xA0, 0xAD, &[1]), create("bu00:A", 1)],
        );
        assert_eq!(results, [0, 2]);
    }

    /// PSF-1810, PSF-1813, PSF-1814, PSF-1817, PSF-4105, PSF-4217, PSF-4234. The
    /// `02h` from undelete once another file has taken a block, the first or a later
    /// one, is a choice (PSF-4234).
    #[test]
    fn erased_renamed_and_brought_back() {
        let name = text;
        let entry = BUFFER;
        let find = |pattern| ask(0xB0, 0x42, &[text(pattern), entry]);
        let next = || ask(0xB0, 0x43, &[entry + 0x40]);
        let (results, console) = on_card(
            |_| {},
            &[
                create("bu00:ONE", 2),
                create("bu00:TWO", 1),
                ask(0xB0, 0x44, &[name("bu00:ONE"), name("bu00:TWO")]),
                error(),
                ask(0xB0, 0x44, &[name("bu00:ONE"), name("bu00:THREE")]),
                ask(0xB0, 0x44, &[name("bu00:ONE"), name("bu10:ONE")]),
                error(),
                ask(0xB0, 0x45, &[name("bu00:ONE")]),
                error(),
                ask(0xB0, 0x45, &[name("bu00:TH*")]),
                find("bu00:*"),
                next(),
                ask(0xC0, 0x1A, &[1]),
                ask(0xC0, 0x1D, &[]),
                find("bu00:*"),
                next(),
            ],
        );
        let wanted = [2, 3, 0, 0x11, 1, 0, 0x12, 0, 2, 1, entry, 0, 0, 1, entry, 0];
        assert_eq!(results, wanted);
        assert_eq!(found(&console, entry), "THREE");
        assert_eq!([0x14, 0x18].map(|at| word(&console, entry + at)), [0xA0, 0x4000]);
        let states = [1, 2, 3].map(|frame| sector(&console, frame)[0]);
        assert_eq!(states, [0xA1, 0xA3, 0x51]);

        // On the next console the file can still be brought back (below), but not
        // once a new file has taken its first block, whether the new file has one
        // block or two.
        let saved = console.save_data().unwrap().to_vec();
        for (blocks, back) in [(12, 1), (13, 0)] {
            let (results, console) = on_card(
                |console| assert!(console.load_save_data(&saved)),
                &[
                    ask(0xB0, 0x46, &[name("bu00:TWO")]),
                    create("bu00:NEW", blocks - 11),
                    ask(0xB0, 0x46, &[name("bu00:THREE")]),
                ],
            );
            // The new file takes block 1, and with two also block 2.
            assert_eq!(results, [0, 2, 0], "{back}");
            assert_eq!(sector(&console, 1)[10..13], *b"NEW");
        }
        let (results, console) = on_card(
            |console| assert!(console.load_save_data(&saved)),
            &[ask(0xB0, 0x46, &[name("bu00:THREE")]), open("bu00:THREE", 1)],
        );
        assert_eq!(results, [1, 2]);
        assert_eq!([1, 2].map(|frame| sector(&console, frame)[0]), [0x51, 0x53]);

        // Its first block still marked deleted, its second taken by another file.
        // A new file takes the lowest free block, so the BIOS's own calls cannot
        // leave the card so; the entry of block 2 is written here, with its sum.
        let mut taken = saved.clone();
        let frame = &mut taken[128 * 2..][..128];
        frame.fill(0);
        frame[..4].copy_from_slice(&u32::to_le_bytes(0x51));
        frame[4..8].copy_from_slice(&u32::to_le_bytes(0x2000));
        frame[8..10].copy_from_slice(&u16::to_le_bytes(0xFFFF));
        frame[10..15].copy_from_slice(b"OTHER");
        frame[127] = frame[..127].iter().fold(0, |sum, byte| sum ^ byte);
        assert_eq!([taken[128], taken[128 + 8]], [0xA1, 1], "block 1 leads to block 2");
        let (results, console) = on_card(
            |console| assert!(console.load_save_data(&taken)),
            &[ask(0xB0, 0x46, &[name("bu00:THREE")]), error()],
        );
        assert_eq!(results, [0, 2]);
        assert!(console.save_data() == Some(&taken[..]), "the card is unchanged");
    }

    /// PSF-1816, PSF-4227, PSF-1811: `?`, and that a search notes no error.
    #[test]
    fn searching_without_a_match() {
        let (results, _) = on_card(
            |_| {},
            &[
                create("bu00:FILE", 1),
                open("bu00:FILE?.DAT", 1),
                ask(0xB0, 0x42, &[text("bu00:X*"), BUFFER]),
                ask(0xB0, 0x42, &[text("bu10:*"), BUFFER]),
                error(),
            ],
        );
        assert_eq!(results, [2, 3, 0, 0, 0]);
    }

    /// PSF-4206, PSF-4207, PSF-4224: a write that goes on by itself, its two events,
    /// and closing, which waits. The results 0 and -1 are choices.
    #[test]
    fn a_transfer_that_is_not_waited_for() {
        let data = put(&pattern(256));
        let mut asks = vec![
            create("bu00:A", 1),
            close(),
            ask(0xB0, 0x08, &[2, 4, 0x2000, 0]),
            ask(0xB0, 0x08, &[HIGHER, 4, 0x2000, 0]),
            ask(0xB0, 0x0C, &[0xF100_0005]),
            ask(0xB0, 0x0C, &[0xF100_0006]),
            open("bu00:A", AT_ONCE | 2),
            ask(0xB0, 0x35, &[2, data, 256]),
            ask(0xB0, 0x35, &[2, data, 128]),
        ];
        asks.extend(tests(2));
        asks.push(ask(0xB0, 0x0A, &[0xF100_0005]));
        asks.extend([ask(0xB0, 0x0B, &[0xF100_0006]), ask(0xB0, 0x35, &[2, data, 128]), close()]);
        let (results, console) = on_card(|_| {}, &asks);
        assert_eq!(results[6..], [2, 0, NONE, 0, 0, 1, 1, 0, 2]);
        let written: Vec<u8> = (64..67).flat_map(|i| sector(&console, i).to_vec()).collect();
        assert_eq!(written, [pattern(256), pattern(128)].concat());
    }

    /// PSF-4215, PSF-4206, PSF-4207: afterwards the directory is known, so that a
    /// file is opened within the same picture frame.
    #[test]
    fn the_directory_is_read_ahead() {
        let mut asks = events(HIGHER, &[4]);
        asks.extend([ask(0xA0, 0xAC, &[0]), ask(0xB0, 0x0A, &[0xF100_0005])]);
        asks.push(open("bu00:NONE", 1));
        let frames = |asks: &[Ask]| {
            let (results, console) = on_card(|_| {}, asks);
            (results, console.machine.bus.video.frames)
        };
        let (read, before) = frames(&asks[..4]);
        assert_eq!(read[2..], [1, 1]);
        let (opened, after) = frames(&asks);
        assert_eq!(opened[4], NONE);
        assert!(after - before <= 1, "{before} and {after}");
    }

    /// PSF-4106: a sector on the list is read from, and written to, its stand-in.
    #[test]
    fn a_broken_sector() {
        let mut data = Card::formatted().bytes().to_vec();
        let list = &mut data[128 * 17..][..128];
        list.fill(0);
        list[0] = 65;
        list[127] = 65;
        let to = put(&pattern(256));
        let (results, console) = on_card(
            |console| assert!(console.load_save_data(&data)),
            &[create("bu00:A", 1), ask(0xB0, 0x35, &[2, to, 256])],
        );
        assert_eq!(results, [2, 256]);
        let parts = [64, 37].map(|i| sector(&console, i).to_vec());
        assert_eq!(parts.concat(), pattern(256));
        assert_eq!(sector(&console, 65), [0; 128]);
    }

    /// PSF-3204, PSF-4228: the service stops while a call waits. That the call then
    /// fails is a choice, and so is failing without the service.
    #[test]
    fn stopping_ends_a_wait() {
        for number in [0x14, 0x4C] {
            let console = run(|a| {
                begin().iter().for_each(|ask| call(a, ask));
                a.la(A3, "stop it");
                for (i, value) in [0xF200_0003, 2, 0x1000].into_iter().enumerate() {
                    a.li(A0 + i as u32, value);
                }
                ask_with_registers(a, 0xB0, 0x08);
                a.mov(A0, V0);
                ask_with_registers(a, 0xB0, 0x0C);
                for i in 0..2 {
                    call(a, &open("bu00:A", 1));
                    keep(a, V0, 2 * i);
                    call(a, &error());
                    keep(a, V0, 2 * i + 1);
                }
                a.beq(ZERO, ZERO, "over");
                a.nop();
                a.label("stop it");
                let frame = a.enter("routine", &[], 0);
                a.lui(T0, (KEPT >> 16) as u16);
                a.get(T1, 0x40, T0);
                a.addiu(T1, T1, 1);
                a.sw(T1, 0x40, T0);
                a.addiu(T1, T1, -5);
                a.unless_zero(T1, "not yet");
                call(a, &ask(0xB0, number, &[]));
                a.label("not yet");
                a.leave(&frame);
                a.label("over");
            });
            let kept = [0, 1, 2, 3].map(|i| word(&console, KEPT + 4 * i));
            assert_eq!(kept, [NONE, 0x10, NONE, 0x10], "B {number:X}h");
        }
    }

    /// PSF-4220: a file of a card that was taken out is not looked for on another.
    #[test]
    fn a_card_that_was_changed() {
        let file = program(|a| {
            let data = put(&pattern(128));
            begin().iter().for_each(|ask| call(a, ask));
            call(a, &create("bu00:A", 1));
            a.li(T0, 1);
            keep(a, T0, 0);
            a.lui(T0, (KEPT >> 16) as u16);
            a.label("wait");
            a.get(T1, 4, T0);
            a.if_zero(T1, "wait");
            for i in 2..4 {
                call(a, &ask(0xB0, 0x35, &[2, data, 128]));
                keep(a, V0, i);
            }
            call(a, &open("bu00:A", 1));
            keep(a, V0, 4);
        });
        let mut console = Ps1::with_bios(&file).unwrap();
        while word(&console, KEPT) == 0 {
            assert_eq!(console.step(), None);
        }
        console.insert_card(0, Some(Card::formatted()));
        let other = console.save_data().unwrap()[64 * 128..].to_vec();
        console.machine.bus.write_ram(KEPT as usize & 0x1F_FFFF, 4, 0);
        console.machine.bus.write_ram((KEPT as usize & 0x1F_FFFF) + 4, 4, 1);
        assert_eq!(console.run(300_000_000), Stop::Returned);
        assert_eq!([2, 3, 4].map(|i| word(&console, KEPT + 4 * i)), [NONE; 3]);
        assert_eq!(console.save_data().unwrap()[64 * 128..], other);
    }

    /// PSF-4202, PSF-3203: whether controllers are read along with the cards.
    #[test]
    fn controllers_with_the_cards() {
        for flag in [0, 1] {
            let (_, console) = results(&[
                ask(0xB0, 0x12, &[BUFFER, 0x22, BUFFER + 0x40, 0x22]),
                ask(0xB0, 0x4A, &[flag]),
                ask(0xB0, 0x4B, &[]),
                ask(0xB0, 0x4F, &[0x10, 1, BUFFER + 0x80]),
                wait(1),
            ]);
            assert_eq!(bytes(&console, BUFFER, 2), [0, 0x41 * flag as u8]);
        }
    }

    /// PSF-1963, PSF-1966, PSF-1711: the card is listed once, however often it is
    /// added. That is a choice.
    #[test]
    fn devices_are_there_once() {
        let mut asks = begin();
        asks.extend([ask(0xA0, 0x55, &[]), ask(0xA0, 0x97, &[]), ask(0xA0, 0x99, &[])]);
        asks.extend([ask(0xC0, 0x12, &[0]), ask(0xB0, 0x49, &[])]);
        let (results, mut console) = results(&asks);
        assert_eq!(results[3..7], [0; 4]);
        let text = String::from_utf8(console.take_text()).unwrap();
        assert_eq!((text.matches("bu").count(), text.matches("tty").count()), (1, 1), "{text}");
        assert!(console.unknown_requests().list().is_empty());
    }

    /// A state holds all of it, also in the middle of a sector.
    #[test]
    fn a_restored_run_writes_the_same() {
        let file = program(|a| {
            let data = put(&pattern(128));
            begin().iter().for_each(|ask| call(a, ask));
            call(a, &ask(0xB0, 0x50, &[]));
            call(a, &ask(0xB0, 0x4E, &[0, 100, data]));
            call(a, &wait(0));
        });
        let mut whole = Ps1::with_bios(&file).unwrap();
        while whole.machine.bus.peek_word(SLOTS + slot::NUMBER).unwrap() < 60 {
            assert_eq!(whole.step(), None);
        }
        let mut restored = Ps1::with_bios(&file).unwrap();
        restored.load_state(&whole.save_state()).unwrap();
        assert_eq!(whole.run(10_000_000), Stop::Returned);
        assert_eq!(restored.run(10_000_000), Stop::Returned);
        assert_eq!(whole.state_hash(), restored.state_hash());
        assert_eq!(whole.save_data(), restored.save_data());
    }
}
