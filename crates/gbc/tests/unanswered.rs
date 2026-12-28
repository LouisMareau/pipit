//! The record of what a game asked for and Pipit could not answer.
//!
//! The small programs are the ones `scripts/make-report-roms.mjs` writes to files,
//! assembled again here so that the tests need neither files nor Node.

use pipit_gbc::unanswered::kind;
use pipit_gbc::{Gbc, Link};

/// A cartridge without a mapper, for the Color or not, running `code` at 0x0150.
fn cartridge(title: &str, color: bool, code: &[u8]) -> Vec<u8> {
    let mut rom = vec![0u8; 0x8000];
    rom[0x40] = 0xD9; // the VBlank interrupt: reti
    rom[0x100..0x104].copy_from_slice(&[0x00, 0xC3, 0x50, 0x01]); // nop; jp 0x0150
    rom[0x134..0x134 + title.len()].copy_from_slice(title.as_bytes());
    rom[0x143] = if color { 0xC0 } else { 0 };
    rom[0x150..0x150 + code.len()].copy_from_slice(code);
    rom
}

/// What `ask.gbc` does: switches the infrared port on, then an instruction that
/// does not exist.
const ASK: [u8; 7] = [
    0x3E, 0xC0, // ld a, 0xC0
    0xE0, 0x56, // ldh (RP), a
    0xD3, // no such instruction
    0x18, 0xFE, // jr .
];

/// `ask.gbc`, without the colour it shows.
fn ask() -> Vec<u8> {
    cartridge("PIPIT ASK", true, &ASK)
}

/// `normal.gbc`: waits for VBlank, forever, counting frames in B.
fn normal() -> Vec<u8> {
    let code = [
        0x06, 0x00, // ld b, 0
        0x3E, 0x01, // ld a, 1
        0xE0, 0xFF, // ldh (IE), a
        0xFB, // ei
        0x76, // halt
        0x00, // nop
        0x04, // inc b
        0x18, 0xFB, // jr back to the halt
    ];
    cartridge("PIPIT OK", true, &code)
}

/// The infrared port switched on over and over.
fn nagging() -> Vec<u8> {
    cartridge("PIPIT NAG", true, &[0x3E, 0x01, 0xE0, 0x56, 0x18, 0xFC])
}

fn new(rom: Vec<u8>) -> Gbc {
    Gbc::new(rom)
}

fn run(rom: Vec<u8>, frames: u32) -> Gbc {
    let mut gbc = new(rom);
    for _ in 0..frames {
        gbc.run_frame();
    }
    gbc
}

/// Kind, number and count of every entry.
fn listed(gbc: &Gbc) -> Vec<(u8, u32, u32)> {
    gbc.unanswered().entries().map(|e| (e.kind, e.number, e.count)).collect()
}

const ASKED: [(u8, u32, u32); 2] = [(kind::REGISTER, 0x56, 1), (kind::ILLEGAL_INSTRUCTION, 0, 1)];

#[test]
fn unknown_requests_are_listed() {
    assert_eq!(listed(&run(ask(), 30)), ASKED);
}

#[test]
fn a_normal_program_lists_nothing() {
    let gbc = run(normal(), 60);
    assert!(gbc.cpu.b > 50, "the program runs: {} frames", gbc.cpu.b);
    assert_eq!(listed(&gbc), []);
    assert_eq!(gbc.unanswered().more(), 0);
}

/// All eleven are one entry, so the list does not say which it was.
#[test]
fn illegal_instructions_are_listed_without_the_instruction() {
    for op in 0..=0xFFu8 {
        // Not for the Color: its DE starts out as FF56, the infrared port, where
        // opcode 12 would write.
        let mut gbc = new(cartridge("OP", false, &[op]));
        (0..3).for_each(|_| gbc.step()); // nop, jp, the instruction
        let illegal = matches!(
            op,
            0xD3 | 0xDB | 0xDD | 0xE3 | 0xE4 | 0xEB | 0xEC | 0xED | 0xF4 | 0xFC | 0xFD
        );
        let expected: &[_] = if illegal { &[(kind::ILLEGAL_INSTRUCTION, 0, 1)] } else { &[] };
        assert_eq!(listed(&gbc), expected, "{op:02X}");
    }
}

#[test]
fn only_switching_the_infrared_port_on_is_a_request() {
    let mut gbc = new(ask());
    gbc.bus.write(0xFF56, 0);
    gbc.bus.write(0xFF56, 0x3E); // bits that do nothing
    assert_eq!(listed(&gbc), []);
    for value in [0x01, 0x40, 0x80] {
        gbc.bus.write(0xFF56, value);
    }
    assert_eq!(listed(&gbc), [(kind::REGISTER, 0x56, 3)]);

    let mut classic = new(cartridge("CLASSIC", false, &ASK));
    classic.bus.write(0xFF56, 0xC1);
    assert_eq!(listed(&classic), [], "a classic Game Boy has no such port");
}

#[test]
fn a_cartridge_type_without_a_mapper_here_is_listed() {
    let typed = |number: u8| {
        let mut rom = normal();
        rom[0x147] = number;
        listed(&new(rom))
    };
    assert_eq!(typed(0x22), [(kind::CARTRIDGE, 0x22, 1)]); // MBC7, with its tilt sensor
    assert_eq!(typed(0xFC), [(kind::CARTRIDGE, 0xFC, 1)]); // the camera
    for known in [0x00, 0x01, 0x03, 0x06, 0x08, 0x09, 0x10, 0x13, 0x1B, 0x1E] {
        assert_eq!(typed(known), [], "{known:02X}");
    }
    assert_eq!(listed(&new(Vec::new())), [], "no cartridge");
}

/// The state of `ask.gbc` after 300 frames, written by the last version without a
/// record and packed as runs of equal four-byte groups: count, then the group.
fn old_state() -> Vec<u8> {
    let (runs, rest) = include_bytes!("fixtures/state-v1.rle").as_chunks::<8>();
    let mut state = Vec::new();
    for run in runs {
        let (count, group) = run.split_at(4);
        let count = u32::from_le_bytes(count.try_into().unwrap());
        (0..count).for_each(|_| state.extend_from_slice(group));
    }
    state.extend_from_slice(rest);
    state
}

/// When the state format's version goes up, this file has served its purpose:
/// replace it with a state of the new version, or drop the test.
#[test]
fn a_state_from_before_the_record_still_loads() {
    let old = old_state();
    let mut console = new(ask());
    console.load_state(&old).expect("state loads");
    assert!(console.save_state() == old, "saving it again gives the same bytes");
    assert_eq!(listed(&console), []);
    console.run_frame();
}

#[test]
fn the_record_is_in_neither_states_nor_hashes() {
    let mut with = run(ask(), 10);
    let mut without = new(ask());
    without.load_state(&with.save_state()).expect("state loads");
    assert_eq!(listed(&with), ASKED);
    assert_eq!(listed(&without), []);
    for _ in 0..2 {
        assert!(with.save_state() == without.save_state());
        assert_eq!(with.state_hash(), without.state_hash());
        with.run_frame();
        without.run_frame();
    }
}

#[test]
fn loading_a_state_keeps_the_record_and_its_address() {
    let mut console = new(ask());
    let fresh = console.save_state();
    let address = console.unanswered().words().as_ptr();
    for _ in 0..5 {
        console.run_frame();
    }
    console.load_state(&fresh).expect("state loads");
    assert_eq!(listed(&console), ASKED);
    assert_eq!(console.unanswered().words().as_ptr(), address);
    assert_eq!(listed(&new(ask())), [], "a new game starts empty");
}

#[test]
fn frames_run_again_after_a_rollback_count_once() {
    let mut link = Link::new(vec![new(nagging()), new(normal())]);
    link.run_frame();
    let state = link.save_state();
    link.run_frame();
    let before = listed(&link.nodes()[0]);
    assert!(before[0].2 > 1);

    link.load_state(&state).expect("state loads");
    link.nodes_mut().iter_mut().for_each(|node| node.set_unanswered_quiet(true));
    link.run_frame();
    assert_eq!(listed(&link.nodes()[0]), before);
    assert_eq!(listed(&link.nodes()[1]), [], "each console has its own");

    link.nodes_mut().iter_mut().for_each(|node| node.set_unanswered_quiet(false));
    link.run_frame();
    assert!(listed(&link.nodes()[0])[0].2 > before[0].2);
}
