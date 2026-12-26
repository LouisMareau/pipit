//! What a game can observe of the replacement BIOS's interrupt routine: the state
//! its handler is entered in, the way back, the protected reads and the time taken.
//!
//! No ROM file is needed. The cartridge is assembled here: a loop to interrupt and
//! a handler that changes everything it is allowed to change.

use pipit_arm::{mode, FLAG_C, FLAG_I, FLAG_N, FLAG_T, FLAG_V};
use pipit_gba::irq::Interrupt;
use pipit_gba::Gba;

const IE: u32 = 0x0400_0200;
const IME: u32 = 0x0400_0208;
/// Where the game leaves the address of its handler.
const HANDLER_POINTER: u32 = 0x0300_7FFC;

const ARM_LOOP: u32 = 0x0800_00C0;
const HANDLER: u32 = 0x0800_0100;
const THUMB_LOOP: u32 = 0x0800_0140;
/// The handler stores what it reads from the protected BIOS here.
const READ_IN_HANDLER: u32 = 0x0200_0000;

/// The interrupt stack pointer while the handler runs: six words below 03007FA0h.
const HANDLER_SP: u32 = 0x0300_7F88;

/// Where the handler returns to. Save states taken inside a handler hold this
/// address but not the BIOS, so it can never move.
const RETURN_ADDRESS: u32 = 0x90;

/// Refilling the pipeline from the Game Pak takes two opcodes. At the power-on wait
/// states, with its prefetch buffer off, Pipit charges 5 cycles for every halfword.
const REFILL_ARM: u64 = 4 * 5;
const REFILL_THUMB: u64 = 2 * 5;

const FLAGS: u32 = FLAG_N | FLAG_C | FLAG_V;

fn cartridge() -> Vec<u8> {
    let mut rom = vec![0u8; 0x400];
    let mut put = |addr: u32, words: &[u32]| {
        for (i, w) in words.iter().enumerate() {
            let at = (addr - 0x0800_0000) as usize + i * 4;
            rom[at..at + 4].copy_from_slice(&w.to_le_bytes());
        }
    };
    // Both loops read address 0 (r4) into r5, over and over.
    let arm_loop = [
        0xE594_5000, // ldr r5, [r4]
        0xEAFF_FFFD, // b ARM_LOOP
    ];
    let thumb_loop = [0xE7FD_6825]; // ldr r5, [r4]; b THUMB_LOOP
    let handler = [
        0xE3A0_0000, // mov r0, #0
        0xE590_1000, // ldr r1, [r0]
        0xE3A0_2402, // mov r2, #0x02000000
        0xE582_1000, // str r1, [r2]
        0xE3A0_3301, // mov r3, #0x04000000
        0xE283_3C02, // add r3, r3, #0x200
        0xE3A0_CA01, // mov r12, #0x1000
        0xE1C3_C0B2, // strh r12, [r3, #2]     ; acknowledge the keypad interrupt
        0xE350_0000, // cmp r0, #0             ; and change the flags
        0xE12F_FF1E, // bx lr
    ];
    put(ARM_LOOP, &arm_loop);
    put(THUMB_LOOP, &thumb_loop);
    put(HANDLER, &handler);
    rom
}

/// A console in its main loop, keypad interrupts on, every register recognisable.
fn game(thumb: bool) -> Gba {
    let mut gba = Gba::new(cartridge(), None);
    gba.bus.store32(HANDLER_POINTER, HANDLER);
    gba.bus.write_io(IE, Interrupt::Keypad as u16, 0xFFFF);
    gba.bus.write_io(IME, 1, 0xFFFF);
    for r in 0..=12 {
        gba.cpu.regs[r] = 0x1111_1111 * r as u32;
    }
    gba.cpu.regs[0] = 0xAAAA_AAAA;
    gba.cpu.regs[4] = 0;
    gba.cpu.regs[14] = 0xEEEE_EEEE;
    gba.cpu.set_cpsr(mode::SYS | FLAGS | if thumb { FLAG_T } else { 0 });
    gba.cpu.branch(&mut gba.bus, if thumb { THUMB_LOOP } else { ARM_LOOP });
    gba
}

/// Steps until the next instruction is the one at `addr`; returns the cycles taken.
fn run_to(gba: &mut Gba, addr: u32) -> u64 {
    let start = gba.bus.scheduler.now();
    for _ in 0..100 {
        if gba.cpu.pc() == addr {
            return gba.bus.scheduler.now() - start;
        }
        gba.step();
    }
    panic!("never reached {addr:08X}, stopped at {:08X}", gba.cpu.pc());
}

/// Interrupts the loop before its first or second instruction, in either state.
/// `check` gets the console with the interrupt requested but not yet taken.
fn each_case(check: impl Fn(&mut Gba, bool)) {
    for thumb in [false, true] {
        for steps in 0..2 {
            let mut gba = game(thumb);
            for _ in 0..steps {
                gba.step();
            }
            gba.bus.irq.raise(Interrupt::Keypad);
            check(&mut gba, thumb);
        }
    }
}

#[test]
fn the_handler_finds_the_documented_state() {
    each_case(|gba, _| {
        let before = gba.cpu.regs;
        let (cpsr, resume) = (gba.cpu.cpsr, gba.cpu.pc());
        run_to(gba, HANDLER);

        assert_eq!(gba.cpu.cpsr & 0xFF, mode::IRQ | FLAG_I, "IRQ mode, ARM state, IRQs off");
        assert_eq!(gba.cpu.spsr, cpsr);
        assert_eq!(gba.cpu.regs[0], 0x0400_0000);
        assert_eq!(gba.cpu.regs[1..=12], before[1..=12]);
        assert_eq!(gba.cpu.regs[13], HANDLER_SP);
        assert_eq!(gba.cpu.regs[14], RETURN_ADDRESS);
        // The game's own lr is banked; the last word is the interrupt's way back.
        let stacked = [0, 1, 2, 3, 4, 5].map(|i| gba.bus.load32(HANDLER_SP + i * 4));
        let saved = [before[0], before[1], before[2], before[3], before[12], resume + 4];
        assert_eq!(stacked, saved);
    });
}

#[test]
fn the_game_resumes_as_if_nothing_happened() {
    each_case(|gba, _| {
        // Twice: the second entry shows that the first left the stack empty.
        for _ in 0..2 {
            let before = gba.cpu.regs;
            let (cpsr, resume) = (gba.cpu.cpsr, gba.cpu.pc());
            gba.bus.irq.raise(Interrupt::Keypad);
            run_to(gba, HANDLER);
            assert_eq!(gba.cpu.regs[13], HANDLER_SP);
            run_to(gba, RETURN_ADDRESS);
            for r in [0, 1, 2, 3, 12] {
                assert_ne!(gba.cpu.regs[r], before[r], "the handler changes r{r}");
            }
            run_to(gba, resume);
            assert_eq!(gba.cpu.regs, before);
            assert_eq!(gba.cpu.cpsr, cpsr);
        }
    });
}

#[test]
fn protected_reads_show_the_last_fetch_of_the_routine() {
    each_case(|gba, thumb| {
        let resume = gba.cpu.pc();
        run_to(gba, HANDLER);
        run_to(gba, RETURN_ADDRESS);
        assert_eq!(gba.bus.load32(READ_IN_HANDLER), 0xE25E_F004);
        run_to(gba, resume);
        gba.cpu.regs[5] = 0;
        // On to the start of the loop, wherever it resumed, and through its read.
        run_to(gba, if thumb { THUMB_LOOP } else { ARM_LOOP });
        gba.step();
        assert_eq!(gba.cpu.regs[5], 0xE55E_C002);
    });
}

#[test]
fn the_routine_takes_the_same_time() {
    each_case(|gba, thumb| {
        let resume = gba.cpu.pc();
        // Entering the vector 2, branch 3, six registers stored 7, two register
        // instructions 2, handler address loaded 3; then the handler's own fetch.
        assert_eq!(run_to(gba, HANDLER), 17 + REFILL_ARM);
        run_to(gba, RETURN_ADDRESS);
        // Six registers loaded 8, return 1; then the game's own fetch.
        let refill = if thumb { REFILL_THUMB } else { REFILL_ARM };
        assert_eq!(run_to(gba, resume), 9 + refill);
    });
}

/// A state saved inside a handler by any earlier build. The machine is put there by
/// hand, never through today's routine: a routine that moved its return point or
/// its stack layout would agree with itself, and still break the states people have.
#[test]
fn a_state_saved_inside_a_handler_still_returns() {
    for thumb in [false, true] {
        let mut gba = game(thumb);
        let before = gba.cpu.regs;
        let (cpsr, resume) = (gba.cpu.cpsr, gba.cpu.pc());

        let saved = [before[0], before[1], before[2], before[3], before[12], resume + 4];
        for (i, word) in saved.into_iter().enumerate() {
            gba.bus.store32(HANDLER_SP + i as u32 * 4, word);
        }
        gba.cpu.set_cpsr(mode::IRQ | FLAG_I | FLAGS);
        gba.cpu.spsr = cpsr;
        gba.cpu.regs[0] = 0x0400_0000;
        gba.cpu.regs[13] = HANDLER_SP;
        gba.cpu.regs[14] = RETURN_ADDRESS;
        gba.cpu.refill_arm(&mut gba.bus, HANDLER);
        let state = gba.save_state();

        let mut fresh = Gba::new(cartridge(), None);
        fresh.load_state(&state).expect("state loads");
        run_to(&mut fresh, resume);
        assert_eq!(fresh.cpu.regs, before);
        assert_eq!(fresh.cpu.cpsr, cpsr);
    }
}
