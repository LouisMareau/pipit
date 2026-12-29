//! The slow parts of the BIOS, in Rust: work on memory and text, byte by byte,
//! and what a memory card says and holds.
//! The rules for them are in `docs/ps1-bios/building.md`. All they remember is in
//! the console's memory and registers, and a long job is done in pieces: a part
//! leaves something other than 0 in `T8` to be called again, and finds 0 in `T9`
//! when a job begins.

mod bytes;
mod cards;
mod devices;
mod format;
mod heap;
mod numbers;
mod strings;

pub(super) use format::NO_MORE;
pub(super) use numbers::{ATOB, ATOI, STRTOL, STRTOUL};

use super::asm::reg::*;
use super::MOST_CYCLES;
use crate::memory::Bus;
use pipit_mips::{Bus as _, Cpu};

/// Only for the tests of the seam.
#[cfg(test)]
pub(super) const TEST: u32 = super::SERVICES - 1;

/// Gives the parts their numbers, from `FIRST_PART` on.
macro_rules! parts {
    ($($number:literal $name:ident $part:path;)*) => {
        $(pub(super) const $name: u32 = $number;)*
        $(const _: () = assert!($name >= super::FIRST_PART);)*

        fn find(service: u32) -> Option<fn(&mut Call)> {
            Some(match service {
                $($name => $part,)*
                _ => return None,
            })
        }
    };
}

parts! {
    0x10 COPY bytes::copy;
    0x11 COPY_SWAPPED bytes::copy_swapped;
    0x12 FILL bytes::fill;
    0x13 MOVE bytes::move_faulty;
    0x14 COMPARE bytes::compare_faulty;
    0x15 FIND bytes::find;
    0x16 SWAP bytes::swap;
    0x20 LENGTH strings::length;
    0x21 APPEND strings::append;
    0x22 APPEND_LIMITED strings::append_limited;
    0x23 COMPARE_TEXT strings::compare;
    0x24 COMPARE_LIMITED strings::compare_limited;
    0x25 COPY_TEXT strings::copy;
    0x26 COPY_LIMITED strings::copy_limited;
    0x27 FIND_FIRST strings::find_first;
    0x28 FIND_LAST strings::find_last;
    0x29 FIND_LISTED strings::find_listed;
    0x2A UNTIL_LISTED strings::until_listed;
    0x2B WHILE_LISTED strings::while_listed;
    0x2C NEXT_TOKEN strings::next_token;
    0x2D FIND_PART strings::find_part;
    0x30 DIGIT numbers::digit;
    0x31 UPPER_CASE numbers::upper_case;
    0x32 LOWER_CASE numbers::lower_case;
    0x33 READ_NUMBER numbers::read;
    0x38 ALLOCATE heap::allocate;
    0x39 RELEASE heap::release;
    0x40 NEXT_CHARACTER format::next_character;
    0x48 FIND_DEVICE devices::find;
    0x49 NAME_DEVICE devices::named;
    0x50 EMPTY_CACHE empty_cache;
    0x58 CARD_START cards::start;
    0x59 CARD_BYTE cards::byte;
    0x5A CARD_OVER cards::over;
    0x5B CARD_STOP cards::stop;
    0x5C CARD_SERVICE cards::service;
}

/// Runs part `service`, from `FIRST_PART` on, and returns the cycles it takes, or
/// `None` if there is no such part.
pub(super) fn run(service: u32, cpu: &mut Cpu, bus: &mut Bus) -> Option<u64> {
    #[cfg(test)]
    if service == TEST {
        return Some(100);
    }
    let part = find(service)?;
    let mut call = Call { cpu, bus, cycles: 0, failed: false };
    call.set(T8, 0);
    part(&mut call);
    let Call { cycles, failed, .. } = call;
    if failed {
        // The processor raises it in front of the next instruction, as for a load
        // or store of its own.
        cpu.gpr[T8 as usize] = 0;
        cpu.bus_error = 1;
    }
    Some(cycles.min(MOST_CYCLES))
}

/// A part stops for a while when it has taken this many cycles. No step takes as
/// many again.
const PIECE: u64 = MOST_CYCLES / 2;
/// What a byte costs where no fact says it. **A choice:** a loop of a few
/// instructions with a load from RAM.
const BYTE: u64 = 20;

/// A part at work.
struct Call<'a> {
    cpu: &'a mut Cpu,
    bus: &'a mut Bus,
    cycles: u64,
    /// It came to an address where there is nothing.
    failed: bool,
}

impl Call<'_> {
    fn get(&self, register: u32) -> u32 {
        self.cpu.gpr[register as usize]
    }

    fn set(&mut self, register: u32, value: u32) {
        self.cpu.gpr[register as usize] = value;
    }

    fn step(&mut self, register: u32) {
        self.set(register, self.get(register).wrapping_add(1));
    }

    /// Whether this is the first call for a job. The next is not.
    fn begins(&mut self) -> bool {
        self.get(T9) == 0 && {
            self.set(T9, 1);
            true
        }
    }

    /// Whether there is time for a further step. If not, the program calls again.
    fn goes_on(&mut self) -> bool {
        if self.failed {
            return false;
        }
        let time = self.cycles < PIECE;
        self.set(T8, u32::from(!time));
        time
    }

    /// Ends the job with this result.
    fn end(&mut self, result: u32) {
        self.set(V0, result);
        self.set(T8, 0);
    }

    /// Reads without taking time. 0 where nothing is.
    fn peek(&mut self, address: u32) -> u8 {
        let mut clock = self.cpu.clock;
        match self.bus.read(&mut clock, address, 1) {
            Ok(value) => value as u8,
            Err(_) => {
                self.failed = true;
                0
            }
        }
    }

    fn byte(&mut self, address: u32) -> u8 {
        self.cycles += BYTE;
        self.peek(address)
    }

    fn put(&mut self, address: u32, value: u8) {
        let mut clock = self.cpu.clock;
        let written = self.bus.write(&mut clock, address, 1, u32::from(value));
        self.failed |= written.is_err();
    }

    fn word(&mut self, address: u32) -> u32 {
        u32::from_le_bytes([0, 1, 2, 3].map(|i| self.peek(address.wrapping_add(i))))
    }

    fn put_word(&mut self, address: u32, value: u32) {
        for (i, byte) in value.to_le_bytes().into_iter().enumerate() {
            self.put(address.wrapping_add(i as u32), byte);
        }
    }
}

/// Makes the processor read its instructions from memory again (PSF-1857). It is
/// one step, so no interrupt can come in between.
fn empty_cache(call: &mut Call) {
    call.cpu.icache.invalidate();
    // A choice: a store for each of the 256 lines.
    call.cycles = 256;
}
