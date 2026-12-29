//! Short ways to write what the program does again and again.

use super::super::asm::{reg::*, Assembler};
use super::ram;

/// What a routine keeps on the stack, for [`Assembler::leave`].
pub(super) struct Frame {
    size: i16,
    first: i16,
    saved: Vec<u32>,
}

/// The room every caller leaves for the first four arguments (PSF-1102).
const ARGUMENTS: i16 = 0x10;

impl Frame {
    /// Where the routine finds its caller's stack.
    pub fn size(&self) -> i16 {
        self.size
    }
}

impl Assembler {
    /// Begins a routine that calls others: keeps the return address and `saved`,
    /// with `extra` bytes for the routine's own use from `10h` on.
    pub(super) fn enter(&mut self, name: &str, saved: &[u32], extra: i16) -> Frame {
        self.label(name);
        let saved: Vec<u32> = [RA].iter().chain(saved).copied().collect();
        let first = ARGUMENTS + extra;
        let size = (first + 4 * saved.len() as i16 + 7) & !7;
        self.addiu(SP, SP, -size);
        for (i, &register) in saved.iter().enumerate() {
            self.sw(register, first + 4 * i as i16, SP);
        }
        Frame { size, first, saved }
    }

    /// Ends it. The result is in `V0` already.
    pub(super) fn leave(&mut self, frame: &Frame) {
        for (i, &register) in frame.saved.iter().enumerate() {
            self.lw(register, frame.first + 4 * i as i16, SP);
        }
        self.nop();
        self.jr(RA);
        self.addiu(SP, SP, frame.size);
    }

    /// Returns, with nothing behind the jump.
    pub(super) fn ret(&mut self) {
        self.jr(RA);
        self.nop();
    }

    /// Returns with this result.
    pub(super) fn ret_with(&mut self, result: u32) {
        self.li(V0, result);
        self.ret();
    }

    /// Calls a label.
    pub(super) fn call(&mut self, label: &str) {
        self.jal(label);
        self.nop();
    }

    /// Goes on at a label.
    pub(super) fn go(&mut self, label: &str) {
        self.j(label);
        self.nop();
    }

    /// Goes to a label if a register is 0.
    pub(super) fn if_zero(&mut self, register: u32, label: &str) {
        self.beq(register, ZERO, label);
        self.nop();
    }

    /// Goes to a label if a register is not 0.
    pub(super) fn unless_zero(&mut self, register: u32, label: &str) {
        self.bne(register, ZERO, label);
        self.nop();
    }

    /// Loads a word that the very next instruction may use.
    pub(super) fn get(&mut self, register: u32, offset: i16, base: u32) {
        self.lw(register, offset, base);
        self.nop();
    }

    /// Reads one of the BIOS's own words.
    pub(super) fn var(&mut self, register: u32, at: u32) {
        self.lui(register, ram::UPPER);
        self.get(register, ram::lower(at), register);
    }

    /// Writes one, by way of `AT`.
    pub(super) fn set_var(&mut self, register: u32, at: u32) {
        self.lui(AT, ram::UPPER);
        self.sw(register, ram::lower(at), AT);
    }

    /// A service that Rust does, `part`, a piece at a time. The part finds 0 in
    /// `T9` the first time, may keep what it likes in `T0` to `T7` and `T9`, and
    /// leaves something other than 0 in `T8` as long as it has more to do.
    pub(super) fn service(&mut self, name: &str, part: u32) {
        let more = format!("{name}, more");
        self.label(name);
        self.li(T9, 0);
        self.label(&more);
        self.seam(part);
        self.unless_zero(T8, &more);
        self.ret();
    }
}
