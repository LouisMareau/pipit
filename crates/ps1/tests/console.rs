//! A whole console: loading programs, printing, stopping and save states. The
//! programs are written here, opcode by opcode.

use pipit_ps1::{ExeError, Ps1, StateError, Stop};

const LOAD: u32 = 0x8001_0000;

/// A program file with `code` loaded and entered at `LOAD`.
fn program(code: &[u32]) -> Vec<u8> {
    let size = code.len() as u32 * 4;
    let mut file = b"PS-X EXE".to_vec();
    file.resize(0x800, 0);
    for (at, value) in [
        (0x10, LOAD),
        (0x14, 0x1234),
        (0x18, LOAD),
        (0x1C, size),
        (0x28, LOAD + 0x1000),
        (0x2C, 8),
        (0x30, 0x801F_FF00),
        (0x34, 0x10),
    ] {
        put(&mut file, at, value);
    }
    file.extend(code.iter().flat_map(|word| word.to_le_bytes()));
    file
}

fn put(file: &mut [u8], at: usize, value: u32) {
    file[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

const NOP: u32 = 0;
const JR_RA: u32 = 0x03E0_0008;
const SYSCALL: u32 = 0x0C;

fn addiu(rt: u32, rs: u32, imm: i16) -> u32 {
    0x09 << 26 | rs << 21 | rt << 16 | u32::from(imm as u16)
}
fn lui(rt: u32, imm: u32) -> u32 {
    0x0F << 26 | rt << 16 | imm
}
fn lw(rt: u32, rs: u32, offset: u32) -> u32 {
    0x23 << 26 | rs << 21 | rt << 16 | offset
}
fn sw(rt: u32, rs: u32, offset: u32) -> u32 {
    0x2B << 26 | rs << 21 | rt << 16 | offset
}
fn addu(rd: u32, rs: u32, rt: u32) -> u32 {
    rs << 21 | rt << 16 | rd << 11 | 0x21
}
/// Branches to the instruction `offset` words from the one after this.
fn bne(rs: u32, rt: u32, offset: i16) -> u32 {
    0x05 << 26 | rs << 21 | rt << 16 | u32::from(offset as u16)
}
fn jal(index: u32) -> u32 {
    0x03 << 26 | (LOAD + 4 * index) >> 2 & 0x03FF_FFFF
}
fn jr(rs: u32) -> u32 {
    rs << 21 | 0x08
}

/// Counts to 20 in memory and prints a letter each time, then exits with the sum
/// of 1 to 20. Loops, loads, stores and calls, with work in every delay slot.
fn counting_program() -> Vec<u8> {
    program(&[
        lui(16, 0x8001),    //  0: r16 = data
        addiu(17, 0, 20),   //  1: r17 = end
        lw(18, 16, 0x1000), //  2: loop: r18 = count
        NOP,                //  3
        addiu(18, 18, 1),   //  4
        sw(18, 16, 0x1000), //  5
        jal(15),            //  6: print letter
        addiu(4, 18, 0x40), //  7:   'A' and on
        lw(19, 16, 0x1004), //  8: r19 = sum
        lw(18, 16, 0x1000), //  9
        addu(19, 19, 18),   // 10: the count before it was loaded, the same value
        bne(18, 17, -10),   // 11: to the loop
        sw(19, 16, 0x1004), // 12:   sum
        addu(4, 19, 0),     // 13
        jal(18),            // 14: exit, with NOP at 15 in the slot
        addiu(10, 0, 0xB0), // 15: print: put character
        jr(10),             // 16
        addiu(9, 0, 0x3D),  // 17
        addiu(10, 0, 0xA0), // 18: exit
        jr(10),             // 19
        addiu(9, 0, 0x3A),  // 20
    ])
}

const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRST";
const PLENTY: u64 = 10_000;

fn finish(console: &mut Ps1) -> (Stop, u64, Vec<u8>) {
    (console.run(PLENTY), console.state_hash(), console.take_text())
}

#[test]
fn a_program_starts_as_its_header_says() {
    let mut file = program(&[JR_RA, NOP]);
    file[0x800..0x804].copy_from_slice(&NOP.to_le_bytes());
    let console = Ps1::new(&file).unwrap();
    let cpu = &console.machine.cpu;
    assert_eq!((cpu.pc, cpu.next_pc, cpu.sr), (LOAD, LOAD + 4, 0x4000_0401));
    assert_eq!((cpu.gpr[4], cpu.gpr[5], cpu.gpr[28]), (1, 0, 0x1234));
    assert_eq!((cpu.gpr[29], cpu.gpr[30]), (0x801F_FF10, 0x801F_FF10));

    put(&mut file, 0x30, 0);
    put(&mut file, 0x34, 0);
    assert_eq!(Ps1::new(&file).unwrap().machine.cpu.gpr[29], 0x801F_FFF0);
}

#[test]
fn a_program_that_returns_or_exits() {
    assert_eq!(Ps1::new(&program(&[JR_RA, NOP])).unwrap().run(PLENTY), Stop::Returned);

    let mut console = Ps1::new(&counting_program()).unwrap();
    assert_eq!(console.run(PLENTY), Stop::Exited(210));
    assert_eq!(console.take_text(), LETTERS);
    let instructions = console.machine.cpu.instructions;
    assert_eq!(console.run(PLENTY), Stop::Exited(210), "it stays stopped");
    assert_eq!(console.machine.cpu.instructions, instructions);
}

#[test]
fn a_program_that_needs_something_missing_says_what() {
    // B0h:12h, which nothing answers.
    let code = [addiu(10, 0, 0xB0), jr(10), addiu(9, 0, 0x12)];
    let stop = Ps1::new(&program(&code)).unwrap().run(PLENTY);
    assert_eq!(stop, Stop::UnknownCall { vector: 0xB0, function: 0x12 });

    // A misaligned load.
    let stop = Ps1::new(&program(&[lw(2, 0, 0x101)])).unwrap().run(PLENTY);
    assert_eq!(stop, Stop::Exception { code: 4, epc: LOAD, bad_vaddr: 0x101 });

    // `b .` never ends.
    let mut console = Ps1::new(&program(&[0x1000_FFFF, NOP])).unwrap();
    assert_eq!(console.run(1000), Stop::Limit);
    assert_eq!(console.machine.cpu.instructions, 1000);
}

#[test]
fn critical_sections() {
    let code = [
        addiu(4, 0, 1),
        SYSCALL,
        addu(16, 2, 0), // were on
        SYSCALL,
        addu(17, 2, 0), // already off
        addiu(4, 0, 2),
        SYSCALL,
        JR_RA,
        NOP,
    ];
    let mut console = Ps1::new(&program(&code)).unwrap();
    assert_eq!(console.run(PLENTY), Stop::Returned);
    let cpu = &console.machine.cpu;
    assert_eq!((cpu.gpr[16], cpu.gpr[17]), (1, 0));
    assert_eq!(cpu.sr, 0x4000_0401, "on again");
}

#[test]
fn files_that_are_refused() {
    let good = program(&[JR_RA, NOP]);
    let refused = |change: &dyn Fn(&mut Vec<u8>)| {
        let mut file = good.clone();
        change(&mut file);
        Ps1::new(&file).err()
    };
    assert_eq!(refused(&|_| {}), None);
    assert_eq!(refused(&|f| f[0] = b'X'), Some(ExeError::NotAProgram));
    assert_eq!(refused(&|f| put(f, 0x10, LOAD + 2)), Some(ExeError::BadEntry(LOAD + 2)));
    assert_eq!(
        refused(&|f| f.truncate(0x804)),
        Some(ExeError::TooShort { expected: 0x808, found: 0x804 })
    );
    // Eight bytes are loaded; a multiple of 4 is not required of the address.
    assert_eq!(refused(&|f| put(f, 0x18, 0x801F_FFF8)), None);
    for address in [0x801F_FFFC, 0x8020_0000, 0x1F80_0000, 0x4000_0000, 0xFFFF_FFFC] {
        assert_eq!(
            refused(&|f| put(f, 0x18, address)),
            Some(ExeError::OutsideRam { what: "load", address, size: 8 })
        );
    }
    for size in [0x20_0000, u32::MAX] {
        assert_eq!(
            refused(&|f| put(f, 0x2C, size)),
            Some(ExeError::OutsideRam { what: "clear", address: LOAD + 0x1000, size })
        );
    }
}

#[test]
fn a_cut_file_is_refused_at_every_length() {
    let file = program(&[JR_RA, NOP]);
    for length in 0..file.len() {
        assert!(Ps1::new(&file[..length]).is_err(), "{length} bytes");
    }
}

#[test]
fn a_restored_run_continues_the_same() {
    let file = counting_program();
    let mut whole = Ps1::new(&file).unwrap();
    let end = finish(&mut whole);
    assert_eq!((end.0, &end.2[..]), (Stop::Exited(210), LETTERS));

    // Every point of the run, so also with a load on its way and in delay slots.
    let mut console = Ps1::new(&file).unwrap();
    let (mut loads, mut slots, mut points) = (0, 0, 0);
    let mut text = Vec::new();
    loop {
        let cpu = &console.machine.cpu;
        loads += u32::from(cpu.load_reg != 0);
        slots += u32::from(cpu.branch != 0);
        points += 1;
        let state = console.save_state();
        let mut restored = Ps1::new(&file).unwrap();
        restored.load_state(&state).unwrap();
        assert_eq!(restored.state_hash(), console.state_hash());
        let (stop, hash, rest) = finish(&mut restored);
        assert_eq!((stop, hash), (end.0, end.1), "saved at step {points}");
        assert_eq!([&text[..], &rest].concat(), LETTERS);
        if console.run(7) != Stop::Limit {
            break;
        }
        text.extend(console.take_text());
    }
    assert!(loads > 0 && slots > 0 && points > 40, "{loads} {slots} {points}");
}

#[test]
fn loading_a_state_moves_nothing() {
    let mut console = Ps1::new(&counting_program()).unwrap();
    let addresses = |c: &Ps1| {
        let m = &*c.machine;
        [&raw const m.cpu as usize, m.bus.ram.as_ptr() as usize, m.bus.scratchpad.as_ptr() as usize]
    };
    let before = addresses(&console);
    let state = console.save_state();
    console.run(100);
    console.load_state(&state).unwrap();
    assert_eq!(addresses(&console), before);
}

#[test]
fn a_state_that_does_not_fit_changes_nothing() {
    let mut console = Ps1::new(&counting_program()).unwrap();
    console.run(100);
    let (state, hash) = (console.save_state(), console.state_hash());

    let other = Ps1::new(&program(&[JR_RA, NOP])).unwrap().save_state();
    assert!(matches!(console.load_state(&other), Err(StateError::GameMismatch { .. })));
    assert_eq!(console.load_state(&state[..state.len() - 1]), Err(StateError::Corrupt));
    assert_eq!(console.load_state(&state[..state.len() / 2]), Err(StateError::Corrupt));
    assert_eq!(console.load_state(b"PIPD"), Err(StateError::NotAState));
    assert_eq!(console.state_hash(), hash);
}
