//! The loader for console programs, files that start with `PS-X EXE`: a header
//! of 2,048 bytes, then the code and data (psx-spx).

use crate::memory::{Bus, RAM_SIZE, RAM_WINDOW, ROM_SIZE};
use pipit_mips::Cpu;
use std::fmt;
use std::ops::Range;

/// How a program file starts.
pub const MARKER: &[u8; 8] = b"PS-X EXE";
const HEADER: usize = 0x800;
/// The part of the header a BIOS hands out (PSF-1851).
const FIELDS: Range<usize> = 0x10..0x4C;

/// The stack when the header names none (psx-spx).
const DEFAULT_STACK: u32 = 0x801F_FFF0;
/// The status register a program finds: interrupts on with the controller's line
/// allowed, and coprocessor 2 on (nugget `cop0-sr`).
const START_SR: u32 = 0x4000_0401;

/// Why a console cannot be made of these files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExeError {
    NotAProgram,
    /// It should have this many bytes.
    TooShort {
        expected: u64,
        found: u64,
    },
    /// The entry point is not a multiple of 4.
    BadEntry(u32),
    /// The area to load or to clear is not inside RAM.
    OutsideRam {
        what: &'static str,
        address: u32,
        size: u32,
    },
    /// The player's BIOS file has this many bytes and not [`ROM_SIZE`].
    NotABios {
        found: usize,
    },
}

impl fmt::Display for ExeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAProgram => write!(f, "not a PlayStation program (no PS-X EXE at the start)"),
            Self::TooShort { expected, found } => {
                write!(f, "the file is cut short: {found} bytes of {expected}")
            }
            Self::BadEntry(entry) => {
                write!(f, "the entry point {entry:08X}h is not a multiple of 4")
            }
            Self::OutsideRam { what, address, size } => {
                write!(f, "the area to {what} is outside RAM: {size:X}h bytes at {address:08X}h")
            }
            Self::NotABios { found } => {
                write!(f, "not a PlayStation BIOS: {found} bytes and not {ROM_SIZE}")
            }
        }
    }
}

impl std::error::Error for ExeError {}

fn word(file: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([0, 1, 2, 3].map(|i| file[at + i]))
}

/// Where `size` bytes at `address` are in RAM, if all of them are.
fn in_ram(what: &'static str, address: u32, size: u32) -> Result<usize, ExeError> {
    let at = u64::from(address & 0x1FFF_FFFF);
    if matches!(address >> 29, 0 | 4 | 5) && at + u64::from(size) <= RAM_SIZE as u64 {
        Ok(at as usize)
    } else {
        Err(ExeError::OutsideRam { what, address, size })
    }
}

/// Where programs begin (PSF-1017). Below it is the BIOS's own memory.
const PROGRAMS: u32 = 0x0001_0000;

/// Whether code at `address` is in RAM where programs begin.
pub(crate) fn is_program_memory(address: u32) -> bool {
    let physical = address & 0x1FFF_FFFF;
    matches!(address >> 29, 0 | 4 | 5)
        && physical < RAM_WINDOW
        && physical % RAM_SIZE as u32 >= PROGRAMS
}

/// A program file that can run: its header holds together and nothing is missing.
pub(crate) struct Program {
    /// The header and all that is loaded.
    file: Vec<u8>,
    /// Where in RAM the program goes, and what is to be cleared.
    to: usize,
    clear: Range<usize>,
}

impl Program {
    pub(crate) fn read(file: &[u8]) -> Result<Self, ExeError> {
        if !file.starts_with(MARKER) {
            return Err(ExeError::NotAProgram);
        }
        let too_short = |expected| ExeError::TooShort { expected, found: file.len() as u64 };
        if file.len() < HEADER {
            return Err(too_short(HEADER as u64));
        }
        let word = |at| word(file, at);
        let (entry, address, size) = (word(0x10), word(0x18), word(0x1C));
        if entry & 3 != 0 {
            return Err(ExeError::BadEntry(entry));
        }
        let to = in_ram("load", address, size)?;
        // With a size of 0 there is nothing to clear, and the address means nothing.
        let clear = match word(0x2C) {
            0 => 0..0,
            size => {
                let from = in_ram("clear", word(0x28), size)?;
                from..from + size as usize
            }
        };
        let end = HEADER + size as usize;
        let file = file.get(..end).ok_or(too_short(end as u64))?.to_vec();
        Ok(Self { file, to, clear })
    }

    fn copy(&self, bus: &mut Bus) {
        for (i, byte) in self.file[HEADER..].iter().enumerate() {
            bus.write_ram(self.to + i, 1, u32::from(*byte));
        }
    }

    /// For the BIOS: puts the program in memory and the header fields it needs at
    /// `buffer`. Returns whether that is in RAM, and otherwise changes nothing.
    pub(crate) fn load(&self, bus: &mut Bus, buffer: u32) -> bool {
        let fields = &self.file[FIELDS];
        let Ok(at) = in_ram("load", buffer, fields.len() as u32) else {
            return false;
        };
        self.copy(bus);
        for (i, byte) in fields.iter().enumerate() {
            bus.write_ram(at + i, 1, u32::from(*byte));
        }
        true
    }

    /// Without Pipit's BIOS: puts the program in memory and sets the processor to
    /// its start. Where it returns to is left as it is.
    pub(crate) fn start(&self, cpu: &mut Cpu, bus: &mut Bus) {
        self.copy(bus);
        for at in self.clear.clone() {
            bus.write_ram(at, 1, 0);
        }
        let word = |at| word(&self.file, at);
        let stack = match (word(0x30), word(0x34)) {
            (0, 0) => DEFAULT_STACK,
            (base, offset) => base.wrapping_add(offset),
        };
        // Nothing that ran before may reach into the program.
        cpu.load_reg = 0;
        cpu.icache.invalidate();
        cpu.sr = START_SR;
        // The two arguments a program gets (psx-spx).
        cpu.gpr[4] = 1;
        cpu.gpr[5] = 0;
        cpu.gpr[28] = word(0x14);
        cpu.gpr[29] = stack;
        cpu.gpr[30] = stack;
        cpu.jump(word(0x10));
    }
}
