//! Memory cards: what the bytes of an exchange mean, the directory, and work that
//! takes several sectors. The program sends the bytes and does all the waiting.
//!
//! A sector goes over the line in one exchange, begun by the vertical blank and
//! carried on by interrupt 7. When it ends, [`over`] says what happens next: the
//! next sector of a job, or events. A service that has to wait is asked again
//! after the job, with the stage it had reached.

use super::super::asm::reg::*;
use super::super::program::card_ram::*;
use super::super::program::{ERROR_AT, HANDLES_AT};
use super::Call;

/// Cycles for a step. **A choice:** a few dozen instructions, some with loads.
const STEP: u64 = 200;

const SECTOR: u32 = 128;
/// Sectors in a block (PSF-4101).
const BLOCK: u32 = 64;
const BLOCK_BYTES: u32 = BLOCK * SECTOR;

/// Bits of the flag byte (PSF-4006).
const CHANGED_CARD: u32 = 1 << 3;
const WRITE_FAILED: u32 = 1 << 2;

/// How a sector's exchange ended.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Good,
    /// Nobody answered.
    TimeOut,
    /// The flag says that the card was changed (PSF-4220).
    Changed,
    Failed,
    /// Asked about, the card says that the last write failed (PSF-4213).
    WriteFailed,
}

const OUTCOMES: [Outcome; 5] =
    [Outcome::Good, Outcome::TimeOut, Outcome::Changed, Outcome::Failed, Outcome::WriteFailed];

/// Status values (PSF-4212).
const READY: u32 = 0x01;
const READING: u32 = 0x02;
const WRITING: u32 = 0x04;
const ASKING: u32 = 0x08;
const TIMED_OUT: u32 = 0x11;
const FAILED: u32 = 0x21;

/// Specs (PSF-2322, PSF-4207, PSF-4208) and the higher class.
const DONE: u32 = 0x0004;
const TIME_OUT: u32 = 0x0100;
const NEW_DEVICE: u32 = 0x2000;
const ERROR: u32 = 0x8000;
const EARLIER_WRITE: u32 = 0x8001;
const HIGHER_CLASS: u32 = 0xF400_0001;

/// Jobs.
const NO_JOB: u32 = 0;
const LOAD: u32 = 1;
const FORMAT: u32 = 2;
const STORE: u32 = 3;
const READ_FILE: u32 = 4;
const WRITE_FILE: u32 = 5;

/// Error numbers (PSF-1817).
const NOT_FOUND: u32 = 0x02;
const BAD_PORT: u32 = 0x06;
const GENERAL: u32 = 0x10;
const EXISTS: u32 = 0x11;
const BAD_PLACE: u32 = 0x16;
const NO_ROOM: u32 = 0x1C;

/// Mode bits of open (PSF-1802).
const CREATE: u32 = 1 << 9;
const DOES_NOT_WAIT: u32 = 1 << 15;

/// Directory entries (PSF-4104, PSF-4105).
const FIRST: u32 = 0x51;
const MIDDLE: u32 = 0x52;
const LAST: u32 = 0x53;
const FREE: u32 = 0xA0;
/// Added to the state of a block in use when its file is erased.
const DELETED: u32 = 0x50;
const ENTRIES: std::ops::Range<u32> = 1..16;
const LENGTH: u32 = 4;
const NEXT: u32 = 8;
const NO_NEXT: u32 = 0xFFFF;
const NAME: u32 = 0xA;
const LONGEST_NAME: usize = 20;

/// The list of broken sectors and what stands in for them (PSF-4106).
const BROKEN_LIST: u32 = 16;
const BROKEN_COUNT: u32 = 20;
const STAND_INS: u32 = 36;
/// PSF-4107.
const TEST_FRAME: u32 = 63;

/// The frames format writes, in this order. The first shows whether the card can be
/// written to and takes the flag back; the header comes last, so that a card is not
/// taken for formatted before it is.
/// Own choice: PSF-4108 leaves unknown what else is written; the usual contents of
/// PSF-4106 and PSF-4107. The frames that stand in for broken sectors stay.
fn formatted_frame(step: u32) -> Option<u32> {
    let frames = (56..64).rev().chain((0..BROKEN_LIST + BROKEN_COUNT).rev());
    frames.into_iter().nth(step as usize)
}

impl Call<'_> {
    fn port(&mut self, slot: u32) -> u32 {
        self.word(slot + slot::PORT)
    }

    fn put_short(&mut self, address: u32, value: u32) {
        self.put(address, value as u8);
        self.put(address + 1, (value >> 8) as u8);
    }

    fn short(&mut self, address: u32) -> u32 {
        u32::from(self.peek(address)) | u32::from(self.peek(address + 1)) << 8
    }

    /// Text up to its zero, or up to `most` bytes.
    fn text(&mut self, address: u32, most: u32) -> Vec<u8> {
        (0..most)
            .map(|i| self.byte(address.wrapping_add(i)))
            .take_while(|&byte| byte != 0)
            .collect()
    }

    fn fill(&mut self, address: u32, count: u32, byte: u8) {
        (0..count).for_each(|i| self.put(address + i, byte));
    }

    /// Writes the last byte of a frame (PSF-4103).
    fn seal(&mut self, frame: u32) {
        let sum = (0..SECTOR - 1).fold(0, |sum, i| sum ^ self.peek(frame + i));
        self.put(frame + SECTOR - 1, sum);
    }

    /// Makes frame `number` of block 0 as on a freshly formatted card (PSF-4102,
    /// PSF-4104 to PSF-4108).
    fn fresh_frame(&mut self, at: u32, number: u32) {
        self.fill(at, SECTOR, 0);
        match number {
            0 | TEST_FRAME => {
                self.put(at, b'M');
                self.put(at + 1, b'C');
            }
            1..=15 => {
                self.put(at, FREE as u8);
                self.put_short(at + NEXT, NO_NEXT);
            }
            16..=35 => self.put_word(at, u32::MAX),
            // All of it, the last byte too.
            _ => return self.fill(at, SECTOR, 0xFF),
        }
        self.seal(at);
    }

    fn busy(&mut self, slot: u32) -> bool {
        self.word(slot + slot::PHASE) != phase::NONE || self.word(slot + slot::JOB) != NO_JOB
    }

    /// Another card may be in the slot now.
    fn forget(&mut self, slot: u32) {
        self.put_word(slot + slot::KNOWN, 0);
        let seen = self.word(slot + slot::CARDS_SEEN);
        self.put_word(slot + slot::CARDS_SEEN, seen.wrapping_add(1));
    }

    /// Has a sector wait for its picture frame. The slot is not busy.
    fn begin(&mut self, slot: u32, command: u32, sector: u32, buffer: u32, lenient: bool) {
        let status = match command {
            command::READ => READING,
            command::WRITE => WRITING,
            _ => ASKING,
        };
        for (field, value) in [
            (slot::STATUS, status),
            (slot::COMMAND, command),
            (slot::SECTOR, sector),
            (slot::BUFFER, buffer),
            (slot::LENIENT, u32::from(lenient)),
            (slot::NUMBER, 0),
            (slot::FLAG, 0),
            (slot::TELLS, 0),
            (slot::PHASE, phase::WAITS),
        ] {
            self.put_word(slot + field, value);
        }
    }

    /// Adds an event to those the program delivers when the part is done.
    fn news(&mut self, class: u32, spec: u32) {
        let mut at = NEWS;
        while self.word(at) != 0 {
            at += 8;
        }
        debug_assert!(at < NEWS + 8 * MOST_NEWS, "more events than MOST_NEWS");
        for (i, word) in [class, spec, 0].into_iter().enumerate() {
            self.put_word(at + 4 * i as u32, word);
        }
    }
}

/// The slot of a port, `None` if there is no such port (PSF-4211, PSF-4219).
fn slot_of(port: u32) -> Option<u32> {
    (port & !0x13 == 0).then_some(SLOTS + (port >> 4) * slot::SIZE)
}

/// Starts the sector operation `A3` for a program: port `A0`, sector `A1`, memory
/// `A2`, and in `T0` who hears of it. The result is 1, or 0 if it does not start
/// (PSF-4210, PSF-4213, PSF-4214).
///
/// Own choice: PSF-4221 leaves unknown what happens while an operation is under way;
/// one on the same slot is refused and the first goes on, the other slot is free.
pub(super) fn start(call: &mut Call) {
    call.cycles += STEP;
    let [port, sector, buffer, command, tells] = [A0, A1, A2, A3, T0].map(|r| call.get(r));
    let Some(slot) = slot_of(port) else {
        return call.end(0);
    };
    if sector > LAST_SECTOR || call.busy(slot) {
        return call.end(0);
    }
    call.put_word(slot + slot::ADDRESS, 0x81 + (port & 3));
    match command {
        command::ASK => call.begin(slot, command, 0, 0, true),
        command::TEST => {
            let frame = slot + slot::SCRATCH;
            call.fresh_frame(frame, TEST_FRAME);
            call.begin(slot, command::WRITE, TEST_FRAME, frame, true);
        }
        _ => {
            let lenient = call.word(NEW_CARD) != 0;
            call.put_word(NEW_CARD, 0);
            call.begin(slot, command, sector, buffer, lenient);
            // What the program writes there is not in the directory kept here.
            if command == command::WRITE && sector < BLOCK {
                call.put_word(slot + slot::KNOWN, 0);
            }
        }
    }
    call.put_word(slot + slot::TELLS, tells);
    call.end(1);
}

/// The card of the slot at `A1` answered `A0`. The result is the next byte to send,
/// perhaps with [`LAST_BYTE`], or [`NO_BYTE`] (PSF-4001 to PSF-4006).
pub(super) fn byte(call: &mut Call) {
    call.cycles += STEP;
    let (answer, slot) = (call.get(A0) & 0xFF, call.get(A1));
    let [command, sector, buffer, number, sum] =
        [slot::COMMAND, slot::SECTOR, slot::BUFFER, slot::NUMBER, slot::SUM]
            .map(|field| call.word(slot + field));
    let writes = command == command::WRITE;
    let last = if writes { 137 } else { 139 };
    let [low, high, ..] = sector.to_le_bytes().map(u32::from);

    // What came. 0, 4 and 5 mean nothing, nor does what comes while data goes out.
    let mut sum = if number == 4 { low ^ high } else { sum };
    let expected = |wanted| if answer == wanted { None } else { Some(Outcome::Failed) };
    let ended = match number {
        1 => flag(call, slot, answer),
        2 => expected(0x5A),
        3 => expected(0x5D),
        135 if writes => expected(0x5C),
        136 if writes => expected(0x5D),
        137 if writes => Some(if answer == 0x47 { Outcome::Good } else { Outcome::Failed }),
        _ if writes => None,
        6 => expected(0x5C),
        7 => expected(0x5D),
        8 => expected(high),
        9 => expected(low),
        10..=137 => {
            call.put(buffer.wrapping_add(number - 10), answer as u8);
            sum ^= answer;
            None
        }
        138 => expected(sum),
        139 => Some(if answer == 0x47 { Outcome::Good } else { Outcome::Failed }),
        _ => None,
    };
    if let Some(outcome) = ended {
        call.put_word(slot + slot::OUTCOME, outcome as u32);
        return call.end(NO_BYTE);
    }

    let number = number + 1;
    let next = match number {
        1 if writes => command::WRITE,
        1 => command::READ,
        4 => high,
        5 => low,
        6..=133 if writes => {
            let byte = u32::from(call.peek(buffer.wrapping_add(number - 6)));
            sum ^= byte;
            byte
        }
        134 if writes => sum,
        _ => 0,
    };
    call.put_word(slot + slot::NUMBER, number);
    call.put_word(slot + slot::SUM, sum);
    call.end(next | if number == last { LAST_BYTE } else { 0 });
}

/// The flag byte came (PSF-4006, PSF-4213, PSF-4220). It ends the exchange if that
/// was the question, or if the card was changed and nobody said it may be.
fn flag(call: &mut Call, slot: u32, flag: u32) -> Option<Outcome> {
    call.put_word(slot + slot::FLAG, flag);
    let changed = flag & CHANGED_CARD != 0;
    if changed {
        call.forget(slot);
    }
    if call.word(slot + slot::COMMAND) == command::ASK {
        return Some(match flag {
            _ if changed => Outcome::Changed,
            _ if flag & WRITE_FAILED != 0 => Outcome::WriteFailed,
            _ => Outcome::Good,
        });
    }
    (changed && call.word(slot + slot::LENIENT) == 0).then_some(Outcome::Changed)
}

/// The exchange of the slot at `A0` is over; `A1` is not 0 if that is because nobody
/// answered. Sets the status, goes on with the job, and leaves events in [`NEWS`].
///
/// Own choice: PSF-4209, PSF-4213 and PSF-4220 leave unknown which events come. The
/// lower class hears of each sector a program asked for: done, time-out, new device
/// for a changed card, or error. PSF-4208 calls `0100h` "busy"; PSF-2322 has it as
/// time-out. The higher class hears of _card_info, _card_load and files.
pub(super) fn over(call: &mut Call) {
    call.cycles += STEP;
    let slot = call.get(A0);
    call.put_word(NEWS, 0);
    let outcome = if call.get(A1) != 0 {
        call.forget(slot);
        Outcome::TimeOut
    } else {
        let outcome = call.word(slot + slot::OUTCOME) as usize;
        OUTCOMES.get(outcome).copied().unwrap_or(Outcome::Failed)
    };
    let status = match outcome {
        Outcome::Good => READY,
        Outcome::TimeOut => TIMED_OUT,
        _ => FAILED,
    };
    call.put_word(slot + slot::STATUS, status);
    call.put_word(slot + slot::PHASE, phase::NONE);
    call.put_word(LAST_SLOT, u32::from(slot != SLOTS));

    let tells = call.word(slot + slot::TELLS);
    if tells & tells::LOWER != 0 {
        let spec = match outcome {
            Outcome::Good => DONE,
            Outcome::TimeOut => TIME_OUT,
            Outcome::Changed => NEW_DEVICE,
            Outcome::Failed => ERROR,
            Outcome::WriteFailed => EARLIER_WRITE,
        };
        call.news(LOWER_CLASS, spec);
        // An earlier write that failed shows with whatever comes next (PSF-4210).
        let earlier = call.word(slot + slot::FLAG) & WRITE_FAILED != 0;
        if earlier && spec != EARLIER_WRITE {
            call.news(LOWER_CLASS, EARLIER_WRITE);
        }
    }
    if tells & tells::HIGHER != 0 {
        call.news(HIGHER_CLASS, higher_spec(outcome));
    }
    if call.word(slot + slot::JOB) != NO_JOB {
        if outcome == Outcome::Good {
            next_step(call, slot);
        } else {
            // Own choice: PSF-4226 leaves unknown which error number open gives
            // when the slot has no card; `10h`, the general error of PSF-1817, as
            // for any other sector of a job that fails, a time-out included.
            end_job(call, slot, GENERAL, higher_spec(outcome));
        }
    }
    call.end(0);
}

/// PSF-4207.
fn higher_spec(outcome: Outcome) -> u32 {
    match outcome {
        Outcome::Good => DONE,
        Outcome::TimeOut | Outcome::Changed => NEW_DEVICE,
        Outcome::Failed | Outcome::WriteFailed => ERROR,
    }
}

/// The service was stopped: what is under way ends as failed, without events
/// (PSF-3204). Own choice: PSF-4228 leaves unknown what becomes of a call that
/// waits; it fails, so that it does not wait for ever.
pub(super) fn stop(call: &mut Call) {
    call.cycles += STEP;
    for slot in [SLOTS, SLOTS + slot::SIZE] {
        if call.word(slot + slot::PHASE) != phase::NONE {
            call.put_word(slot + slot::PHASE, phase::NONE);
            call.put_word(slot + slot::STATUS, FAILED);
        }
        if call.word(slot + slot::JOB) != NO_JOB {
            call.put_word(slot + slot::JOB, NO_JOB);
            call.put_word(slot + slot::RESULT, GENERAL);
            call.put_word(slot + slot::KNOWN, 0);
        }
    }
    call.put_word(CARDS_ON, 0);
    call.put_word(ON_THE_LINE, 0);
    call.end(0);
}

/// Begins a job and its first sector. The slot is not busy.
fn begin_job(call: &mut Call, slot: u32, job: u32, port: u32) {
    call.put_word(slot + slot::ADDRESS, 0x81 + (port & 3));
    call.put_word(slot + slot::PORT, port);
    call.put_word(slot + slot::JOB, job);
    call.put_word(slot + slot::STEP, 0);
    call.put_word(slot + slot::RESULT, 0);
    call.put_word(slot + slot::JOB_TELLS, 0);
    if matches!(job, LOAD | FORMAT) {
        call.put_word(slot + slot::KNOWN, 0);
    }
    match job {
        // Own choice: PSF-4220 leaves unknown what a changed card does to services
        // that need its directory; they read it, and take the flag back.
        LOAD => call.begin(slot, command::READ, 0, slot + slot::DIRECTORY, true),
        FORMAT => format_frame(call, slot, 0),
        STORE => store_frame(call, slot),
        _ => file_sector(call, slot),
    }
}

/// A sector of the job went well: the next one, or the end.
fn next_step(call: &mut Call, slot: u32) {
    let step = call.word(slot + slot::STEP) + 1;
    call.put_word(slot + slot::STEP, step);
    match call.word(slot + slot::JOB) {
        LOAD => load_step(call, slot, step),
        FORMAT => format_frame(call, slot, step),
        STORE => store_frame(call, slot),
        _ => {
            for (field, change) in
                [(slot::MEMORY, SECTOR), (slot::AT, SECTOR), (slot::LEFT, SECTOR.wrapping_neg())]
            {
                let value = call.word(slot + field);
                call.put_word(slot + field, value.wrapping_add(change));
            }
            if call.word(slot + slot::LEFT) == 0 {
                end_job(call, slot, 0, DONE);
            } else {
                file_sector(call, slot);
            }
        }
    }
}

/// Ends the job with an error number, 0 for none, and the spec for the higher class.
fn end_job(call: &mut Call, slot: u32, error: u32, spec: u32) {
    let job = call.word(slot + slot::JOB);
    call.put_word(slot + slot::JOB, NO_JOB);
    call.put_word(slot + slot::RESULT, error);
    if job == STORE && error != 0 {
        // The card and the directory kept here may differ.
        call.put_word(slot + slot::KNOWN, 0);
    }
    if matches!(job, READ_FILE | WRITE_FILE) {
        let file = call.word(slot + slot::FILE);
        if error == 0 {
            let position = call.word(file + file::POSITION);
            let total = call.word(slot + slot::TOTAL);
            call.put_word(file + file::POSITION, position.wrapping_add(total));
            // The class is the handle (PSF-4207), so 0 would end the list; handles
            // 0 and 1 are the terminal's unless a program closes them.
            let handle = (file - HANDLES_AT) / file::SIZE;
            if handle != 0 {
                call.news(handle, DONE);
            }
        } else {
            call.put_word(file + file::LAST_ERROR, error);
            call.put_word(ERROR_AT, error);
        }
    }
    if call.word(slot + slot::JOB_TELLS) != 0 {
        call.news(HIGHER_CLASS, spec);
    }
}

/// Reading the directory: the header; the test frame, if the flag is to be taken
/// back; the 15 entries; the 20 frames of broken sectors.
fn load_step(call: &mut Call, slot: u32, step: u32) {
    let directory = slot + slot::DIRECTORY;
    let step = match step {
        1 => {
            if call.short(directory) != u32::from(u16::from_le_bytes(*b"MC")) {
                // PSF-4216.
                if call.word(AUTO_FORMAT) != 0 {
                    call.put_word(slot + slot::JOB, FORMAT);
                    call.put_word(slot + slot::STEP, 0);
                    return format_frame(call, slot, 0);
                }
                return end_job(call, slot, GENERAL, NEW_DEVICE);
            }
            if call.word(slot + slot::FLAG) & CHANGED_CARD != 0 {
                let frame = slot + slot::SCRATCH;
                call.fresh_frame(frame, TEST_FRAME);
                return call.begin(slot, command::WRITE, TEST_FRAME, frame, true);
            }
            call.put_word(slot + slot::STEP, 2);
            2
        }
        _ => step,
    };
    // From step 2 on: frame `step - 1`.
    let done = step - 2;
    if done >= BROKEN_LIST {
        let sector = call.word(slot + slot::SCRATCH);
        call.put_word(slot + slot::BROKEN + 4 * (done - BROKEN_LIST), sector);
    }
    let frame = step - 1;
    if frame < BROKEN_LIST {
        call.begin(slot, command::READ, frame, directory + SECTOR * frame, false);
    } else if frame < BROKEN_LIST + BROKEN_COUNT {
        call.begin(slot, command::READ, frame, slot + slot::SCRATCH, false);
    } else {
        call.put_word(slot + slot::KNOWN, 1);
        end_job(call, slot, 0, DONE);
    }
}

/// Writes the frame of this step of formatting (PSF-1814, PSF-4108).
fn format_frame(call: &mut Call, slot: u32, step: u32) {
    let Some(frame) = formatted_frame(step) else {
        call.put_word(slot + slot::KNOWN, 1);
        return end_job(call, slot, 0, DONE);
    };
    let at = if frame < BROKEN_LIST {
        slot + slot::DIRECTORY + SECTOR * frame
    } else {
        slot + slot::SCRATCH
    };
    call.fresh_frame(at, frame);
    if (BROKEN_LIST..BROKEN_LIST + BROKEN_COUNT).contains(&frame) {
        call.put_word(slot + slot::BROKEN + 4 * (frame - BROKEN_LIST), u32::MAX);
    }
    call.begin(slot, command::WRITE, frame, at, step == 0);
}

/// Writes the last of the changed directory frames. So the first block of a new
/// file, without which the others are nothing, comes last.
fn store_frame(call: &mut Call, slot: u32) {
    let changed = call.word(slot + slot::CHANGED);
    if changed == 0 {
        return end_job(call, slot, 0, DONE);
    }
    let frame = changed.ilog2();
    call.put_word(slot + slot::CHANGED, changed ^ 1 << frame);
    let at = slot + slot::DIRECTORY + SECTOR * frame;
    call.begin(slot, command::WRITE, frame, at, false);
}

/// The next sector of a file (PSF-4104, PSF-4106).
fn file_sector(call: &mut Call, slot: u32) {
    let file = call.word(slot + slot::FILE);
    let first = call.word(file + file::FRAME);
    let at = call.word(slot + slot::AT);
    let Some(&block) = blocks(call, slot, first).get((at / BLOCK_BYTES) as usize) else {
        // The directory ends the file before its size does.
        return end_job(call, slot, GENERAL, ERROR);
    };
    let wanted = block * BLOCK + at % BLOCK_BYTES / SECTOR;
    let stand_in = (0..BROKEN_COUNT).find(|i| call.word(slot + slot::BROKEN + 4 * i) == wanted);
    let sector = stand_in.map_or(wanted, |i| STAND_INS + i);
    let command = match call.word(slot + slot::JOB) {
        READ_FILE => command::READ,
        _ => command::WRITE,
    };
    let memory = call.word(slot + slot::MEMORY);
    call.begin(slot, command, sector, memory, false);
}

fn entry(slot: u32, frame: u32) -> u32 {
    slot + slot::DIRECTORY + SECTOR * frame
}

/// The blocks of the file whose first one is `frame`, in order.
fn blocks(call: &mut Call, slot: u32, frame: u32) -> Vec<u32> {
    let mut blocks = vec![frame];
    // There can be no more, even if the directory goes in circles.
    while blocks.len() < ENTRIES.len() {
        let last = blocks[blocks.len() - 1];
        let next = call.short(entry(slot, last) + NEXT) + 1;
        if !ENTRIES.contains(&next) {
            break;
        }
        blocks.push(next);
    }
    blocks
}

/// Whether a name fits a pattern (PSF-1810, PSF-1811).
fn fits(pattern: &[u8], name: &[u8]) -> bool {
    let mut name = name.iter();
    for &wanted in pattern {
        match (wanted, name.next()) {
            (b'*', _) | (b'?', None) => return true,
            (b'?', Some(_)) => {}
            (_, found) if found == Some(&wanted) => {}
            _ => return false,
        }
    }
    name.next().is_none()
}

/// The first file from frame `from` on whose first block has `state` and whose name
/// fits.
fn find(call: &mut Call, slot: u32, state: u32, pattern: &[u8], from: u32) -> Option<u32> {
    (from..ENTRIES.end).find(|&frame| {
        let at = entry(slot, frame);
        call.word(at) == state && {
            let name = call.text(at + NAME, LONGEST_NAME as u32);
            fits(pattern, &name)
        }
    })
}

/// What a service comes to: a result, an error, or a stage to go on with once the
/// slot has nothing to do any more.
enum Answer {
    Result(u32),
    Wait(u32),
}

/// Stages: the slot had other work; the directory was read; the job was the last
/// thing to do.
const WAITED: u32 = 1;
const LOADED: u32 = 2;
const ALL_DONE: u32 = 3;

/// A file service on a card: the action in `T0`, its stage in `T1`, and in `A0` the
/// open file or, where there is none, the port. `V0` is 0 with the result in `V1`,
/// below 0 with the error number in `V1`, or the next stage with the slot in `V1`.
pub(super) fn service(call: &mut Call) {
    call.cycles += STEP;
    let action = call.get(T0);
    let port = match action {
        action::OPEN | action::READ | action::WRITE | action::CLOSE => {
            let file = call.get(A0);
            call.word(file + file::PORT)
        }
        _ => call.get(A0),
    };
    let slot = slot_of(port);
    let answer = match slot {
        Some(slot) => serve(call, slot, port, action),
        None => Err(BAD_PORT),
    };
    let (state, value) = match answer {
        Ok(Answer::Result(result)) => (0, result),
        Ok(Answer::Wait(stage)) => (stage, slot.unwrap_or(SLOTS)),
        Err(error) => (u32::MAX, error),
    };
    call.set(V1, value);
    call.end(state);
}

fn serve(call: &mut Call, slot: u32, port: u32, action: u32) -> Result<Answer, u32> {
    let stage = call.get(T1);
    let [file, given, count] = [A0, A1, A2].map(|r| call.get(r));
    let transfer = matches!(action, action::READ | action::WRITE);
    if action == action::CLOSE {
        // A transfer that goes on by itself still needs the file. All services but
        // those of PSF-4206 wait.
        let works = matches!(call.word(slot + slot::JOB), READ_FILE | WRITE_FILE);
        let waits = works && call.word(slot + slot::FILE) == file;
        return Ok(if waits { Answer::Wait(WAITED) } else { Answer::Result(0) });
    }
    if matches!(stage, LOADED | ALL_DONE) {
        let error = call.word(slot + slot::RESULT);
        if error != 0 {
            return Err(error);
        }
    }
    if stage == ALL_DONE {
        return Ok(Answer::Result(match action {
            action::OPEN => 0,
            action::READ | action::WRITE => count,
            _ => 1,
        }));
    }
    // PSF-4201. Own choice: without the service nothing would ever come (PSF-4228).
    if call.word(CARDS_ON) == 0 {
        return Err(GENERAL);
    }
    let waits =
        action != action::LOAD && !(transfer && call.word(file + file::MODE) & DOES_NOT_WAIT != 0);
    if call.busy(slot) {
        // Own choice: PSF-4221 and PSF-4224 leave unknown what a second one does; it
        // fails and the first goes on.
        return if waits { Ok(Answer::Wait(WAITED)) } else { Err(GENERAL) };
    }
    if action == action::FORMAT {
        begin_job(call, slot, FORMAT, port);
        return Ok(Answer::Wait(ALL_DONE));
    }
    if action == action::LOAD {
        begin_job(call, slot, LOAD, port);
        call.put_word(slot + slot::JOB_TELLS, 1);
        // Own choice: PSF-4222 leaves the result unknown; 1 as with _card_read.
        return Ok(Answer::Result(1));
    }
    // Reading the directory of another card is no use to a file of the last one.
    let other_card =
        transfer && call.word(file + file::CARDS_SEEN) != call.word(slot + slot::CARDS_SEEN);
    if other_card {
        return Err(GENERAL);
    }
    if call.word(slot + slot::KNOWN) == 0 || call.port(slot) != port {
        // Own choice: PSF-4224 leaves unknown what read and write with mode bit 15
        // return at once, and PSF-4206 says only that the others wait for the
        // directory. A read or write that does not wait, while the directory is not
        // known, fails with `10h`, the general error of PSF-1817.
        if !waits {
            return Err(GENERAL);
        }
        begin_job(call, slot, LOAD, port);
        return Ok(Answer::Wait(LOADED));
    }

    match action {
        action::OPEN => return open(call, slot, port, file, given, count),
        action::READ | action::WRITE => return transfer_file(call, slot, port, action),
        action::FIRST => {
            let pattern = call.text(given, SEARCH_ROOM - 1);
            for (i, &byte) in pattern.iter().chain(&[0]).enumerate() {
                call.put(SEARCH_PATTERN + i as u32, byte);
            }
            call.put_word(SEARCH_PORT, port);
            call.put_word(SEARCH_NEXT, ENTRIES.start);
            return next_file(call, slot, count);
        }
        action::NEXT => return next_file(call, slot, count),
        _ => {}
    }

    // PSF-4217: undelete looks for a deleted file, the others for a normal one.
    let name = call.text(given, SEARCH_ROOM);
    let undelete = action == action::UNDELETE;
    let state = if undelete { FIRST + DELETED } else { FIRST };
    let frame = find(call, slot, state, &name, ENTRIES.start).ok_or(NOT_FOUND)?;
    let mut changed = 0;
    if action == action::RENAME {
        let new = call.text(count, SEARCH_ROOM);
        if find(call, slot, FIRST, &new, ENTRIES.start).is_some() {
            return Err(EXISTS);
        }
        put_name(call, entry(slot, frame), &new)?;
        call.seal(entry(slot, frame));
        changed = 1 << frame;
    } else {
        // Own choice: PSF-4230 leaves unknown whether the data changes; it does not.
        let blocks = blocks(call, slot, frame);
        // A deleted file whose blocks another one has taken is gone.
        // No fact says what undelete does when another file has taken one of the
        // blocks; it has been asked of the describer. Until it is known: undelete
        // fails with `02h`, not found (PSF-1817), and changes nothing.
        let whole = (1..blocks.len()).all(|i| {
            let last = i + 1 == blocks.len();
            let used = if last { LAST } else { MIDDLE };
            call.word(entry(slot, blocks[i])) == used + DELETED
        });
        if undelete && !whole {
            return Err(NOT_FOUND);
        }
        for block in blocks {
            let at = entry(slot, block);
            let state = call.word(at);
            if undelete {
                call.put_word(at, state - DELETED);
            } else if (FIRST..=LAST).contains(&state) {
                call.put_word(at, state + DELETED);
            }
            call.seal(at);
            changed |= 1 << block;
        }
    }
    call.put_word(slot + slot::CHANGED, changed);
    begin_job(call, slot, STORE, port);
    Ok(Answer::Wait(ALL_DONE))
}

/// Writes a name into an entry. One that is too long for it is refused.
///
/// No fact says what a name over 20 characters does; it has been asked of the
/// describer. Until it is known: refused with `10h`, the general error of
/// PSF-1817, and nothing is written.
fn put_name(call: &mut Call, at: u32, name: &[u8]) -> Result<(), u32> {
    if name.len() > LONGEST_NAME {
        return Err(GENERAL);
    }
    call.fill(at + NAME, LONGEST_NAME as u32 + 1, 0);
    for (i, &byte) in name.iter().enumerate() {
        call.put(at + NAME + i as u32, byte);
    }
    Ok(())
}

/// PSF-1802, PSF-4203, PSF-4227. Own choice: PSF-4229 leaves unknown what new blocks
/// hold; what was there before.
fn open(
    call: &mut Call,
    slot: u32,
    port: u32,
    file: u32,
    name: u32,
    mode: u32,
) -> Result<Answer, u32> {
    let name = call.text(name, SEARCH_ROOM);
    let found = find(call, slot, FIRST, &name, ENTRIES.start);
    let create = mode & CREATE != 0;
    let frame = match found {
        Some(_) if create => return Err(EXISTS),
        Some(frame) => frame,
        None if create => {
            let count = (mode >> 16) as usize;
            let free: Vec<u32> = ENTRIES
                .filter(|&frame| (FREE..=LAST + DELETED).contains(&call.word(entry(slot, frame))))
                .take(count)
                .collect();
            if free.len() < count {
                return Err(NO_ROOM);
            }
            // No fact says what a new file of 0 blocks or a name over 20 characters
            // does; both have been asked of the describer. Until they are known:
            // refused with `10h` (PSF-1817), and the card is not touched.
            if count == 0 || name.len() > LONGEST_NAME {
                return Err(GENERAL);
            }
            let mut changed = 0;
            for (i, &frame) in free.iter().enumerate() {
                let at = entry(slot, frame);
                let next = free.get(i + 1);
                call.fill(at, SECTOR, 0);
                let state = match next {
                    _ if i == 0 => FIRST,
                    Some(_) => MIDDLE,
                    None => LAST,
                };
                call.put_word(at, state);
                call.put_short(at + NEXT, next.map_or(NO_NEXT, |next| next - 1));
                if i == 0 {
                    call.put_word(at + LENGTH, count as u32 * BLOCK_BYTES);
                    put_name(call, at, &name)?;
                }
                call.seal(at);
                changed |= 1 << frame;
            }
            call.put_word(slot + slot::CHANGED, changed);
            begin_job(call, slot, STORE, port);
            free[0]
        }
        None => return Err(NOT_FOUND),
    };
    let length = call.word(entry(slot, frame) + LENGTH);
    let cards_seen = call.word(slot + slot::CARDS_SEEN);
    call.put_word(file + file::FRAME, frame);
    call.put_word(file + file::LENGTH, length);
    call.put_word(file + file::CARDS_SEEN, cards_seen);
    Ok(if create { Answer::Wait(ALL_DONE) } else { Answer::Result(0) })
}

/// PSF-1804, PSF-1805, PSF-1817, PSF-4204, PSF-4206.
///
/// Own choices: PSF-4225 leaves unknown what a length does that is no multiple of
/// 128 or goes past the end; it fails with `16h` and nothing is transferred.
/// PSF-4224 leaves unknown what comes back at once; 0.
fn transfer_file(call: &mut Call, slot: u32, port: u32, action: u32) -> Result<Answer, u32> {
    let [file, memory, count] = [A0, A1, A2].map(|r| call.get(r));
    let [mode, position, length] =
        [file::MODE, file::POSITION, file::LENGTH].map(|field| call.word(file + field));
    let fits = position < length && count <= length - position;
    if position % SECTOR != 0 || count % SECTOR != 0 || !fits {
        return Err(BAD_PLACE);
    }
    if count == 0 {
        return Ok(Answer::Result(0));
    }
    for (field, value) in [
        (slot::FILE, file),
        (slot::MEMORY, memory),
        (slot::AT, position),
        (slot::LEFT, count),
        (slot::TOTAL, count),
    ] {
        call.put_word(slot + field, value);
    }
    let job = if action == action::READ { READ_FILE } else { WRITE_FILE };
    begin_job(call, slot, job, port);
    call.put_word(slot + slot::JOB_TELLS, 1);
    Ok(if mode & DOES_NOT_WAIT != 0 { Answer::Result(0) } else { Answer::Wait(ALL_DONE) })
}

/// The next file of the search, into the entry buffer at `to`, which is also the
/// result (PSF-1810, PSF-1813, PSF-4217). The two unused fields stay as they are.
fn next_file(call: &mut Call, slot: u32, to: u32) -> Result<Answer, u32> {
    let deleted = call.word(FIND_MODE) != 0;
    let pattern = call.text(SEARCH_PATTERN, SEARCH_ROOM);
    let from = call.word(SEARCH_NEXT);
    let state = if deleted { FIRST + DELETED } else { FIRST };
    let frame = find(call, slot, state, &pattern, from).ok_or(NOT_FOUND)?;
    call.put_word(SEARCH_NEXT, frame + 1);
    let at = entry(slot, frame);
    // Own choice: PSF-1813 gives the entry buffer's name 20 bytes ending in zero,
    // while PSF-4104 allows a name of 20 characters on the card, so what a found
    // name of 20 characters gives is not settled; it is cut to 19, so the zero
    // stays inside the field and the attribute after it is not overwritten. This
    // has been asked of the describer.
    let name = call.text(at + NAME, LONGEST_NAME as u32 - 1);
    call.fill(to, LONGEST_NAME as u32, 0);
    for (i, &byte) in name.iter().enumerate() {
        call.put(to.wrapping_add(i as u32), byte);
    }
    let length = call.word(at + LENGTH);
    call.put_word(to.wrapping_add(0x14), if deleted { 0xA0 } else { 0x50 });
    call.put_word(to.wrapping_add(0x18), length);
    call.put_word(to.wrapping_add(0x20), frame * BLOCK);
    Ok(Answer::Result(to))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PSF-1810, PSF-1811.
    #[test]
    fn names_and_patterns() {
        for (pattern, name, fits_it) in [
            ("BE", "BE", true),
            ("BE", "BEX", false),
            ("BEX", "BE", false),
            ("B?", "BE", true),
            ("*", "BE", true),
            ("BE*", "BE", true),
            ("BESLES*", "BESLUS-1", false),
            ("FILE?.DAT", "FILE", true),
            ("FILE?.DAT", "FILE1.DAT", true),
            ("FILE?.DAT", "FILE1.DOT", false),
            ("", "BE", false),
        ] {
            assert_eq!(fits(pattern.as_bytes(), name.as_bytes()), fits_it, "{pattern} {name}");
        }
    }

    /// PSF-4102, PSF-4104 to PSF-4108: every frame of a formatted card is written
    /// once, except those that stand in for broken sectors.
    #[test]
    fn the_frames_of_formatting() {
        let mut frames: Vec<_> = (0..).map_while(formatted_frame).collect();
        assert_eq!((frames[0], frames.last()), (TEST_FRAME, Some(&0)));
        frames.sort_unstable();
        assert_eq!(frames, (0..36).chain(56..64).collect::<Vec<_>>());
    }
}
