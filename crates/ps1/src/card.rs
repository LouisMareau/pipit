//! Memory cards: what one holds, and how it answers on the controller port. The
//! numbers `PSF-…` are the facts in `docs/ps1-bios/facts-pad-card.md`.

use crate::memory::zeroed;
use crate::sio::Answer;
use pipit_common::snapshot;
use serde::{Deserialize, Serialize};

/// 16 blocks of 64 sectors of 128 bytes (PSF-4101).
pub const CARD_SIZE: usize = SECTORS * SECTOR;
const SECTORS: usize = 16 * 64;
const SECTOR: usize = 128;

/// The flag byte: nothing was written since the card was put in, and the last
/// write failed (PSF-4006).
const NEW: u8 = 1 << 3;
const WRITE_ERROR: u8 = 1 << 2;

/// A card in a slot. Its bytes are the plain content, as a card file has it.
#[derive(Serialize, Deserialize)]
pub struct Card {
    #[serde(with = "snapshot::bytes_box")]
    data: Box<[u8; CARD_SIZE]>,
    pub(crate) flag: u8,
    /// Written to since the content was last handed out. Not part of a state.
    #[serde(skip)]
    changed: bool,
}

impl Card {
    fn new(data: Box<[u8; CARD_SIZE]>) -> Self {
        Self { data, flag: NEW, changed: false }
    }

    /// An empty card that is ready for use (PSF-4102 to PSF-4108). **A choice:**
    /// what no fact mentions is 0.
    pub fn formatted() -> Self {
        let mut data = zeroed::<CARD_SIZE>();
        for (n, frame) in data.as_chunks_mut::<SECTOR>().0.iter_mut().take(64).enumerate() {
            match n {
                // The header, and the frame to test writing with.
                0 | 63 => frame[..2].copy_from_slice(b"MC"),
                // The directory: a free block, with none after it.
                1..=15 => {
                    frame[0] = 0xA0;
                    frame[8..10].fill(0xFF);
                }
                // The list of broken sectors: none.
                16..=35 => frame[..4].fill(0xFF),
                56..=62 => {
                    frame.fill(0xFF);
                    continue;
                }
                _ => {}
            }
            frame[SECTOR - 1] = checksum(&frame[..SECTOR - 1]);
        }
        Self::new(data)
    }

    /// A card with this content, `None` if it is not [`CARD_SIZE`] bytes.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != CARD_SIZE {
            return None;
        }
        let mut data = zeroed();
        data.copy_from_slice(bytes);
        Some(Self::new(data))
    }

    pub fn bytes(&self) -> &[u8] {
        &self.data[..]
    }

    /// Whether it was written to since the last call.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// This card out of a state takes the place of `now`. If the content is another
    /// one, whoever keeps it has to hear of it.
    pub(crate) fn instead_of(mut self, now: Option<&Card>) -> Self {
        self.changed = now.is_none_or(|now| now.changed || now.data != self.data);
        self
    }

    fn sector(&self, sector: u16) -> Option<&[u8; SECTOR]> {
        self.data.as_chunks::<SECTOR>().0.get(usize::from(sector))
    }

    fn write(&mut self, sector: u16, data: &[u8; SECTOR]) -> bool {
        let Some(place) = self.data.as_chunks_mut::<SECTOR>().0.get_mut(usize::from(sector)) else {
            return false;
        };
        self.changed |= place != data;
        *place = *data;
        true
    }
}

/// All bytes with exclusive OR (PSF-4004, PSF-4103).
fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |sum, byte| sum ^ byte)
}

const READ: u8 = 0x52;
const WRITE: u8 = 0x57;
const IDENTIFY: u8 = 0x53;

/// How a write ends (PSF-4003). A read ends with `GOOD` too (PSF-4001).
const GOOD: u8 = 0x47;
const BAD_CHECKSUM: u8 = 0x4E;
const BAD_SECTOR: u8 = 0xFF;

/// What a card answers while it means nothing. **A choice.**
const NO_USE: u8 = 0;

/// How far an exchange with a card has come. The address byte is number 0.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Exchange {
    number: usize,
    command: u8,
    sector: u16,
    checksum: u8,
    /// What is to be written, until the end shows that it is good.
    #[serde(with = "snapshot::array")]
    data: [u8; SECTOR],
}

impl Default for Exchange {
    fn default() -> Self {
        Self { number: 0, command: 0, sector: 0, checksum: 0, data: [0; SECTOR] }
    }
}

impl Exchange {
    /// The byte after the last one came; what the card answers at the same time.
    pub(crate) fn next(&mut self, byte: u8, card: &mut Card) -> Answer {
        self.number += 1;
        match (self.number, self.command) {
            (1, _) => {
                self.command = byte;
                match byte {
                    READ | WRITE | IDENTIFY => Answer::more(card.flag),
                    // It ends here with any other (PSF-4005).
                    _ => Answer::last(card.flag),
                }
            }
            (2, _) => Answer::more(0x5A),
            (3, _) => Answer::more(0x5D),
            (4, READ | WRITE) => {
                self.sector = u16::from(byte) << 8;
                self.checksum = byte;
                Answer::more(NO_USE)
            }
            (5, READ | WRITE) => {
                self.sector |= u16::from(byte);
                self.checksum ^= byte;
                Answer::more(NO_USE)
            }
            (number, READ) => self.read(number, card),
            (number, WRITE) => self.write(number, byte, card),
            (number, _) => identify(number),
        }
    }

    /// From byte 6 on (PSF-4001).
    fn read(&mut self, number: usize, card: &Card) -> Answer {
        let Some(data) = card.sector(self.sector) else {
            return match number {
                6 => Answer::slow(0x5C),
                7 => Answer::more(0x5D),
                // The number FFFFh, and nothing after it (PSF-4002).
                8 => Answer::more(0xFF),
                _ => Answer::last(0xFF),
            };
        };
        let [high, low] = self.sector.to_be_bytes();
        match number {
            // The pause before the data (PSF-4007).
            6 => Answer::slow(0x5C),
            7 => Answer::more(0x5D),
            8 => Answer::more(high),
            9 => Answer::more(low),
            10..=137 => Answer::more(data[number - 10]),
            138 => Answer::more(self.checksum ^ checksum(data)),
            _ => Answer::last(GOOD),
        }
    }

    /// From byte 6 on (PSF-4003).
    fn write(&mut self, number: usize, byte: u8, card: &mut Card) -> Answer {
        match number {
            6..=133 => {
                self.data[number - 6] = byte;
                self.checksum ^= byte;
                Answer::more(NO_USE)
            }
            134 => {
                // 0 from here on if it is the right one.
                self.checksum ^= byte;
                Answer::more(NO_USE)
            }
            135 => Answer::more(0x5C),
            136 => Answer::more(0x5D),
            // **Choices:** the data is stored with the end byte, not before; a bad
            // sector counts more than a bad checksum; and a failed write leaves
            // the sign of a new card.
            _ => {
                let end = if usize::from(self.sector) >= SECTORS {
                    BAD_SECTOR
                } else if self.checksum != 0 {
                    BAD_CHECKSUM
                } else {
                    card.write(self.sector, &self.data);
                    GOOD
                };
                card.flag = if end == GOOD { 0 } else { card.flag | WRITE_ERROR };
                Answer::last(end)
            }
        }
    }
}

/// From byte 4 on (PSF-4005).
fn identify(number: usize) -> Answer {
    match number {
        4 => Answer::more(0x5C),
        5 => Answer::more(0x5D),
        6 => Answer::more(0x04),
        7 | 8 => Answer::more(0x00),
        _ => Answer::last(0x80),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sends `bytes`, after the address, and returns the answers. The card must go
    /// on after each but the last, and end there.
    fn exchange(card: &mut Card, bytes: &[u8]) -> Vec<u8> {
        let mut exchange = Exchange::default();
        let answers: Vec<_> = bytes.iter().map(|&byte| exchange.next(byte, card)).collect();
        for (n, answer) in answers.iter().enumerate() {
            assert_eq!(answer.ack.is_some(), n + 1 != bytes.len(), "byte {}", n + 1);
        }
        answers.iter().map(|answer| answer.byte).collect()
    }

    fn read(card: &mut Card, sector: u16) -> Vec<u8> {
        let [high, low] = sector.to_be_bytes();
        let mut bytes = vec![READ, 0, 0, high, low];
        bytes.resize(if usize::from(sector) < SECTORS { 139 } else { 9 }, 0);
        exchange(card, &bytes)
    }

    /// `wrong` is what the checksum is off by. Returns the flag and the end byte.
    fn write(card: &mut Card, sector: u16, data: &[u8; SECTOR], wrong: u8) -> [u8; 2] {
        let [high, low] = sector.to_be_bytes();
        let sum = checksum(data) ^ high ^ low ^ wrong;
        let bytes = [&[WRITE, 0, 0, high, low], &data[..], &[sum, 0, 0, 0]].concat();
        let answers = exchange(card, &bytes);
        assert_eq!(answers[1..3], [0x5A, 0x5D]);
        assert_eq!(answers[134..136], [0x5C, 0x5D]);
        [answers[0], answers[136]]
    }

    fn pattern() -> [u8; SECTOR] {
        std::array::from_fn(|i| (i as u8).wrapping_mul(3).wrapping_add(1))
    }

    /// PSF-4001, PSF-4003, PSF-4004, PSF-4006.
    #[test]
    fn a_sector_is_written_and_read_back() {
        let mut card = Card::formatted();
        assert_eq!(write(&mut card, 0x3FF, &pattern(), 0), [NEW, GOOD]);
        assert_eq!(card.bytes()[CARD_SIZE - SECTOR..], pattern());

        let answers = read(&mut card, 0x3FF);
        assert_eq!(answers[..3], [0, 0x5A, 0x5D], "no longer new");
        assert_eq!(answers[5..9], [0x5C, 0x5D, 0x03, 0xFF]);
        assert_eq!(answers[9..137], pattern());
        assert_eq!(answers[137..], [checksum(&pattern()) ^ 0x03 ^ 0xFF, GOOD]);
    }

    /// PSF-4003, PSF-4006.
    #[test]
    fn a_write_that_fails_changes_nothing_but_the_flag() {
        let mut card = Card::formatted();
        assert_eq!(write(&mut card, 5, &pattern(), 1), [NEW, BAD_CHECKSUM]);
        assert_eq!(write(&mut card, 0x400, &pattern(), 0), [NEW | WRITE_ERROR, BAD_SECTOR]);
        assert!(card.bytes() == Card::formatted().bytes());
        assert!(!card.take_changed());
        assert_eq!(write(&mut card, 5, &pattern(), 0), [NEW | WRITE_ERROR, GOOD]);
        assert_eq!(read(&mut card, 5)[0], 0, "a good one clears both");
    }

    /// PSF-4002.
    #[test]
    fn a_sector_out_of_range_is_read_as_number_ffff() {
        for sector in [0x400, 0xFFFF] {
            let answers = read(&mut Card::formatted(), sector);
            assert_eq!(answers[5..], [0x5C, 0x5D, 0xFF, 0xFF]);
        }
    }

    /// PSF-4005.
    #[test]
    fn the_other_commands() {
        let mut card = Card::formatted();
        let answers = exchange(&mut card, &[IDENTIFY, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(answers, [NEW, 0x5A, 0x5D, 0x5C, 0x5D, 0x04, 0, 0, 0x80]);
        assert_eq!(exchange(&mut card, &[0x42]), [NEW], "it ends with the command");
    }

    /// PSF-4007.
    #[test]
    fn only_a_read_pauses_and_only_at_its_seventh_byte() {
        let slow = |command| {
            let mut card = Card::formatted();
            let mut exchange = Exchange::default();
            let mut slow = Vec::new();
            for number in 1..137 {
                let byte = if number == 1 { command } else { 0 };
                if exchange.next(byte, &mut card).ack > Answer::more(0).ack {
                    // Counted from 1, with the address.
                    slow.push(number + 1);
                }
            }
            slow
        };
        assert_eq!(slow(READ), [7]);
        assert!(slow(WRITE).is_empty());
    }

    /// PSF-4102, PSF-4103, PSF-4105 to PSF-4108.
    #[test]
    fn a_new_card_is_formatted() {
        let card = Card::formatted();
        let frame = |n| card.sector(n).unwrap();
        assert_eq!((&frame(0)[..3], frame(0)[127]), (&b"MC\0"[..], 0x0E));
        assert_eq!(frame(63), frame(0));
        for n in 1..=15 {
            assert_eq!(frame(n)[..4], [0xA0, 0, 0, 0]);
            assert_eq!(frame(n)[8..10], [0xFF, 0xFF]);
        }
        for n in 16..=35 {
            assert_eq!(frame(n)[..4], [0xFF; 4]);
        }
        for n in 0..=35 {
            assert_eq!(checksum(frame(n)), 0, "the checksum of frame {n}");
        }
        assert!(card.bytes()[64 * SECTOR..].iter().all(|&byte| byte == 0));
    }

    #[test]
    fn a_change_is_told_once_and_a_card_has_one_size() {
        let mut card = Card::formatted();
        assert!(!card.take_changed());
        write(&mut card, 70, &pattern(), 0);
        assert!(card.take_changed());
        assert!(!card.take_changed());
        write(&mut card, 70, &pattern(), 0);
        assert!(!card.take_changed(), "the same bytes again");

        let copy = Card::from_bytes(card.bytes()).unwrap();
        assert!(copy.bytes() == card.bytes());
        assert_eq!(copy.flag, NEW, "it was just put in");
        assert!(Card::from_bytes(&card.bytes()[1..]).is_none());
        assert!(Card::from_bytes(&[]).is_none());
    }
}
