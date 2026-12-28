//! The record of what a game asked for and Pipit could not answer.
//!
//! The small programs are the ones `scripts/make-report-roms.mjs` writes to files,
//! assembled again here so that the tests need neither files nor Node.

use pipit_arm::Bus as _;
use pipit_nds::memory::{View7, View9, ARM7, ARM9};
use pipit_nds::unanswered::{kind, CAPACITY};
use pipit_nds::{Link, Nds};

const LOOP: u32 = 0xEAFF_FFFE; // b .

/// A card with the ARM9's code at 0x02000000 and the ARM7's at 0x03800000.
fn card(title: &str, arm9: &[u32], arm7: &[u32]) -> Vec<u8> {
    let mut rom = vec![0u8; 0x200];
    rom[..title.len()].copy_from_slice(title.as_bytes());
    for (header, address, code) in [(0x20, 0x0200_0000, arm9), (0x30, 0x0380_0000, arm7)] {
        let program = [rom.len() as u32, address, address, code.len() as u32 * 4];
        for (i, v) in program.iter().enumerate() {
            rom[header + i * 4..header + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        code.iter().for_each(|opcode| rom.extend(opcode.to_le_bytes()));
    }
    rom
}

/// `ask.nds`, without the colour it shows: one BIOS call the ARM9 does not have.
fn ask() -> Vec<u8> {
    card("PIPIT ASK", &[0xEF1D_0000, LOOP], &[LOOP])
}

/// `normal.nds`: the ARM9 waits for VBlank, forever, counting frames in r4; the
/// ARM7 sleeps.
fn normal() -> Vec<u8> {
    let arm9 = [
        0xE3A0_0301, // mov r0, #0x04000000
        0xE3A0_1008, // mov r1, #8
        0xE1C0_10B4, // strh r1, [r0, #4]     ; DISPSTAT: interrupt at VBlank
        0xE280_2C02, // add r2, r0, #0x200
        0xE3A0_1001, // mov r1, #1
        0xE582_1010, // str r1, [r2, #16]     ; IE: VBlank
        0xE3A0_3403, // mov r3, #0x03000000
        0xE283_3901, // add r3, r3, #0x4000
        0xE28F_1010, // add r1, pc, #16
        0xE503_1004, // str r1, [r3, #-4]
        0xE3A0_4000, // mov r4, #0
        0xEF05_0000, // swi 0x050000
        0xE284_4001, // add r4, r4, #1
        0xEAFF_FFFC, // b back to the swi
        0xE3A0_0301, // mov r0, #0x04000000   ; the interrupt handler
        0xE280_1C02, // add r1, r0, #0x200
        0xE3A0_2001, // mov r2, #1
        0xE581_2014, // str r2, [r1, #20]
        0xE3A0_3403, // mov r3, #0x03000000
        0xE283_3901, // add r3, r3, #0x4000
        0xE513_1008, // ldr r1, [r3, #-8]
        0xE381_1001, // orr r1, r1, #1
        0xE503_1008, // str r1, [r3, #-8]
        0xE12F_FF1E, // bx lr
    ];
    // swi 0x060000 (halt); b back to it
    card("PIPIT OK", &arm9, &[0xEF06_0000, 0xEAFF_FFFD])
}

/// An unknown BIOS call, over and over.
fn nagging() -> Vec<u8> {
    card("PIPIT NAG", &[0xEF1D_0000, 0xEAFF_FFFD], &[LOOP])
}

fn new(rom: Vec<u8>) -> Nds {
    Nds::new(rom, None, None, None)
}

fn run(rom: Vec<u8>, frames: u32) -> Nds {
    let mut nds = new(rom);
    for _ in 0..frames {
        nds.run_frame();
    }
    nds
}

/// Kind, processor, number and count of every entry.
fn listed(nds: &Nds) -> Vec<(u8, usize, u32, u32)> {
    let entries = nds.unanswered().entries();
    entries.map(|e| (e.kind, usize::from(e.unit), e.number, e.count)).collect()
}

const ASKED: [(u8, usize, u32, u32); 1] = [(kind::BIOS_CALL, ARM9, 0x1D, 1)];

#[test]
fn unknown_requests_are_listed() {
    assert_eq!(listed(&run(ask(), 10)), ASKED);
}

#[test]
fn a_normal_program_lists_nothing() {
    let nds = run(normal(), 60);
    assert!(nds.arm9.regs[4] > 50, "the program runs: {} frames", nds.arm9.regs[4]);
    assert_eq!(listed(&nds), []);
    assert_eq!(nds.unanswered().more(), 0);
}

#[test]
fn each_processor_has_its_own_calls() {
    // SoundBias (8) answers on both; 0x16 is the ARM9's, 0x1A the ARM7's.
    let code = [0xEF08_0000, 0xEF16_0000, 0xEF1A_0000, LOOP];
    let mut nds = new(card("CALLS", &code, &code));
    // The ARM9's 0x16 unpacks from r0 to r1: a header of no bytes.
    nds.arm9.regs[0] = 0x0210_0000;
    nds.arm9.regs[1] = 0x0210_0100;
    nds.run_frame();
    let mut found = listed(&nds);
    found.sort_unstable();
    assert_eq!(found, [(kind::BIOS_CALL, ARM9, 0x1A, 1), (kind::BIOS_CALL, ARM7, 0x16, 1)]);
}

#[test]
fn a_flood_stays_within_the_limit() {
    let mut code: Vec<u32> = (0..100).map(|n| 0xEF00_0000 | (0x80 + n) << 16).collect();
    code.push(LOOP);
    let nds = run(card("FLOOD", &code, &[LOOP]), 2);
    assert_eq!(nds.unanswered().entries().count(), CAPACITY);
    assert_eq!(nds.unanswered().more(), 100 - CAPACITY as u32);
}

#[test]
fn undefined_instructions_are_listed_without_the_instruction() {
    let thumb = [
        0xE28F_0001, // add r0, pc, #1
        0xE12F_FF10, // bx r0
        0xE923_E923, // undefined in Thumb
    ];
    let nds = run(card("UNDEFINED", &[0xE7F1_23F4], &thumb), 2);
    let mut found = listed(&nds);
    found.sort_unstable();
    assert_eq!(found, [(kind::UNDEFINED_ARM, ARM9, 0, 1), (kind::UNDEFINED_THUMB, ARM7, 0, 1)]);
}

#[test]
fn an_unknown_card_command_is_listed() {
    let mut nds = new(normal());
    let mut command = |byte: u8| {
        let mut view = View9(&mut nds.bus);
        view.write8(0x0400_01A8, byte, false);
        view.write8(0x0400_01A9, 0x99, false);
        view.write32(0x0400_01A4, 0x8000_0000, false);
        listed(&nds)
    };
    for known in [0xB7, 0xB8, 0x90, 0x9F] {
        assert_eq!(command(known), [], "{known:02X}");
    }
    assert_eq!(command(0x77), [(kind::CARD_COMMAND, ARM9, 0x77, 1)]);
}

#[test]
fn an_unknown_save_command_is_listed_and_data_is_not() {
    let mut nds = new(normal());
    let mut send = |bytes: &[u8]| {
        let mut view = View7(&mut nds.bus);
        for (i, &byte) in bytes.iter().enumerate() {
            let hold = if i + 1 < bytes.len() { 0x40 } else { 0 };
            view.write16(0x0400_01A0, 0xA000 | hold, false);
            view.write16(0x0400_01A2, byte.into(), false);
        }
        listed(&nds)
    };
    for known in [0x01, 0x03, 0x05, 0x0B, 0x9F, 0x06, 0xDB, 0xD8, 0x04, 0x02, 0x0A] {
        assert_eq!(send(&[known, 0x77, 0x77, 0x77, 0x77, 0x77]), [], "{known:02X}");
    }
    assert_eq!(send(&[0x77, 0x55]), [(kind::SAVE_COMMAND, ARM7, 0x77, 1)]);
}

#[test]
fn an_unknown_firmware_command_and_the_microphone_are_listed() {
    let mut nds = new(normal());
    let mut send = |device: u16, bytes: &[u8]| {
        let mut view = View7(&mut nds.bus);
        for (i, &byte) in bytes.iter().enumerate() {
            let hold = if i + 1 < bytes.len() { 0x800 } else { 0 };
            view.write16(0x0400_01C0, 0x8000 | hold | device << 8, false);
            view.write16(0x0400_01C2, byte.into(), false);
        }
        listed(&nds)
    };
    let (firmware, touch) = (1, 2);
    for known in [0x03, 0x05, 0x0B, 0x9F, 0x06, 0x04, 0x02, 0x0A, 0xDB, 0xD8, 0xAB, 0xB9] {
        assert_eq!(send(firmware, &[known, 0x77, 0x77, 0x77]), [], "{known:02X}");
    }
    for channel in [0, 1, 2, 3, 4, 5, 7] {
        assert_eq!(send(touch, &[0x80 | channel << 4, 0, 0]), [], "channel {channel}");
    }
    assert_eq!(send(touch, &[0xE0, 0, 0]), [(kind::MICROPHONE, ARM7, 6, 1)]);
    assert_eq!(
        send(firmware, &[0x77, 0x55]),
        [(kind::MICROPHONE, ARM7, 6, 1), (kind::FIRMWARE_COMMAND, ARM7, 0x77, 1)]
    );
}

#[test]
fn an_unknown_3d_command_is_listed_but_not_what_may_be_its_parameters() {
    let mut nds = new(normal());
    let mut write = |addr: u32, word: u32| {
        View9(&mut nds.bus).write32(addr, word, false);
        listed(&nds)
    };
    let (fifo, port_35) = (0x0400_0400, 0x0400_0400 + 0x35 * 4);
    assert_eq!(write(fifo, 0), []);
    assert_eq!(write(fifo, 0x0000_1511), []); // push a matrix, load the identity
    assert_eq!(write(port_35, 0), [], "clearing a range of registers");
    let one = (kind::COMMAND_3D, ARM9, 0x77, 1);
    assert_eq!(write(fifo, 0x0099_7711), [one]);
    assert_eq!(write(fifo, 0x0000_0088), [one]);
    assert_eq!(write(fifo, 0x0000_0077), [(kind::COMMAND_3D, ARM9, 0x77, 2)]);
    // A port names its command by its address.
    assert_eq!(
        write(port_35, 1),
        [(kind::COMMAND_3D, ARM9, 0x77, 2), (kind::COMMAND_3D, ARM9, 0x35, 1)]
    );
}

/// With a real BIOS image the call is that BIOS's to answer. This one only hangs.
#[test]
fn a_users_bios_answers_its_own_calls() {
    let bios = LOOP.to_le_bytes().repeat(0x400);
    let mut nds = Nds::new(ask(), None, Some(bios), None);
    nds.run_frame();
    assert_eq!(listed(&nds), []);
}

/// The state of `ask.nds` after 60 frames, written by the last version without a
/// record and packed as runs of equal four-byte groups: count, then the group.
fn old_state() -> Vec<u8> {
    let (runs, rest) = include_bytes!("fixtures/state-v2.rle").as_chunks::<8>();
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
    assert!(before[0].3 > 1);

    link.load_state(&state).expect("state loads");
    link.nodes_mut().iter_mut().for_each(|node| node.set_unanswered_quiet(true));
    link.run_frame();
    assert_eq!(listed(&link.nodes()[0]), before);
    assert_eq!(listed(&link.nodes()[1]), [], "each console has its own");

    link.nodes_mut().iter_mut().for_each(|node| node.set_unanswered_quiet(false));
    link.run_frame();
    assert!(listed(&link.nodes()[0])[0].3 > before[0].3);
}
