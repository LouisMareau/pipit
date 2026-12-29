//! A small assembler for the program in the ROM. Encodings are the MIPS I ones
//! (IDT's instruction reference, table 3.2).
//!
//! It writes exactly what is asked for, so the delays of the processor are the
//! caller's: the instruction behind a branch or jump always runs, and a loaded
//! value can be used only from the second instruction after the load. It refuses
//! a branch, a jump or a call through the seam behind a branch.

// Whole groups of instructions are here, used or not.
#![allow(dead_code)]

use std::collections::HashMap;

/// The registers by their usual names.
pub(super) mod reg {
    #![allow(dead_code)]
    pub const ZERO: u32 = 0;
    pub const AT: u32 = 1;
    pub const V0: u32 = 2;
    pub const V1: u32 = 3;
    pub const A0: u32 = 4;
    pub const A1: u32 = 5;
    pub const A2: u32 = 6;
    pub const A3: u32 = 7;
    pub const T0: u32 = 8;
    pub const T1: u32 = 9;
    pub const T2: u32 = 10;
    pub const T3: u32 = 11;
    pub const T4: u32 = 12;
    pub const T5: u32 = 13;
    pub const T6: u32 = 14;
    pub const T7: u32 = 15;
    pub const S0: u32 = 16;
    pub const S1: u32 = 17;
    pub const S2: u32 = 18;
    pub const S3: u32 = 19;
    pub const S4: u32 = 20;
    pub const S5: u32 = 21;
    pub const S6: u32 = 22;
    pub const S7: u32 = 23;
    pub const T8: u32 = 24;
    pub const T9: u32 = 25;
    pub const K0: u32 = 26;
    pub const K1: u32 = 27;
    pub const GP: u32 = 28;
    pub const SP: u32 = 29;
    pub const FP: u32 = 30;
    pub const RA: u32 = 31;
}

/// How a label's address goes into an instruction.
#[derive(Clone, Copy)]
enum Fix {
    /// The distance from the instruction after it, in words.
    Branch,
    /// The address in words, inside the same 256 MB.
    Jump,
    /// The halves of the address, in this instruction and the next.
    Address,
    /// The address as data.
    Word,
}

pub(super) struct Assembler {
    /// The address of the first word.
    base: u32,
    words: Vec<u32>,
    labels: HashMap<String, u32>,
    fixes: Vec<(usize, Fix, String)>,
    /// The index of the word behind the last branch or jump.
    slot: Option<usize>,
}

/// Instructions with three registers: result, first and second operand.
macro_rules! three_registers {
    ($($name:ident $function:literal)*) => {
        $(pub fn $name(&mut self, rd: u32, rs: u32, rt: u32) {
            self.special($function, rs, rt, rd, 0);
        })*
    };
}

/// Instructions with a result, an operand and a number of 16 bits, signed or not.
macro_rules! immediates {
    ($($name:ident $opcode:literal $number:ty;)*) => {
        $(pub fn $name(&mut self, rt: u32, rs: u32, number: $number) {
            self.immediate($opcode, rs, rt, number as u16);
        })*
    };
}

/// Loads and stores: the register, and `offset` from the address in `base`.
macro_rules! memory {
    ($($name:ident $opcode:literal)*) => {
        $(pub fn $name(&mut self, rt: u32, offset: i16, base: u32) {
            self.immediate($opcode, base, rt, offset as u16);
        })*
    };
}

/// Shifts by a fixed number of bits.
macro_rules! shifts {
    ($($name:ident $function:literal)*) => {
        $(pub fn $name(&mut self, rd: u32, rt: u32, bits: u32) {
            assert!(bits < 32, "a shift by {bits}");
            self.special($function, 0, rt, rd, bits);
        })*
    };
}

impl Assembler {
    /// Code that runs at `base`.
    pub fn new(base: u32) -> Self {
        let (labels, fixes) = (HashMap::new(), Vec::new());
        Self { base, words: Vec::new(), labels, fixes, slot: None }
    }

    /// The address of the next word.
    pub fn here(&self) -> u32 {
        self.base + 4 * self.words.len() as u32
    }

    /// Names the next word. A label can be used before it is placed.
    pub fn label(&mut self, name: &str) {
        let before = self.labels.insert(name.into(), self.here());
        assert!(before.is_none(), "label {name} is there twice");
    }

    /// Fills up with zeros to `address`.
    pub fn skip_to(&mut self, address: u32) {
        let used = self.here();
        assert!(address >= used && address & 3 == 0, "{address:08X}h, and {used:08X}h is reached");
        self.words.resize(((address - self.base) / 4) as usize, 0);
    }

    /// Any instruction or number.
    pub fn word(&mut self, word: u32) {
        self.words.push(word);
    }

    /// The address of a label, as data.
    pub fn address_of(&mut self, label: &str) {
        self.fix(Fix::Word, label);
        self.word(0);
    }

    /// Text or other bytes, filled up with zeros to a whole word.
    pub fn bytes(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(4) {
            let mut word = [0; 4];
            word[..chunk.len()].copy_from_slice(chunk);
            self.word(u32::from_le_bytes(word));
        }
    }

    /// The finished words. Every label used must have been placed.
    pub fn finish(mut self) -> Vec<u32> {
        for (at, fix, label) in &self.fixes {
            let target = *self.labels.get(label).unwrap_or_else(|| panic!("no label {label}"));
            let next = self.base + 4 * (*at as u32 + 1);
            match fix {
                Fix::Branch => {
                    let distance = target.wrapping_sub(next) as i32 / 4;
                    let distance = i16::try_from(distance)
                        .unwrap_or_else(|_| panic!("{label} is too far for a branch"));
                    self.words[*at] |= u32::from(distance as u16);
                }
                Fix::Jump => {
                    assert!(target >> 28 == next >> 28, "{label} is too far for a jump");
                    self.words[*at] |= target >> 2 & 0x03FF_FFFF;
                }
                Fix::Address => {
                    self.words[*at] |= target >> 16;
                    self.words[at + 1] |= target & 0xFFFF;
                }
                Fix::Word => self.words[*at] = target,
            }
        }
        self.words
    }

    fn fix(&mut self, fix: Fix, label: &str) {
        self.fixes.push((self.words.len(), fix, label.into()));
    }

    fn special(&mut self, function: u32, rs: u32, rt: u32, rd: u32, shift: u32) {
        self.word(rs << 21 | rt << 16 | rd << 11 | shift << 6 | function);
    }

    fn immediate(&mut self, opcode: u32, rs: u32, rt: u32, number: u16) {
        self.word(opcode << 26 | rs << 21 | rt << 16 | u32::from(number));
    }

    fn not_behind_a_branch(&self) {
        let behind = self.slot == Some(self.words.len());
        assert!(!behind, "{:08X}h is behind a branch", self.here());
    }

    /// The next word is a branch or jump, and the one after it its delay slot.
    fn leaves(&mut self) {
        self.not_behind_a_branch();
        self.slot = Some(self.words.len() + 1);
    }

    fn branch(&mut self, opcode: u32, rs: u32, rt: u32, label: &str) {
        self.leaves();
        self.fix(Fix::Branch, label);
        self.immediate(opcode, rs, rt, 0);
    }

    immediates! {
        addiu 0x09 i16;
        slti 0x0A i16;
        // The number is extended with its sign, then compared without one.
        sltiu 0x0B i16;
        andi 0x0C u16;
        ori 0x0D u16;
        xori 0x0E u16;
    }

    memory! {
        lb 0x20 lh 0x21 lwl 0x22 lw 0x23 lbu 0x24 lhu 0x25 lwr 0x26
        sb 0x28 sh 0x29 swl 0x2A sw 0x2B swr 0x2E
    }

    three_registers! {
        addu 0x21 subu 0x23 and 0x24 or 0x25 xor 0x26 nor 0x27 slt 0x2A sltu 0x2B
    }

    shifts! { sll 0x00 srl 0x02 sra 0x03 }

    /// Shifts of `rt` by the low five bits of `rs`.
    pub fn sllv(&mut self, rd: u32, rt: u32, rs: u32) {
        self.special(0x04, rs, rt, rd, 0);
    }
    pub fn srlv(&mut self, rd: u32, rt: u32, rs: u32) {
        self.special(0x06, rs, rt, rd, 0);
    }
    pub fn srav(&mut self, rd: u32, rt: u32, rs: u32) {
        self.special(0x07, rs, rt, rd, 0);
    }

    pub fn nop(&mut self) {
        self.word(0);
    }

    pub fn mov(&mut self, rd: u32, rs: u32) {
        self.addu(rd, rs, reg::ZERO);
    }

    pub fn lui(&mut self, rt: u32, upper: u16) {
        self.immediate(0x0F, 0, rt, upper);
    }

    /// Any number of 32 bits, in one instruction or two.
    pub fn li(&mut self, rt: u32, number: u32) {
        if let Ok(small) = i16::try_from(number as i32) {
            self.addiu(rt, reg::ZERO, small);
            return;
        }
        self.lui(rt, (number >> 16) as u16);
        if number & 0xFFFF != 0 {
            self.ori(rt, rt, number as u16);
        }
    }

    /// The address of a label, always in two instructions.
    pub fn la(&mut self, rt: u32, label: &str) {
        self.fix(Fix::Address, label);
        self.lui(rt, 0);
        self.ori(rt, rt, 0);
    }

    pub fn mult(&mut self, rs: u32, rt: u32) {
        self.special(0x18, rs, rt, 0, 0);
    }
    pub fn multu(&mut self, rs: u32, rt: u32) {
        self.special(0x19, rs, rt, 0, 0);
    }
    pub fn div(&mut self, rs: u32, rt: u32) {
        self.special(0x1A, rs, rt, 0, 0);
    }
    pub fn divu(&mut self, rs: u32, rt: u32) {
        self.special(0x1B, rs, rt, 0, 0);
    }
    pub fn mfhi(&mut self, rd: u32) {
        self.special(0x10, 0, 0, rd, 0);
    }
    pub fn mthi(&mut self, rs: u32) {
        self.special(0x11, rs, 0, 0, 0);
    }
    pub fn mflo(&mut self, rd: u32) {
        self.special(0x12, 0, 0, rd, 0);
    }
    pub fn mtlo(&mut self, rs: u32) {
        self.special(0x13, rs, 0, 0, 0);
    }

    pub fn beq(&mut self, rs: u32, rt: u32, label: &str) {
        self.branch(0x04, rs, rt, label);
    }
    pub fn bne(&mut self, rs: u32, rt: u32, label: &str) {
        self.branch(0x05, rs, rt, label);
    }
    pub fn blez(&mut self, rs: u32, label: &str) {
        self.branch(0x06, rs, 0, label);
    }
    pub fn bgtz(&mut self, rs: u32, label: &str) {
        self.branch(0x07, rs, 0, label);
    }
    pub fn bltz(&mut self, rs: u32, label: &str) {
        self.branch(0x01, rs, 0, label);
    }
    pub fn bgez(&mut self, rs: u32, label: &str) {
        self.branch(0x01, rs, 1, label);
    }

    pub fn j(&mut self, label: &str) {
        self.leaves();
        self.fix(Fix::Jump, label);
        self.word(0x02 << 26);
    }
    pub fn jal(&mut self, label: &str) {
        self.leaves();
        self.fix(Fix::Jump, label);
        self.word(0x03 << 26);
    }
    pub fn jr(&mut self, rs: u32) {
        self.leaves();
        self.special(0x08, rs, 0, 0, 0);
    }
    /// Jumps to the address in `rs` and leaves the one to come back to in `rd`.
    pub fn jalr(&mut self, rd: u32, rs: u32) {
        self.leaves();
        self.special(0x09, rs, 0, rd, 0);
    }

    /// Reads register `register` of the system coprocessor, with a load's delay.
    pub fn mfc0(&mut self, rt: u32, register: u32) {
        self.word(0x10 << 26 | rt << 16 | register << 11);
    }
    pub fn mtc0(&mut self, rt: u32, register: u32) {
        self.word(0x10 << 26 | 4 << 21 | rt << 16 | register << 11);
    }
    pub fn syscall(&mut self) {
        self.special(0x0C, 0, 0, 0, 0);
    }
    pub fn rfe(&mut self) {
        self.word(0x10 << 26 | 1 << 25 | 0x10);
    }

    /// Calls a service in Rust: `host.rs` or `parts.rs`.
    pub fn seam(&mut self, service: u32) {
        self.not_behind_a_branch();
        assert!(service < super::SERVICES);
        self.word(super::seam(service));
    }
}

#[cfg(test)]
mod tests {
    use super::{reg::*, *};

    /// Known words, worked out by hand from the encoding table.
    #[test]
    fn encodings() {
        let mut a = Assembler::new(0);
        a.addiu(SP, SP, -24);
        a.lw(T0, 4, A0);
        a.sw(RA, 20, SP);
        a.addu(V0, A0, A1);
        a.sll(T0, T1, 2);
        a.sllv(T0, T1, T2);
        a.jr(RA);
        a.nop();
        a.jalr(RA, T0);
        a.mfc0(K0, 14);
        a.mtc0(T0, 12);
        a.rfe();
        a.divu(A0, A1);
        a.mflo(V0);
        let expected = [
            0x27BD_FFE8,
            0x8C88_0004,
            0xAFBF_0014,
            0x0085_1021,
            0x0009_4080,
            0x0149_4004,
            0x03E0_0008,
            0,
            0x0100_F809,
            0x401A_7000,
            0x4088_6000,
            0x4200_0010,
            0x0085_001B,
            0x0000_1012,
        ];
        assert_eq!(a.finish(), expected);
    }

    #[test]
    fn numbers_take_as_few_instructions_as_they_can() {
        let mut a = Assembler::new(0);
        for number in [0, 0xFFFF_FFFF, 0x8000, 0x8001_0000, 0x1234_5678] {
            a.li(T0, number);
        }
        let expected = [
            0x2408_0000,
            0x2408_FFFF,
            0x3C08_0000,
            0x3508_8000,
            0x3C08_8001,
            0x3C08_1234,
            0x3508_5678,
        ];
        assert_eq!(a.finish(), expected);
    }

    #[test]
    fn labels_forwards_and_backwards() {
        let mut a = Assembler::new(0xBFC0_0000);
        a.label("start");
        a.beq(ZERO, ZERO, "end");
        a.nop();
        a.bgez(T0, "start");
        a.nop();
        a.jal("end");
        a.la(T0, "end");
        a.address_of("start");
        a.bytes(b"Hello");
        a.skip_to(0xBFC0_0030);
        a.label("end");
        let expected = [
            0x1000_000B,
            0,
            0x0501_FFFD,
            0,
            0x0FF0_000C,
            0x3C08_BFC0,
            0x3508_0030,
            0xBFC0_0000,
            u32::from_le_bytes(*b"Hell"),
            u32::from(b'o'),
            0,
            0,
        ];
        assert_eq!(a.finish(), expected);
    }

    #[test]
    #[should_panic(expected = "behind a branch")]
    fn no_seam_behind_a_branch() {
        let mut a = Assembler::new(0);
        a.jr(RA);
        a.seam(0);
    }

    #[test]
    #[should_panic(expected = "no label")]
    fn a_label_must_be_placed() {
        let mut a = Assembler::new(0);
        a.j("nowhere");
        a.finish();
    }
}
