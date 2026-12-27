//! The loader for console programs, files that start with `PS-X EXE`: a header
//! of 2,048 bytes, then the code and data (psx-spx).

use crate::memory::RAM_SIZE;
use crate::{standin, Machine};
use std::fmt;

/// How a program file starts.
pub const MARKER: &[u8; 8] = b"PS-X EXE";
const HEADER: usize = 0x800;

/// The stack when the header names none (psx-spx).
const DEFAULT_STACK: u32 = 0x801F_FFF0;
/// The status register a program finds: interrupts on with the controller's line
/// allowed, and coprocessor 2 on (nugget `cop0-sr`).
const START_SR: u32 = 0x4000_0401;

/// Why a file is not a program that can run.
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
        }
    }
}

impl std::error::Error for ExeError {}

/// Where `size` bytes at `address` are in RAM, if all of them are.
fn in_ram(what: &'static str, address: u32, size: u32) -> Result<usize, ExeError> {
    let at = u64::from(address & 0x1FFF_FFFF);
    if matches!(address >> 29, 0 | 4 | 5) && at + u64::from(size) <= RAM_SIZE as u64 {
        Ok(at as usize)
    } else {
        Err(ExeError::OutsideRam { what, address, size })
    }
}

/// Puts the program in memory and sets the processor to its start. Changes
/// nothing when it refuses the file.
pub(crate) fn load(file: &[u8], machine: &mut Machine) -> Result<(), ExeError> {
    if !file.starts_with(MARKER) {
        return Err(ExeError::NotAProgram);
    }
    let too_short = |expected| ExeError::TooShort { expected, found: file.len() as u64 };
    let (header, data) = file.split_at_checked(HEADER).ok_or(too_short(HEADER as u64))?;
    let word = |at: usize| u32::from_le_bytes([0, 1, 2, 3].map(|i| header[at + i]));

    let (entry, global, address, size) = (word(0x10), word(0x14), word(0x18), word(0x1C));
    let (clear_address, clear_size) = (word(0x28), word(0x2C));
    let stack = match (word(0x30), word(0x34)) {
        (0, 0) => DEFAULT_STACK,
        (base, offset) => base.wrapping_add(offset),
    };
    if entry & 3 != 0 {
        return Err(ExeError::BadEntry(entry));
    }
    let to = in_ram("load", address, size)?;
    // With a size of 0 there is nothing to clear, and the address means nothing.
    let clear = match clear_size {
        0 => 0..0,
        size => {
            let from = in_ram("clear", clear_address, size)?;
            from..from + size as usize
        }
    };
    let data = data.get(..size as usize).ok_or(too_short(HEADER as u64 + u64::from(size)))?;

    for (i, byte) in data.iter().enumerate() {
        machine.bus.write_ram(to + i, 1, u32::from(*byte));
    }
    for at in clear {
        machine.bus.write_ram(at, 1, 0);
    }
    let cpu = &mut machine.cpu;
    cpu.sr = START_SR;
    // The two arguments a program gets (psx-spx).
    cpu.gpr[4] = 1;
    cpu.gpr[5] = 0;
    cpu.gpr[28] = global;
    cpu.gpr[29] = stack;
    cpu.gpr[30] = stack;
    cpu.gpr[31] = standin::RETURNED;
    cpu.jump(entry);
    Ok(())
}
