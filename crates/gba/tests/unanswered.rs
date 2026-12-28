//! The record of what a game asked for and Pipit could not answer.
//!
//! The small programs are the ones `scripts/make-report-roms.mjs` writes to files,
//! assembled again here so that the tests need neither files nor Node.

use pipit_gba::unanswered::{kind, CAPACITY};
use pipit_gba::{Gba, Link};

const SWI_2A: u32 = 0xEF2A_0000;
const LOOP: u32 = 0xEAFF_FFFE; // b .

fn cartridge(title: &str, code: &[u32]) -> Vec<u8> {
    let mut rom = vec![0u8; 0x200];
    rom[..4].copy_from_slice(&0xEA00_002Eu32.to_le_bytes()); // b 0x080000C0
    rom[0xA0..0xA0 + title.len()].copy_from_slice(title.as_bytes());
    let end = 0xC0 + code.len() * 4;
    rom.resize(rom.len().max(end), 0);
    for (bytes, opcode) in rom[0xC0..end].as_chunks_mut::<4>().0.iter_mut().zip(code) {
        *bytes = opcode.to_le_bytes();
    }
    rom
}

/// `ask.gba`: one unknown BIOS call and one write to the green swap register.
fn ask() -> Vec<u8> {
    let code = [
        0xE3A0_0301, // mov r0, #0x04000000
        0xE3A0_1000, // mov r1, #0
        0xE1C0_10B0, // strh r1, [r0]
        0xE3A0_2405, // mov r2, #0x05000000
        0xE3A0_1B1F, // mov r1, #0x7C00
        0xE1C2_10B0, // strh r1, [r2]
        SWI_2A,
        0xE3A0_1001, // mov r1, #1
        0xE1C0_10B2, // strh r1, [r0, #2]
        LOOP,
    ];
    cartridge("PIPIT ASK", &code)
}

/// `normal.gba`: waits for VBlank through the BIOS, forever, counting in r4.
fn normal() -> Vec<u8> {
    let code = [
        0xE3A0_0301, // mov r0, #0x04000000
        0xE3A0_1000, // mov r1, #0
        0xE1C0_10B0, // strh r1, [r0]
        0xE3A0_2405, // mov r2, #0x05000000
        0xE3A0_1E3E, // mov r1, #0x03E0
        0xE1C2_10B0, // strh r1, [r2]
        0xE3A0_1008, // mov r1, #8
        0xE1C0_10B4, // strh r1, [r0, #4]
        0xE280_2C02, // add r2, r0, #0x200
        0xE3A0_1001, // mov r1, #1
        0xE1C2_10B0, // strh r1, [r2]
        0xE28F_1010, // add r1, pc, #16
        0xE500_1004, // str r1, [r0, #-4]
        0xE3A0_4000, // mov r4, #0
        0xEF05_0000, // swi 0x050000
        0xE284_4001, // add r4, r4, #1
        0xEAFF_FFFC, // b back to the swi
        0xE3A0_0301, // mov r0, #0x04000000   ; the interrupt handler
        0xE280_1C02, // add r1, r0, #0x200
        0xE3A0_2001, // mov r2, #1
        0xE1C1_20B2, // strh r2, [r1, #2]
        0xE150_30B8, // ldrh r3, [r0, #-8]
        0xE383_3001, // orr r3, r3, #1
        0xE140_30B8, // strh r3, [r0, #-8]
        0xE12F_FF1E, // bx lr
    ];
    cartridge("PIPIT OK", &code)
}

/// An unknown BIOS call, over and over.
fn nagging() -> Vec<u8> {
    cartridge("PIPIT NAG", &[SWI_2A, 0xEAFF_FFFD])
}

fn run(rom: Vec<u8>, frames: u32) -> Gba {
    let mut gba = Gba::new(rom, None);
    for _ in 0..frames {
        gba.run_frame();
    }
    gba
}

/// Kind, number and count of every entry.
fn listed(gba: &Gba) -> Vec<(u8, u32, u32)> {
    gba.unanswered().entries().map(|e| (e.kind, e.number, e.count)).collect()
}

const ASKED: [(u8, u32, u32); 2] = [(kind::BIOS_CALL, 0x2A, 1), (kind::REGISTER, 0x02, 1)];

#[test]
fn unknown_requests_are_listed() {
    assert_eq!(listed(&run(ask(), 30)), ASKED);
}

#[test]
fn a_normal_program_lists_nothing() {
    let gba = run(normal(), 60);
    assert!(gba.cpu.regs[4] > 50, "the program runs: {} frames", gba.cpu.regs[4]);
    assert_eq!(listed(&gba), []);
    assert_eq!(gba.unanswered().more(), 0);
}

#[test]
fn calls_that_only_serve_the_sound_driver_are_harmless() {
    let code = [0xEF1E_0000, 0xEF28_0000, 0xEF29_0000, 0xEF1A_0000, LOOP];
    assert_eq!(listed(&run(cartridge("SOUND", &code), 2)), [(kind::BIOS_CALL, 0x1A, 1)]);
}

#[test]
fn a_flood_stays_within_the_limit() {
    let mut code: Vec<u32> = (0..100).map(|n| 0xEF00_0000 | (0x80 + n) << 16).collect();
    code.push(LOOP);
    let gba = run(cartridge("FLOOD", &code), 2);
    assert_eq!(gba.unanswered().entries().count(), CAPACITY);
    assert_eq!(gba.unanswered().more(), 100 - CAPACITY as u32);
}

#[test]
fn undefined_instructions_are_listed_without_the_instruction() {
    let arm = run(cartridge("ARM", &[0xE7F1_23F4]), 2);
    assert_eq!(listed(&arm), [(kind::UNDEFINED_ARM, 0, 1)]);
    let thumb = [
        0xE28F_0001, // add r0, pc, #1
        0xE12F_FF10, // bx r0
        0xE923_E923, // undefined in Thumb
    ];
    let thumb = run(cartridge("THUMB", &thumb), 2);
    assert_eq!(listed(&thumb), [(kind::UNDEFINED_THUMB, 0, 1)]);
}

#[test]
fn clearing_registers_is_not_a_request() {
    let mut gba = Gba::new(ask(), None);
    gba.bus.store32(0x0400_0000, 0x0000_0080);
    gba.bus.store16(0x0400_0002, 0);
    assert_eq!(listed(&gba), []);
    gba.bus.store8(0x0400_0002, 1);
    assert_eq!(listed(&gba), [(kind::REGISTER, 0x02, 1)]);
}

#[test]
fn an_unknown_device_on_the_cartridge_port_is_listed() {
    let mut gba = Gba::new(ask(), None);
    gba.bus.store16(0x0800_00C8, 0);
    assert_eq!(listed(&gba), []);
    gba.bus.store16(0x0800_00C8, 1);
    assert_eq!(listed(&gba), [(kind::REGISTER, 0xC8, 1)]);

    let mut rom = ask();
    rom[0x180..0x18B].copy_from_slice(b"SIIRTC_V001");
    let mut clock = Gba::new(rom, None);
    clock.bus.store16(0x0800_00C8, 1);
    assert_eq!(listed(&clock), [], "Pipit has the clock");
}

#[test]
fn an_unknown_save_command_is_listed() {
    let mut rom = ask();
    rom[0x180..0x189].copy_from_slice(b"FLASH1M_V");
    let mut gba = Gba::new(rom, None);
    for command in [0x90, 0xF0, 0x77] {
        gba.bus.store8(0x0E00_5555, 0xAA);
        gba.bus.store8(0x0E00_2AAA, 0x55);
        gba.bus.store8(0x0E00_5555, command);
    }
    assert_eq!(listed(&gba), [(kind::SAVE_COMMAND, 0x77, 1)]);
}

/// With a real BIOS image the call is that BIOS's to answer. This one only starts
/// the cartridge and returns from calls.
#[test]
fn a_users_bios_answers_its_own_calls() {
    let mut bios = vec![0u8; 0x4000];
    let code = [
        0xE3A0_E302u32, // mov lr, #0x08000000
        0xE12F_FF1E,    // bx lr
        0xE1B0_F00E,    // movs pc, lr        ; the BIOS call vector
    ];
    for (bytes, opcode) in bios.as_chunks_mut::<4>().0.iter_mut().zip(code) {
        *bytes = opcode.to_le_bytes();
    }
    let mut gba = Gba::new(ask(), Some(bios));
    for _ in 0..5 {
        gba.run_frame();
    }
    assert_eq!(listed(&gba), [(kind::REGISTER, 0x02, 1)]);
}

/// The state of `ask.gba` after 300 frames, written by the last version without a
/// record and packed as runs of equal four-byte groups: count, then the group.
fn old_state() -> Vec<u8> {
    let (runs, rest) = include_bytes!("fixtures/state-v3.rle").as_chunks::<8>();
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
    let mut gba = Gba::new(ask(), None);
    gba.load_state(&old).expect("state loads");
    assert!(gba.save_state() == old, "saving it again gives the same bytes");
    assert_eq!(listed(&gba), []);
    gba.run_frame();
}

#[test]
fn the_record_is_in_neither_states_nor_hashes() {
    let mut with = run(ask(), 30);
    let mut without = Gba::new(ask(), None);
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
    let mut gba = Gba::new(ask(), None);
    let fresh = gba.save_state();
    let address = gba.unanswered().words().as_ptr();
    for _ in 0..5 {
        gba.run_frame();
    }
    gba.load_state(&fresh).expect("state loads");
    assert_eq!(listed(&gba), ASKED);
    assert_eq!(gba.unanswered().words().as_ptr(), address);
    assert_eq!(listed(&Gba::new(ask(), None)), [], "a new game starts empty");
}

#[test]
fn frames_run_again_after_a_rollback_count_once() {
    let consoles = vec![Gba::new(nagging(), None), Gba::new(normal(), None)];
    let mut link = Link::new(consoles);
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
