//! BIOS: either a user-supplied image or Pipit's own replacement.
//!
//! The replacement is a 16 KB image containing what runs as real code: the
//! exception vectors, a reset stub that jumps to the cartridge, and the interrupt
//! dispatcher that calls the game's handler through the pointer at `0x03007FFC`.
//! One more word is data that games can read back after an interrupt. Every SWI
//! function is implemented in Rust (`swi.rs`) and intercepted by the CPU before the
//! exception is taken, so no Nintendo code is needed.

pub mod swi;

use serde::{Deserialize, Serialize};

pub const BIOS_SIZE: usize = 0x4000;

#[derive(Serialize, Deserialize)]
pub struct Bios {
    /// Not part of save states: a restored state keeps whatever BIOS is loaded.
    #[serde(skip, default = "build_stub")]
    image: Box<[u8; BIOS_SIZE]>,
    /// True when SWI calls are handled in Rust instead of executed from `image`.
    pub hle: bool,
    /// An HLE IntrWait is in progress: the SWI re-executes after each interrupt.
    pub intr_wait_continuing: bool,
}

impl Bios {
    pub fn new(image: Option<Vec<u8>>) -> Self {
        match image {
            Some(data) if data.len() == BIOS_SIZE => {
                let mut image = Box::new([0u8; BIOS_SIZE]);
                image.copy_from_slice(&data);
                Self { image, hle: false, intr_wait_continuing: false }
            }
            _ => Self { image: build_stub(), hle: true, intr_wait_continuing: false },
        }
    }

    /// Moves the BIOS image out of `other` (restoring a save state keeps it).
    pub(crate) fn take_image_from(&mut self, other: &mut Bios) {
        std::mem::swap(&mut self.image, &mut other.image);
    }

    #[inline]
    pub fn read32(&self, addr: u32) -> u32 {
        let off = (addr as usize & (BIOS_SIZE - 1)) & !3;
        u32::from_le_bytes([
            self.image[off],
            self.image[off + 1],
            self.image[off + 2],
            self.image[off + 3],
        ])
    }
}

/// Assembles the replacement BIOS. Each entry is a hand-encoded ARM instruction.
fn build_stub() -> Box<[u8; BIOS_SIZE]> {
    let mut image = Box::new([0u8; BIOS_SIZE]);

    // `b target` from address `at`: offset is in words relative to at+8.
    let branch =
        |at: u32, target: u32| 0xEA00_0000 | (((target.wrapping_sub(at + 8)) >> 2) & 0x00FF_FFFF);

    const RESET: u32 = 0x40;
    const IRQ: u32 = 0x80;
    let vectors: [u32; 8] = [
        branch(0x00, RESET), // reset
        branch(0x04, 0x04),  // undefined instruction: hang
        branch(0x08, 0x08),  // SWI: never reached in HLE mode
        branch(0x0C, 0x0C),  // prefetch abort
        branch(0x10, 0x10),  // data abort
        branch(0x14, 0x14),  // reserved
        branch(0x18, IRQ),   // IRQ
        branch(0x1C, 0x1C),  // FIQ
    ];

    // Reset: the CPU is already set up by `Cpu::reset`; just enter the cartridge.
    let reset: [u32; 2] = [
        0xE3A0_E302, // mov lr, #0x08000000
        0xE12F_FF1E, // bx lr
    ];

    // IRQ dispatcher. Each word is explained below: by what software can observe
    // (pinned by `tests/bios_irq.rs`), by compatibility, or as Pipit's choice. Where
    // the documented behaviour leaves a single form, any BIOS that games work with
    // has the same instruction there.
    //
    // Its address is Pipit's choice, but save states taken inside a handler hold
    // the return address 0x90 and not the BIOS, so nothing here can move any more.
    //
    // - 0x80: the handler is an ordinary ARM routine, free to change r0-r3 and r12
    //   (the ARM procedure call standard), and calling it overwrites lr. Those six
    //   go on the interrupt stack; STM fixes their order, lowest register first.
    // - 0x84: the handler's address is at 0x03007FFC, which work RAM's mirrors
    //   repeat at 0x04000000 - 4 (GBATEK "GBA Memory Map"). That base fits a single
    //   MOV. The handler can see it in r0; no description we know of promises it
    //   that value, so it is kept for compatibility, not because it is documented.
    // - 0x88: the handler returns through lr. PC reads 8 bytes ahead, so copying it
    //   just before the jump gives the address after the jump, 0x90. Pipit's choice
    //   among several equivalent forms: the usual ARMv4 way to call a pointer.
    // - 0x8C: loads the pointer straight into pc, with r0 as its base, so r1-r3 and
    //   r12 still hold the game's values when the handler starts. As with r0, no
    //   description we know of promises that; it is kept for compatibility.
    // - 0x90: undoes 0x80. It has to be one instruction: the return must be the
    //   second word after the jump (next point).
    // - 0x94: the way back from an interrupt in the ARM manual: lr is 4 past the
    //   instruction to resume, and the S bit restores CPSR from SPSR. It is also
    //   what a handler gets when it reads the BIOS. The read protection returns the
    //   last opcode fetched (GBATEK "Reading from BIOS Memory"), and the pipeline is
    //   8 bytes past the jump by then; `gba-tests/bios` expects this very word.
    //
    // The last two words are data, never executed. The return at 0x94 leaves 0x9C as
    // the last word fetched, so that is what reads give until the BIOS runs again;
    // the value is the one `gba-tests/bios` expects. The fetch of 0x9C replaces that
    // of 0x98 before any read can see it: its value is Pipit's choice, zero.
    let irq: [u32; 8] = [
        0xE92D_500F, // stmfd sp!, {r0-r3, r12, lr}
        0xE3A0_0301, // mov r0, #0x04000000
        0xE1A0_E00F, // mov lr, pc
        0xE510_F004, // ldr pc, [r0, #-4]
        0xE8BD_500F, // ldmfd sp!, {r0-r3, r12, lr}
        0xE25E_F004, // subs pc, lr, #4
        0x0000_0000, // never seen
        0xE55E_C002, // what BIOS reads give after an interrupt
    ];

    let mut put = |at: u32, words: &[u32]| {
        for (i, w) in words.iter().enumerate() {
            let off = at as usize + i * 4;
            image[off..off + 4].copy_from_slice(&w.to_le_bytes());
        }
    };
    put(0, &vectors);
    put(RESET, &reset);
    put(IRQ, &irq);
    image
}
