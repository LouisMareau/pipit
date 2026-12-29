//! The serial port of the controllers and memory cards, 1F801040h to 1F80104Fh,
//! and the digital pad. The numbers `PSF-…` are the facts in
//! `docs/ps1-bios/facts-pad-card.md`.
//!
//! A byte goes out and another comes in at the same time (PSF-3001). The first
//! after a slot is selected is an address, and only the device that has it goes
//! on answering (PSF-3007). A device that expects another byte pulls `/ACK` low
//! for a moment; that is what a program waits for.

use crate::card::{self, Card};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// The two slots' cards.
pub(crate) type Cards = [Option<Card>; 2];

/// The addresses of the devices (PSF-3008).
const PAD: u8 = 0x01;
const CARD: u8 = 0x81;

/// What is read where nothing answers (PSF-3103).
const NOTHING: u8 = 0xFF;

/// From the last bit of a byte to `/ACK`, so that the interrupt comes 1500 cycles
/// after the start at the usual speed (PSF-3006, PSF-3010).
const ACK_DELAY: u64 = 1500 - 8 * 0x88;
/// The same where a card has to look for its data (PSF-4007).
const SLOW_ACK_DELAY: u64 = 31_000;
/// How long `/ACK` stays low (PSF-3011).
const ACK_LENGTH: u64 = 100;

/// Received bytes that can wait (PSF-3002).
const QUEUE: usize = 8;

/// The status register (PSF-3003).
mod status {
    pub const ROOM: u32 = 1 << 0;
    pub const RECEIVED: u32 = 1 << 1;
    pub const SENT: u32 = 1 << 2;
    pub const ACK: u32 = 1 << 7;
    pub const INTERRUPT: u32 = 1 << 9;
    pub const TIMER_SHIFT: u32 = 11;
}

/// The control register (PSF-3005).
mod control {
    pub const SEND: u32 = 1 << 0;
    pub const SELECT: u32 = 1 << 1;
    pub const TAKE_ONE: u32 = 1 << 2;
    pub const CLEAR: u32 = 1 << 4;
    pub const RESET: u32 = 1 << 6;
    pub const COUNT_SHIFT: u32 = 8;
    pub const ON_SEND: u32 = 1 << 10;
    pub const ON_RECEIVE: u32 = 1 << 11;
    pub const ON_ACK: u32 = 1 << 12;
    pub const SECOND_SLOT: u32 = 1 << 13;
    /// The bits that can be read back. **A choice:** those no fact names read 0.
    pub const KEPT: u32 = 0x3F07;
}

/// The bits of the mode register that mean something (PSF-3004). Its character
/// length and parity have no effect: a byte always has 8 bits here.
const MODE: u32 = 0x13F;

/// What a device answers to one byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Answer {
    pub(crate) byte: u8,
    /// `/ACK` follows after this many cycles; `None` when the exchange is over.
    pub(crate) ack: Option<u64>,
}

impl Answer {
    /// The device expects another byte.
    pub(crate) fn more(byte: u8) -> Self {
        Self { byte, ack: Some(ACK_DELAY) }
    }

    pub(crate) fn slow(byte: u8) -> Self {
        Self { byte, ack: Some(SLOW_ACK_DELAY) }
    }

    /// No `/ACK` after the last byte (PSF-3009).
    pub(crate) fn last(byte: u8) -> Self {
        Self { byte, ack: None }
    }
}

/// A digital pad (PSF-3103).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Pad {
    /// The buttons in the order of PSF-3104, but 1 for pressed.
    pub(crate) pressed: u16,
}

impl Pad {
    /// L3 and R3, which this pad does not have (PSF-3104).
    const STICKS: u16 = 0b110;

    /// The answer to byte `number` of an exchange, counted from the address
    /// (PSF-3101).
    fn answer(self, number: u32, byte: u8) -> Answer {
        let [low, high] = (!self.pressed | Self::STICKS).to_le_bytes();
        match number {
            // It answers with its identity before it can know the command. **A
            // choice:** any command but "read" ends the exchange.
            1 if byte == 0x42 => Answer::more(0x41),
            1 => Answer::last(0x41),
            2 => Answer::more(0x5A),
            3 => Answer::more(low),
            _ => Answer::last(high),
        }
    }
}

/// Who the console is talking to.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Talk {
    /// Nobody yet: an address comes next.
    #[default]
    Address,
    /// The number of the next byte, and the pad as it was when it was addressed,
    /// so that both bytes of the buttons are from the same moment.
    Pad(u32, Pad),
    Card(card::Exchange),
    /// Nobody any more, until a slot is selected again.
    Over,
}

impl Talk {
    fn exchange(&mut self, byte: u8, pad: Option<Pad>, card: Option<&mut Card>) -> Answer {
        let answer = match (&mut *self, card) {
            (Self::Address, card) => {
                *self = match (byte, pad, card) {
                    (PAD, Some(pad), _) => Self::Pad(1, pad),
                    (CARD, _, Some(_)) => Self::Card(card::Exchange::default()),
                    _ => Self::Over,
                };
                match self {
                    Self::Over => Answer::last(NOTHING),
                    // This answer means nothing (PSF-3007).
                    _ => Answer::more(NOTHING),
                }
            }
            (Self::Pad(number, pad), _) => {
                let answer = pad.answer(*number, byte);
                *number += 1;
                answer
            }
            (Self::Card(exchange), Some(card)) => exchange.next(byte, card),
            _ => Answer::last(NOTHING),
        };
        if answer.ack.is_none() {
            *self = Self::Over;
        }
        answer
    }
}

/// A byte on its way.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Sending {
    byte: u8,
    done_at: u64,
    /// Whether the slot was selected all the time.
    heard: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Port {
    mode: u32,
    control: u32,
    /// The cycles of a bit, before the factor of the mode (PSF-3006).
    speed: u32,
    /// Written, and not on its way yet.
    waiting: Option<u8>,
    sending: Option<Sending>,
    received: VecDeque<u8>,
    /// When `/ACK` goes low, and while it is low, when it goes up again.
    ack_at: Option<u64>,
    ack_ends: Option<u64>,
    /// The port's own interrupt request, status bit 9.
    interrupt: bool,
    talk: Talk,
    pub(crate) pads: [Option<Pad>; 2],
}

impl Default for Port {
    /// With a pad in the first slot and none in the second.
    fn default() -> Self {
        Self {
            mode: 0,
            control: 0,
            speed: 0,
            waiting: None,
            sending: None,
            received: VecDeque::new(),
            ack_at: None,
            ack_ends: None,
            interrupt: false,
            talk: Talk::Address,
            pads: [Some(Pad::default()), None],
        }
    }
}

impl Port {
    /// When something next happens by itself, `u64::MAX` for never.
    pub(crate) fn next_event(&self) -> u64 {
        let sent = self.sending.as_ref().map(|sending| sending.done_at);
        [sent, self.ack_at, self.ack_ends].into_iter().flatten().min().unwrap_or(u64::MAX)
    }

    /// Does what is due at `at`. Returns whether it asks for the interrupt.
    pub(crate) fn step(&mut self, at: u64, cards: &mut Cards) -> bool {
        let due = |time: &mut u64| *time <= at;
        self.ack_ends.take_if(due);
        if self.ack_at.take_if(due).is_some() {
            self.ack_ends = Some(at + ACK_LENGTH);
        }
        if let Some(sending) = self.sending.take_if(|sending| sending.done_at <= at) {
            self.sent(at, &sending, cards);
        }
        self.send(at);
        self.ask()
    }

    fn sent(&mut self, at: u64, sending: &Sending, cards: &mut Cards) {
        let slot = usize::from(self.control & control::SECOND_SLOT != 0);
        let mut answer = Answer::last(NOTHING);
        if sending.heard {
            answer = self.talk.exchange(sending.byte, self.pads[slot], cards[slot].as_mut());
        }
        if let Some(delay) = answer.ack {
            self.ack_at = Some(at + delay);
        }
        if self.control & (control::SELECT | control::TAKE_ONE) != 0 {
            self.control &= !control::TAKE_ONE;
            // **A choice:** without room the newest byte is lost.
            self.received.truncate(QUEUE - 1);
            self.received.push_back(answer.byte);
        }
    }

    /// Starts with the byte that waits, if it can.
    fn send(&mut self, at: u64) {
        if self.sending.is_none() && self.control & control::SEND != 0 {
            let heard = self.control & control::SELECT != 0;
            let done_at = at + 8 * self.bit_time();
            self.sending = self.waiting.take().map(|byte| Sending { byte, done_at, heard });
        }
    }

    /// Cycles for one bit (PSF-3004, PSF-3006), at least 1.
    fn bit_time(&self) -> u64 {
        let factor = [1, 1, 16, 64][self.mode as usize & 3];
        (u64::from(self.speed) * factor).max(1)
    }

    /// Whether there is a reason for the interrupt now (PSF-3005).
    fn has_reason(&self) -> bool {
        let on = |bit| self.control & bit != 0;
        let count = 1 << (self.control >> control::COUNT_SHIFT & 3);
        on(control::ON_ACK) && self.ack_ends.is_some()
            || on(control::ON_RECEIVE) && self.received.len() >= count
            || on(control::ON_SEND) && self.waiting.is_none()
    }

    /// Sets the port's request if there is a reason. Returns whether it is new,
    /// which is when the interrupt controller hears of it.
    fn ask(&mut self) -> bool {
        let new = !self.interrupt && self.has_reason();
        self.interrupt |= new;
        new
    }

    /// Reads the word at `offset` from 1F801040h, a multiple of 4.
    pub(crate) fn read(&mut self, clock: u64, offset: u32) -> u32 {
        match offset {
            0x0 => {
                // The oldest byte, which is gone then, and the three behind it
                // (PSF-3002). **A choice:** what is not there reads 0.
                let shown = self.received.iter().take(4).rev();
                let word = shown.fold(0, |word, &byte| word << 8 | u32::from(byte));
                self.received.pop_front();
                word
            }
            0x4 => self.status(clock),
            0x8 => self.control << 16 | self.mode,
            0xC => self.speed << 16,
            _ => 0,
        }
    }

    fn status(&self, clock: u64) -> u32 {
        let bit = |is: bool, bit| if is { bit } else { 0 };
        // **A choice:** the timer counts down over each bit, all the time.
        let timer = self.bit_time() - 1 - clock % self.bit_time();
        bit(self.waiting.is_none(), status::ROOM)
            | bit(!self.received.is_empty(), status::RECEIVED)
            | bit(self.waiting.is_none() && self.sending.is_none(), status::SENT)
            | bit(self.ack_ends.is_some(), status::ACK)
            | bit(self.interrupt, status::INTERRUPT)
            | (timer as u32) << status::TIMER_SHIFT
    }

    /// Writes `bits` of a word at `offset`, a multiple of 4: the registers behind
    /// the data are 16 bits wide, so a store can mean one of two. Returns whether
    /// the port asks for the interrupt.
    pub(crate) fn write(&mut self, clock: u64, offset: u32, bits: u32, word: u32) -> bool {
        let (low, high) = (bits & 0xFFFF != 0, bits >> 16 != 0);
        match offset {
            // **A choice:** a second byte replaces one that still waits.
            0x0 if bits & 0xFF != 0 => self.waiting = Some(word as u8),
            0x8 => {
                if low {
                    self.mode = word & MODE;
                }
                if high {
                    self.set_control(word >> 16);
                }
            }
            0xC if high => self.speed = word >> 16,
            _ => {}
        }
        self.send(clock);
        self.ask()
    }

    fn set_control(&mut self, value: u32) {
        if value & control::RESET != 0 {
            // **A choice:** the speed and what is plugged in stay.
            *self = Self { speed: self.speed, pads: self.pads, ..Self::default() };
            return;
        }
        if (self.control ^ value) & (control::SELECT | control::SECOND_SLOT) != 0 {
            // Another slot, or none: the devices forget what was said, and a byte
            // on its way reaches nobody.
            self.talk = Talk::Address;
            (self.ack_at, self.ack_ends) = (None, None);
            if let Some(sending) = &mut self.sending {
                sending.heard = false;
            }
        }
        self.control = value & control::KEPT;
        if value & control::CLEAR != 0 && self.interrupt {
            // Not while `/ACK` is still low (PSF-3011).
            self.interrupt = self.has_reason();
        }
    }

    /// Something was plugged in or out, which spoils an exchange (PSF-3012).
    pub(crate) fn disturb(&mut self) {
        if self.talk != Talk::Address {
            self.talk = Talk::Over;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: u32 = 0x0;
    const STATUS: u32 = 0x4;
    const SETTINGS: u32 = 0x8;
    const SPEED: u32 = 0xC;
    const HIGH: u32 = 0xFFFF_0000;
    /// Send, select, interrupt on `/ACK`.
    const TALK: u32 = control::SEND | control::SELECT | control::ON_ACK;

    /// A port with what is plugged in, and its time.
    struct Bench {
        port: Port,
        cards: Cards,
        clock: u64,
        /// How often the interrupt was asked for.
        interrupts: u32,
    }

    impl Bench {
        /// Set up as programs do (PSF-3004, PSF-3006), with the first slot selected.
        fn new() -> Self {
            let mut bench = Self {
                port: Port::default(),
                cards: [Some(Card::formatted()), None],
                clock: 0,
                interrupts: 0,
            };
            bench.write(SPEED, HIGH, 0x88 << 16);
            bench.write(SETTINGS, 0xFFFF, 0x0D);
            bench.control(TALK);
            bench
        }

        fn write(&mut self, offset: u32, bits: u32, word: u32) {
            self.interrupts += u32::from(self.port.write(self.clock, offset, bits, word));
        }

        fn control(&mut self, value: u32) {
            self.write(SETTINGS, HIGH, value << 16);
        }

        fn status(&mut self) -> u32 {
            self.port.read(self.clock, STATUS)
        }

        /// Lets everything happen that is due up to `clock`.
        fn run_to(&mut self, clock: u64) {
            while self.port.next_event() <= clock {
                let at = self.port.next_event();
                self.interrupts += u32::from(self.port.step(at, &mut self.cards));
            }
            self.clock = clock;
        }

        /// Sends a byte and waits for all that comes of it. Returns the answer and
        /// whether the interrupt came.
        fn send(&mut self, byte: u8) -> (u8, bool) {
            let before = self.interrupts;
            self.write(DATA, 0xFF, u32::from(byte));
            self.run_to(self.clock + 40_000);
            self.control(TALK | self.port.control | control::CLEAR);
            (self.port.read(self.clock, DATA) as u8, self.interrupts != before)
        }

        fn send_all(&mut self, bytes: &[u8]) -> Vec<(u8, bool)> {
            bytes.iter().map(|&byte| self.send(byte)).collect()
        }

        fn select(&mut self, slot: u32) {
            self.control(0);
            self.control(TALK | (slot * control::SECOND_SLOT));
        }
    }

    /// PSF-3101, PSF-3103, PSF-3104, and PSF-3009 and PSF-3010 for the end.
    #[test]
    fn a_pad_is_read_with_and_without_buttons() {
        let mut bench = Bench::new();
        let read = [0x01, 0x42, 0, 0, 0];
        let none = [(0xFF, true), (0x41, true), (0x5A, true), (0xFF, true), (0xFF, false)];
        assert_eq!(bench.send_all(&read), none);

        // Start and cross; and L3, which a digital pad does not have.
        bench.port.pads[0] = Some(Pad { pressed: 1 << 3 | 1 << 14 | 1 << 1 });
        bench.select(0);
        let answers = bench.send_all(&read);
        assert_eq!(answers[3..], [(0xF7, true), (0xBF, false)]);
        assert_eq!(bench.send(0), (0xFF, false), "nobody answers after the end");
    }

    /// The buttons are those of one moment, also if they change in between.
    #[test]
    fn both_button_bytes_are_from_the_same_moment() {
        let mut bench = Bench::new();
        bench.send_all(&[0x01, 0x42, 0, 0]);
        bench.port.pads[0] = Some(Pad { pressed: 0xFFFF });
        assert_eq!(bench.send(0), (0xFF, false));
    }

    /// PSF-3007, PSF-3010, PSF-3103.
    #[test]
    fn an_empty_socket_gives_no_ack_and_no_interrupt() {
        let mut bench = Bench::new();
        bench.select(1);
        for address in [PAD, CARD] {
            assert_eq!(bench.send_all(&[address, 0x42]), [(0xFF, false); 2]);
            bench.select(1);
        }
        bench.cards[0] = None;
        bench.select(0);
        assert_eq!(bench.send(CARD), (0xFF, false));
    }

    /// PSF-3007, PSF-3008.
    #[test]
    fn a_wrong_address_or_command_ends_the_exchange() {
        let mut bench = Bench::new();
        // Nobody listens until the slot is selected again.
        assert_eq!(bench.send_all(&[0x21, 0x01, 0x42]), [(0xFF, false); 3]);
        bench.select(0);
        assert_eq!(bench.send_all(&[0x01, 0x43, 0]), [(0xFF, true), (0x41, false), (0xFF, false)]);
        bench.select(0);
        assert_eq!(bench.send_all(&[0x81, 0x42, 0]), [(0xFF, true), (0x08, false), (0xFF, false)]);
    }

    /// PSF-4001 through the port; the card's own tests are in `card.rs`.
    #[test]
    fn a_card_answers_at_its_address_and_only_its_slot() {
        let mut bench = Bench::new();
        bench.port.pads[1] = Some(Pad::default());
        bench.cards[1] = Some(Card::formatted());
        bench.cards[1].as_mut().unwrap().flag = 0;
        let start = [0x81, 0x52, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let answers: Vec<u8> = bench.send_all(&start).iter().map(|&(byte, _)| byte).collect();
        assert_eq!(answers[1..4], [0x08, 0x5A, 0x5D]);
        assert_eq!(answers[6..], [0x5C, 0x5D, 0, 0, b'M', b'C']);
        bench.select(1);
        assert_eq!(bench.send_all(&start[..2])[1], (0, true), "the other card");
    }

    /// PSF-3006, PSF-3009 to PSF-3011.
    #[test]
    fn the_interrupt_comes_with_ack_and_cannot_be_cleared_before_its_end() {
        let mut bench = Bench::new();
        bench.write(DATA, 0xFF, 0x01);
        bench.run_to(1499);
        assert_eq!((bench.interrupts, bench.status() & status::ACK), (0, 0));
        bench.run_to(1500);
        assert_eq!(bench.interrupts, 1);
        let both = status::ACK | status::INTERRUPT;
        assert_eq!(bench.status() & both, both);

        bench.control(TALK | control::CLEAR);
        assert_eq!(bench.status() & both, both);
        bench.run_to(1600);
        assert_eq!(bench.status() & both, status::INTERRUPT);
        bench.control(TALK | control::CLEAR);
        assert_eq!(bench.status() & both, 0);
        assert_eq!(bench.interrupts, 1, "once for one byte");
    }

    /// PSF-4007.
    #[test]
    fn a_card_takes_its_time_before_the_data() {
        let mut bench = Bench::new();
        bench.send_all(&[0x81, 0x52, 0, 0, 0, 0]);
        let (start, before) = (bench.clock, bench.interrupts);
        bench.write(DATA, 0xFF, 0);
        bench.run_to(start + 31_000);
        assert_eq!(bench.interrupts, before);
        bench.run_to(start + 31_000 + 8 * 0x88);
        assert_eq!(bench.interrupts, before + 1);
    }

    /// PSF-3003.
    #[test]
    fn the_status_follows_a_byte() {
        let mut bench = Bench::new();
        let mask = status::ROOM | status::RECEIVED | status::SENT;
        assert_eq!(bench.status() & mask, status::ROOM | status::SENT);
        bench.write(DATA, 0xFF, 0x01);
        assert_eq!(bench.status() & mask, status::ROOM, "on its way, with room for one more");
        bench.write(DATA, 0xFF, 0x42);
        assert_eq!(bench.status() & mask, 0);
        bench.run_to(8 * 0x88);
        assert_eq!(bench.status() & mask, status::ROOM | status::RECEIVED);
        bench.run_to(16 * 0x88);
        assert_eq!(bench.status() & mask, mask);
        assert_eq!(bench.port.read(0, DATA), 0x41FF, "the oldest first, the next shown");
        assert_eq!(bench.port.read(0, DATA), 0x41);
        assert_eq!(bench.status() & mask, status::ROOM | status::SENT);
    }

    /// PSF-3002, PSF-3005.
    #[test]
    fn eight_bytes_wait_and_are_counted_for_the_interrupt() {
        let mut bench = Bench::new();
        // An interrupt at 4 received bytes.
        bench.control(control::SEND | control::SELECT | control::ON_RECEIVE | 2 << 8);
        let send = |bench: &mut Bench| {
            bench.write(DATA, 0xFF, 0);
            bench.run_to(bench.clock + 2000);
            bench.interrupts
        };
        assert_eq!([(); 5].map(|()| send(&mut bench)), [0, 0, 0, 1, 1]);
        for _ in 0..5 {
            send(&mut bench);
        }
        assert_eq!(bench.port.received.len(), QUEUE);
    }

    /// PSF-3005.
    #[test]
    fn sending_waits_until_it_is_switched_on_and_interrupts() {
        let mut bench = Bench::new();
        bench.control(control::SELECT);
        bench.write(DATA, 0xFF, 0x01);
        assert_eq!(bench.port.next_event(), u64::MAX);
        assert_eq!(bench.status() & (status::ROOM | status::SENT), 0);
        bench.control(control::SELECT | control::SEND | control::ON_SEND);
        assert_eq!(bench.port.next_event(), 8 * 0x88);
        assert_eq!(bench.interrupts, 1);
    }

    /// PSF-3005.
    #[test]
    fn without_select_only_one_byte_is_taken_and_only_when_asked() {
        let mut bench = Bench::new();
        bench.control(control::SEND);
        assert_eq!(bench.port.control & control::TAKE_ONE, 0);
        let received = |bench: &mut Bench| {
            bench.write(DATA, 0xFF, 0x01);
            bench.run_to(bench.clock + 2000);
            bench.port.received.len()
        };
        assert_eq!(received(&mut bench), 0);
        bench.control(control::SEND | control::TAKE_ONE);
        assert_eq!([(); 2].map(|()| received(&mut bench)), [1, 1]);
        assert_eq!(bench.port.received[0], NOTHING, "and no device hears it");
    }

    /// PSF-3003 to PSF-3006.
    #[test]
    fn the_registers_are_16_bits_wide_and_can_be_reset() {
        let mut bench = Bench::new();
        assert_eq!(bench.port.read(0, SETTINGS), TALK << 16 | 0x0D);
        assert_eq!(bench.port.read(0, SPEED), 0x88 << 16);
        bench.write(SETTINGS, 0xFFFF, 0x0E);
        assert_eq!(bench.port.bit_time(), 16 * 0x88);
        assert_eq!(bench.port.read(0, SETTINGS), TALK << 16 | 0x0E, "the other half stays");

        bench.write(DATA, 0xFF, 0x01);
        bench.control(control::RESET);
        assert_eq!(bench.port.read(0, SETTINGS), 0);
        assert_eq!(bench.port.next_event(), u64::MAX, "nothing is on its way");
        assert!(bench.port.pads[0].is_some());
    }

    /// PSF-3012.
    #[test]
    fn a_card_put_in_does_not_go_on_where_the_other_was() {
        let mut bench = Bench::new();
        bench.send_all(&[0x81, 0x52, 0, 0]);
        bench.cards[0] = Some(Card::formatted());
        bench.port.disturb();
        assert_eq!(bench.send(0), (0xFF, false));
    }
}
