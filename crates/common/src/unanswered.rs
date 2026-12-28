//! What a game asked for and Pipit could not answer: a short list for the problem
//! report a player may send (`docs/research/game-problem-report.md`).
//!
//! An entry is a kind of request, which processor made it, a number naming the
//! request, and how often it came. Never put a piece of the game in it: no
//! instruction, address, memory or save data. A kind whose only number would be one
//! of those carries 0.
//!
//! The list is not machine state. A console keeps it in a `#[serde(skip)]` field,
//! so it is in no save state or state hash, and moves it over when it loads a state.

/// Different requests kept; further ones are only counted.
pub const CAPACITY: usize = 32;
/// Words per entry: `kind | unit << 8`, number, count.
const ENTRY: usize = 3;
/// Words before the first entry: entries used, requests that did not fit.
const HEAD: usize = 2;
/// Length of the block in 32-bit words.
pub const WORDS: usize = HEAD + ENTRY * CAPACITY;

/// The kinds of request. Sent reports hold these codes: add new ones, never
/// renumber. The PlayStation's own start at 32.
pub mod kind {
    /// A BIOS call; the number is the call's.
    pub const BIOS_CALL: u8 = 1;
    /// An undefined ARM instruction; the number is always 0.
    pub const UNDEFINED_ARM: u8 = 2;
    /// An undefined Thumb instruction; the number is always 0.
    pub const UNDEFINED_THUMB: u8 = 3;
    /// An illegal Game Boy instruction; the number is always 0.
    pub const ILLEGAL_INSTRUCTION: u8 = 4;
    /// A Game Boy cartridge type; the number is the header's type byte.
    pub const CARTRIDGE: u8 = 5;
    /// A hardware register; the number is its offset.
    pub const REGISTER: u8 = 6;
    /// A command to the save chip; the number is the command byte.
    pub const SAVE_COMMAND: u8 = 7;
    /// A command to a DS card; the number is its first byte.
    pub const CARD_COMMAND: u8 = 8;
    /// A command to the DS firmware chip; the number is the command byte.
    pub const FIRMWARE_COMMAND: u8 = 9;
    /// A command to the DS 3D engine; the number is the command byte.
    pub const COMMAND_3D: u8 = 10;
    /// A DS microphone reading; the number is the converter's channel.
    pub const MICROPHONE: u8 = 11;
}

/// One kept request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub kind: u8,
    /// Which processor asked, on a console with several.
    pub unit: u8,
    pub number: u32,
    pub count: u32,
}

/// The list. It lives in one heap block that never moves, whose layout the web app
/// reads directly, so that it can still do so after the core has crashed.
pub struct Unanswered {
    block: Box<[u32; WORDS]>,
    quiet: bool,
}

impl Default for Unanswered {
    fn default() -> Self {
        Self { block: Box::new([0; WORDS]), quiet: false }
    }
}

impl Unanswered {
    /// Adds one request. Only for paths that had nothing left to do anyway: it
    /// searches the list.
    #[cold]
    pub fn note(&mut self, kind: u8, unit: u8, number: u32) {
        let tag = u32::from(kind) | u32::from(unit) << 8;
        let quiet = self.quiet;
        let (head, entries) = self.block.split_at_mut(HEAD);
        let used = head[0] as usize;
        let (entries, _) = entries.as_chunks_mut::<ENTRY>();
        if let Some(entry) = entries[..used].iter_mut().find(|e| e[0] == tag && e[1] == number) {
            if !quiet {
                entry[2] = entry[2].saturating_add(1);
            }
        } else if used < CAPACITY {
            entries[used] = [tag, number, 1];
            head[0] += 1;
        } else if !quiet || head[1] == 0 {
            head[1] = head[1].saturating_add(1);
        }
    }

    /// While quiet, requests already listed are not counted again: for frames that
    /// are run a second time after a rollback. New ones are still listed.
    pub fn set_quiet(&mut self, quiet: bool) {
        self.quiet = quiet;
    }

    pub fn entries(&self) -> impl Iterator<Item = Entry> + '_ {
        let (entries, _) = self.block[HEAD..].as_chunks::<ENTRY>();
        entries[..self.block[0] as usize].iter().map(|&[tag, number, count]| Entry {
            kind: tag as u8,
            unit: (tag >> 8) as u8,
            number,
            count,
        })
    }

    /// Requests that came once the list was full.
    pub fn more(&self) -> u32 {
        self.block[1]
    }

    /// The whole block: entries used, requests that did not fit, then for each entry
    /// `kind | unit << 8`, number and count.
    pub fn words(&self) -> &[u32; WORDS] {
        &self.block
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_request_is_one_entry() {
        let mut list = Unanswered::default();
        assert_eq!(list.entries().count(), 0);
        list.note(kind::BIOS_CALL, 0, 0x2A);
        list.note(kind::BIOS_CALL, 0, 0x2A);
        list.note(kind::BIOS_CALL, 1, 0x2A);
        list.note(kind::REGISTER, 0, 0x2A);
        let entry = |kind, unit, count| Entry { kind, unit, number: 0x2A, count };
        let expected = [
            entry(kind::BIOS_CALL, 0, 2),
            entry(kind::BIOS_CALL, 1, 1),
            entry(kind::REGISTER, 0, 1),
        ];
        assert_eq!(list.entries().collect::<Vec<_>>(), expected);
        assert_eq!(list.more(), 0);
    }

    #[test]
    fn a_flood_keeps_the_first_and_counts_the_rest() {
        let mut list = Unanswered::default();
        for number in 0..100 {
            list.note(kind::BIOS_CALL, 0, number);
        }
        let numbers: Vec<u32> = list.entries().map(|e| e.number).collect();
        assert_eq!(numbers, (0..CAPACITY as u32).collect::<Vec<_>>());
        assert_eq!(list.more(), 100 - CAPACITY as u32);
        // One that is listed still counts.
        list.note(kind::BIOS_CALL, 0, 5);
        assert_eq!(list.entries().nth(5).unwrap().count, 2);
        assert_eq!(list.more(), 100 - CAPACITY as u32);
    }

    #[test]
    fn counts_stop_at_the_top() {
        let mut list = Unanswered::default();
        for number in 0..=CAPACITY as u32 {
            list.note(kind::BIOS_CALL, 0, number);
        }
        list.block[1] = u32::MAX;
        list.block[HEAD + 2] = u32::MAX;
        list.note(kind::BIOS_CALL, 0, 0);
        list.note(kind::BIOS_CALL, 0, 1000);
        assert_eq!(list.entries().next().unwrap().count, u32::MAX);
        assert_eq!(list.more(), u32::MAX);
    }

    #[test]
    fn quiet_lists_new_requests_without_counting_old_ones() {
        let mut list = Unanswered::default();
        list.note(kind::BIOS_CALL, 0, 1);
        list.set_quiet(true);
        for _ in 0..3 {
            list.note(kind::BIOS_CALL, 0, 1);
            list.note(kind::BIOS_CALL, 0, 2);
        }
        assert_eq!(list.entries().map(|e| e.count).collect::<Vec<_>>(), [1, 1]);
        for number in 0..100 {
            list.note(kind::REGISTER, 0, number);
        }
        assert_eq!(list.more(), 1, "that some did not fit, not how many");
        list.set_quiet(false);
        list.note(kind::BIOS_CALL, 0, 1);
        assert_eq!(list.entries().next().unwrap().count, 2);
    }

    #[test]
    fn the_block_is_laid_out_as_the_web_app_reads_it() {
        let mut list = Unanswered::default();
        let at = list.words().as_ptr();
        list.note(kind::BIOS_CALL, 1, 0x2A);
        assert_eq!(list.words()[..5], [1, 0, 0x101, 0x2A, 1]);
        let moved = list;
        assert_eq!(moved.words().as_ptr(), at);
    }
}
