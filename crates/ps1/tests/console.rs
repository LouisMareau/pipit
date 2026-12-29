//! A whole console: loading programs, printing, stopping and save states. The
//! programs are written here, opcode by opcode.

use pipit_mips::Bus as _;
use pipit_ps1::gpu::{Area, Blend, Command, Corner, Depth, Mask, Paint, Texture};
use pipit_ps1::{Card, ExeError, Interpreter, Ps1, Renderer, StateError, Stop, Vram};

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

fn beq(rs: u32, rt: u32, offset: i16) -> u32 {
    0x04 << 26 | rs << 21 | rt << 16 | u32::from(offset as u16)
}
fn andi(rt: u32, rs: u32, imm: u32) -> u32 {
    0x0C << 26 | rs << 21 | rt << 16 | imm
}
fn ori(rt: u32, rs: u32, imm: u32) -> u32 {
    0x0D << 26 | rs << 21 | rt << 16 | imm
}
fn or(rd: u32, rs: u32, rt: u32) -> u32 {
    rs << 21 | rt << 16 | rd << 11 | 0x25
}

/// Writes `value` to the device register at 1F800000h + `offset`, with 1F80h in
/// the upper half of r8.
fn set_register(offset: u32, value: u32) -> [u32; 3] {
    [lui(9, value >> 16), ori(9, 9, value & 0xFFFF), sw(9, 8, offset)]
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
    // The version is behind the four letters. 2 had no geometry coprocessor, and 3
    // was used for two forms: one had it, the other the controller port and cards.
    let mut older = state.clone();
    assert_eq!(older[4], 4);
    for version in [2, 3] {
        older[4] = version;
        let refused = Err(StateError::UnsupportedVersion(version.into()));
        assert_eq!(console.load_state(&older), refused);
    }
    assert_eq!(console.state_hash(), hash);
}

const DEVICES: u32 = 0x1F80;
const I_STAT: u32 = 0x1070;
const GPU_STATUS: u32 = 0x1814;

#[test]
fn a_program_that_waits_for_the_screen_gets_there() {
    // Vertical blanking, asked of the interrupt controller.
    let blank = [
        lui(8, DEVICES),
        lw(9, 8, I_STAT), // loop
        NOP,
        andi(9, 9, 1),
        beq(9, 0, -4),
        NOP,
        JR_RA,
        NOP,
    ];
    let mut console = Ps1::new(&program(&blank)).unwrap();
    assert_eq!(console.run(1_000_000), Stop::Returned);
    // Within the first field, of 566,121 cycles.
    assert!((100_000..566_121).contains(&console.machine.cpu.clock));

    // An odd line, which is the sign of the graphics status, and then an even one.
    let lines = [
        lui(8, DEVICES),
        lw(9, 8, GPU_STATUS), // loop
        lui(10, 0x8000),
        0x24 | 9 << 21 | 10 << 16 | 9 << 11, // and
        beq(9, 0, -4),
        NOP,
        lw(9, 8, GPU_STATUS), // loop
        NOP,
        0x24 | 9 << 21 | 10 << 16 | 9 << 11,
        bne(9, 0, -4),
        NOP,
        JR_RA,
        NOP,
    ];
    let mut console = Ps1::new(&program(&lines)).unwrap();
    assert_eq!(console.run(1_000_000), Stop::Returned);
}

#[test]
fn vertical_blanking_interrupts_the_processor() {
    // Switched on, and `b .`: nobody handles it, so the program stops there.
    let code = [&[lui(8, DEVICES)][..], &set_register(0x1074, 1), &[0x1000_FFFF, NOP]].concat();
    let mut console = Ps1::new(&program(&code)).unwrap();
    let stop = console.run(1_000_000);
    assert!(matches!(stop, Stop::Exception { code: 0, .. }), "{stop:?}");
}

/// Has at the same time: a list of 8 nodes on its way to the graphics chip, 40
/// words in windows of 4 on their way to the sound chip, and a counter that
/// interrupts every 102 cycles. Meanwhile it adds up what it sees, 60 times.
fn busy_program() -> Vec<u8> {
    const NODES: u32 = 0x0001_2000;
    let mut code = vec![lui(8, DEVICES)];
    // The nodes: two settings for the graphics chip each.
    code.extend([lui(12, 0x8001), lui(13, 0xE100)]);
    for node in 0..8 {
        let next = if node == 7 { 0x00FF_FFFF } else { NODES + 16 * (node + 1) };
        let at = 0x2000 + 16 * node;
        code.extend([lui(9, 0x200 | next >> 16), ori(9, 9, next & 0xFFFF), sw(9, 12, at)]);
        code.extend([addiu(9, 13, node as i16), sw(9, 12, at + 4), sw(9, 12, at + 8)]);
    }
    for (offset, value) in [
        (0x1814, 0x0400_0002),                 // the graphics chip wants data
        (0x10F0, 1 << 11 | 1 << 19),           // channels 2 and 4 on
        (0x10F4, 1 << 23 | 1 << 20 | 1 << 18), // and their interrupts
        (0x1128, 100),                         // counter 2: target
        (0x1124, 1 << 3 | 1 << 4 | 1 << 6),    // reset and interrupt there, for ever
        (0x10A0, NODES),                       // channel 2
        (0x10C0, NODES),                       // channel 4
        (0x10C4, 40),
        (0x10C8, 0x0100_0101 | 2 << 16 | 4 << 20),
        (0x10A8, 0x0100_0401),
    ] {
        code.extend(set_register(offset, value));
    }
    // Only the counter's interrupt is acknowledged: another may come just before.
    code.extend([addiu(12, 0, !(1 << 6)), addiu(17, 0, 60)]);
    code.extend([
        lw(9, 8, I_STAT), // loop
        lw(10, 8, 0x1120),
        or(11, 11, 9),
        addu(16, 16, 10),
        sw(12, 8, I_STAT),
        addiu(17, 17, -1),
        bne(17, 0, -7),
        addu(16, 16, 9),
        JR_RA,
        NOP,
    ]);
    program(&code)
}

#[test]
fn a_run_restored_among_transfers_and_interrupts_continues_the_same() {
    let file = busy_program();
    let mut whole = Ps1::new(&file).unwrap();
    assert_eq!(whole.run(PLENTY), Stop::Returned);
    let end = whole.state_hash();
    assert_eq!(whole.machine.cpu.gpr[11], 1 << 3 | 1 << 6, "both interrupts came");

    let mut console = Ps1::new(&file).unwrap();
    let mut restored = Ps1::new(&file).unwrap();
    let (mut in_list, mut in_burst, mut interrupts) = (0, 0, 0);
    let mut asked = false;
    while console.step().is_none() {
        let state = console.save_state();
        restored.load_state(&state).unwrap();
        // Only this copy is looked at, because reading a device can change it.
        let bus = &mut restored.machine.bus;
        let clock = console.machine.cpu.clock;
        let mut read = |offset| bus.read(&mut { clock }, 0x1F80_0000 + offset, 4).unwrap();
        let running = |control: u32| control & 1 << 24 != 0;
        let list = running(read(0x10A8)) && read(0x10A0) != 0x1_2000;
        let burst = running(read(0x10C8)) && read(0x10C4) != 40;
        let now = read(I_STAT) & 1 << 6 != 0;
        in_list += u32::from(list);
        in_burst += u32::from(burst);
        interrupts += u32::from(now && !asked);
        asked = now;
        if list || burst || interrupts < 4 {
            restored.load_state(&state).unwrap();
            assert_eq!(restored.run(PLENTY), Stop::Returned);
            assert_eq!(restored.state_hash(), end, "saved at {clock}");
        }
    }
    assert!(in_list > 5 && in_burst > 5 && interrupts > 3, "{in_list} {in_burst} {interrupts}");
}

const GPU_DATA: u32 = 0x1810;

/// Sends `words` to the graphics chip's data port.
fn draw(words: &[u32]) -> Vec<u32> {
    words.iter().flat_map(|&word| set_register(GPU_DATA, word)).collect()
}

/// Puts `words` into RAM from 80010000h + `at`, with 8001h in the upper half of
/// r12.
fn put_words(at: u32, words: &[u32]) -> Vec<u32> {
    let store = |(i, word): (u32, &u32)| {
        [lui(9, word >> 16), ori(9, 9, word & 0xFFFF), sw(9, 12, at + 4 * i)]
    };
    (0..).zip(words).flat_map(store).collect()
}

/// Has the channel to the graphics chip run and waits for its end.
fn transfer(address: u32, length: u32, control: u32) -> Vec<u32> {
    let mut code: Vec<u32> = [(0x10A0, address), (0x10A4, length), (0x10A8, control)]
        .into_iter()
        .flat_map(|(offset, value)| set_register(offset, value))
        .collect();
    code.extend([
        lw(9, 8, 0x10A8), // loop
        lui(10, 0x0100),
        0x24 | 9 << 21 | 10 << 16 | 9 << 11, // and
        bne(9, 0, -4),
        NOP,
    ]);
    code
}

fn at(x: u32, y: u32) -> u32 {
    y << 16 | x
}

/// Keeps the list and draws nothing.
#[derive(Default)]
struct Recorder(Vec<Command>);

impl Renderer for Recorder {
    fn draw(&mut self, _: &mut Vram, command: &Command) {
        self.0.push(command.clone());
    }
}

/// Every kind of drawing, sent by a program, comes to the renderer as plain data,
/// and video memory changes in no other way.
#[test]
fn drawing_reaches_the_renderer_as_a_list_only() {
    let code = [
        &[lui(8, DEVICES)][..],
        &draw(&[
            0xE100_0000 | 1 << 5 | 1 << 9, // blend by adding, and dither
            0xE300_0000 | 2 << 10 | 1,
            0xE400_0000 | 200 << 10 | 300,
            0xE500_0000 | 10,
            0xE600_0001,
            0x02F8_0000, // fill
            at(16, 1),
            at(16, 3),
            0x2A00_00FF, // a semi-transparent shape with four corners
            at(0, 0),
            at(8, 0),
            at(0, 8),
            at(8, 8),
            0x4000_FF00, // a line
            at(0, 0),
            at(5, 5),
            0x6500_0000, // a rectangle with a raw texture
            at(20, 20),
            0x0040_0201,
            at(7, 9),
            0x8000_0000, // a copy
            at(1, 2),
            at(3, 4),
            at(5, 6),
            0xA000_0000, // an upload
            at(40, 41),
            at(2, 1),
            0x7FFF_1234,
        ]),
        &[JR_RA, NOP],
    ]
    .concat();
    let mut console = Ps1::with_parts(&program(&code), Interpreter, Recorder::default()).unwrap();
    assert_eq!(console.run(PLENTY), Stop::Returned);
    assert!(console.vram().bytes().iter().all(|&byte| byte == 0));

    let mask = Mask { set: true, keep: false };
    let plain = Paint {
        area: Area { left: 1, top: 2, right: 300, bottom: 200 },
        texture: None,
        blend: None,
        dither: false,
        mask,
    };
    let corner = |x, y, color| Corner { x: x + 10, y, color, texel: [0; 2] };
    let red = |x, y| corner(x, y, [255, 0, 0]);
    let green = |x, y| corner(x, y, [0, 255, 0]);
    let added = Paint { blend: Some(Blend::Add), ..plain };
    let texture = Texture {
        page: [0, 0],
        depth: Depth::Four,
        table: [0, 1],
        clear: [0; 2],
        set: [0; 2],
        raw: true,
    };
    let expected = [
        Command::Fill { x: 16, y: 1, width: 16, height: 3, color: 0x7C00 },
        Command::Triangle {
            corners: [red(0, 0), red(8, 0), red(0, 8)],
            shaded: false,
            paint: added,
        },
        Command::Triangle {
            corners: [red(8, 0), red(0, 8), red(8, 8)],
            shaded: false,
            paint: added,
        },
        Command::Line { ends: [green(0, 0), green(5, 5)], paint: Paint { dither: true, ..plain } },
        Command::Rectangle {
            at: Corner { texel: [1, 2], ..corner(20, 20, [0; 3]) },
            width: 7,
            height: 9,
            flip: [false; 2],
            paint: Paint { texture: Some(texture), ..plain },
        },
        Command::Copy { from: [1, 2], to: [3, 4], width: 5, height: 6, mask },
        Command::Write { x: 40, y: 41, pixels: vec![0x1234, 0x7FFF], mask },
    ];
    assert_eq!(console.renderer.0, expected);
}

/// Draws with a linked list, sends a picture of 4 x 2 pixels in blocks, and reads
/// 16 x 2 pixels back into RAM in blocks.
fn transferring_program() -> Vec<u8> {
    let code = [
        &[lui(8, DEVICES), lui(12, 0x8001)][..],
        // Two nodes: a red fill, and a green pixel.
        &put_words(0x2000, &[0x0301_2010, 0x0200_00F8, 0, at(16, 2)]),
        &put_words(0x2010, &[0x02FF_FFFF, 0x6800_F800, at(2, 1)]),
        &put_words(0x2100, &[0x0002_0001, 0x0004_0003, 0x0006_0005, 0x0008_0007]),
        &set_register(0x10F0, 1 << 11),
        &draw(&[0xE400_0000 | 511 << 10 | 1023]),
        &set_register(GPU_STATUS, 0x0400_0002),
        &transfer(0x1_2000, 0, 0x0100_0401),
        &draw(&[0xA000_0000, at(4, 0), at(4, 2)]),
        &transfer(0x1_2100, 2 << 16 | 2, 0x0100_0201),
        &draw(&[0xC000_0000, 0, at(16, 2)]),
        &set_register(GPU_STATUS, 0x0400_0003),
        &transfer(0x1_2200, 2 << 16 | 8, 0x0100_0200),
        &[JR_RA, NOP],
    ]
    .concat();
    program(&code)
}

#[test]
fn transfers_draw_and_read_back_what_was_drawn() {
    let mut console = Ps1::new(&transferring_program()).unwrap();
    assert_eq!(console.run(PLENTY), Stop::Returned);
    let mut expected = [[0x1F; 16]; 2];
    expected[1][2] = 0x1F << 5;
    expected[0][4..8].copy_from_slice(&[1, 2, 3, 4]);
    expected[1][4..8].copy_from_slice(&[5, 6, 7, 8]);
    let read: Vec<u16> = console.machine.bus.ram[0x1_2200..0x1_2240]
        .chunks(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    assert_eq!(read, expected.concat());
    let vram = console.vram();
    let drawn = [0, 1].map(|y| std::array::from_fn(|x| vram.get(x as u32, y)));
    assert_eq!(drawn, expected);
}

#[test]
fn a_run_restored_while_pictures_are_under_way_continues_the_same() {
    // An upload of 3 x 3 pixels, which ends with half a word, a line of many
    // points, and a picture read back, all through the port.
    let code = [
        &[lui(8, DEVICES)][..],
        &draw(&[0xE400_0000 | 511 << 10 | 1023, 0xA000_0000, at(1, 1), at(3, 3)]),
        &draw(&[0x0002_0001, 0x0004_0003, 0x0006_0005, 0x0008_0007, 9]),
        &draw(&[0x5800_00FF, at(0, 8), 0xFF00, at(6, 8), 0xFF_0000, at(6, 12), 0x5555_5555]),
        &draw(&[0xC000_0000, at(1, 1), at(3, 3)]),
        &[lw(16, 8, GPU_DATA), lw(17, 8, GPU_DATA), lw(18, 8, GPU_DATA)],
        &[lw(19, 8, GPU_DATA), lw(20, 8, GPU_DATA), JR_RA, NOP],
    ]
    .concat();
    let file = program(&code);
    let mut whole = Ps1::new(&file).unwrap();
    assert_eq!(whole.run(PLENTY), Stop::Returned);
    let gpr = &whole.machine.cpu.gpr;
    assert_eq!(gpr[16..21], [0x0002_0001, 0x0004_0003, 0x0006_0005, 0x0008_0007, 9]);
    assert_eq!(
        [(1, 1), (3, 3), (0, 8), (6, 12)].map(|(x, y)| whole.vram().get(x, y)),
        [1, 9, 0x1F, 0x1F << 10]
    );
    let end = whole.state_hash();

    let mut console = Ps1::new(&file).unwrap();
    let mut restored = Ps1::new(&file).unwrap();
    // Behind every word: three instructions send one.
    while console.run(3) == Stop::Limit {
        restored.load_state(&console.save_state()).unwrap();
        assert_eq!(restored.run(PLENTY), Stop::Returned);
        let saved = console.machine.cpu.instructions;
        assert!(restored.state_hash() == end, "saved after {saved} instructions");
    }
}

/// The stand-in for the BIOS brings an interrupt to the block of registers a
/// program gave it, and the program goes on as if nothing had been.
#[test]
fn an_interrupt_goes_to_the_program_and_back() {
    const BLOCK: u32 = 0x2000;
    const NOTES: u32 = 0x2100;
    let main = [
        &[lui(8, DEVICES), lui(12, 0x8001), addu(18, 31, 0)][..],
        // Go on at 80010800h, with a stack and s0 (r16) of its own.
        &put_words(BLOCK, &[LOAD + 0x800, 0x8001_8000, 0, 77]),
        &[ori(4, 12, BLOCK), addiu(10, 0, 0xB0)],
        &[0x0140_F809, addiu(9, 0, 0x19)], // jalr r10
        &set_register(0x1074, 1),
        // r16 and r17 count together until the handler has left its note.
        &[
            addiu(16, 16, 1), // loop
            addiu(17, 17, 1),
            lw(11, 12, NOTES),
            NOP,
            beq(11, 0, -5),
            NOP,
            jr(18),
            NOP,
        ],
    ]
    .concat();
    let handler = [
        lui(8, DEVICES),
        lui(12, 0x8001),
        addiu(9, 0, !1),
        sw(9, 8, I_STAT),
        sw(16, 12, NOTES),
        sw(29, 12, NOTES + 4),
        addiu(17, 0, 0),
        addiu(18, 0, 0),
        addiu(10, 0, 0xB0),
        jr(10),
        addiu(9, 0, 0x17),
    ];
    let mut code = main;
    assert!(code.len() <= 0x200);
    code.resize(0x200, NOP);
    code.extend(handler);

    let mut console = Ps1::new(&program(&code)).unwrap();
    let stack = console.machine.cpu.gpr[29];
    assert_eq!(console.run(1_000_000), Stop::Returned);
    let word = |at| console.machine.bus.peek_word(LOAD + at).unwrap();
    assert_eq!((word(NOTES), word(NOTES + 4)), (77, 0x8001_8000));
    let gpr = &console.machine.cpu.gpr;
    assert_eq!((gpr[16], gpr[29], gpr[12]), (gpr[17], stack, 0x8001_0000));
    assert!(gpr[16] > 1000, "{}", gpr[16]);
}

/// Gives the geometry coprocessor writes and four commands in each of `rounds` rounds
/// while counter 2 interrupts every 300 to 363 cycles. The results add up in r16.
fn geometry_program(rounds: i16) -> Vec<u8> {
    const BLOCK: u32 = 0x2000;
    /// Where it keeps r16 to r18, which whoever started it wants back.
    const KEPT: u32 = 0x3000;
    let main = [
        &[
            lui(12, 0x8001),
            sw(16, 12, KEPT),
            sw(17, 12, KEPT + 4),
            sw(18, 12, KEPT + 8),
            addu(18, 31, 0),
        ][..],
        &put_words(BLOCK, &[LOAD + 0x800, 0x8001_8000]),
        &[ori(4, 12, BLOCK), addiu(10, 0, 0xB0)],
        &[0x0140_F809, addiu(9, 0, 0x19)],   // jalr r10
        &[lui(8, DEVICES), lui(12, 0x8001)], // a call may change them
        &set_register(0x1074, 1 << 6),
        &set_register(0x1128, 300),
        &set_register(0x1124, 1 << 3 | 1 << 4 | 1 << 6),
        &[
            addiu(17, 0, rounds),
            0x4891_4800, // loop: MTC2 r17, IR1
            0x4A00_0028, // SQR, which still sees the IR1 before
            0x4891_5000, // MTC2 r17, IR2
            0x4A00_0028, // SQR, three times: each waits for the one before, so
            0x4A00_0028, // most interrupts come in front of one
            0x4A00_0028,
            0x480B_C800, // MFC2 r11, MAC1
            0x480D_D000, // MFC2 r13, MAC2
            addu(16, 16, 11),
            addiu(17, 17, -1),
            bne(17, 0, -11),
            addu(16, 16, 13),
            addu(31, 18, 0),
            lw(16, 12, KEPT),
            lw(17, 12, KEPT + 4),
            lw(18, 12, KEPT + 8),
            JR_RA,
            NOP,
        ],
    ]
    .concat();
    let handler = [
        lui(8, DEVICES),
        addiu(9, 0, !(1 << 6)),
        sw(9, 8, I_STAT),
        // Never the same time to the next one, or they all come at one place.
        lui(10, 0x8001),
        lw(9, 10, KEPT + 12),
        NOP,
        addiu(9, 9, 5),
        sw(9, 10, KEPT + 12),
        andi(9, 9, 63),
        addiu(9, 9, 300),
        sw(9, 8, 0x1128),
        addiu(10, 0, 0xB0),
        jr(10),
        addiu(9, 0, 0x17),
    ];
    let mut code = main;
    assert!(code.len() <= 0x200);
    code.resize(0x200, NOP);
    code.extend(handler);
    program(&code)
}

#[test]
fn a_command_that_is_interrupted_runs_once() {
    // On the test scaffolding, and on Pipit's own BIOS (PSF-2114).
    for new in [Ps1::new, Ps1::with_bios] {
        interrupted_commands_run_once(new(&geometry_program(3000)).unwrap());
    }
}

fn interrupted_commands_run_once(mut console: Ps1) {
    let mut on_a_command = 0;
    let mut commands = 0;
    loop {
        let stop = console.step();
        // An interrupt that let the command it came in front of run first.
        let cpu = &console.machine.cpu;
        let ran = cpu.gte.commands != commands;
        commands = cpu.gte.commands;
        on_a_command += u32::from(ran && cpu.pc == 0x8000_0080);
        if let Some(stop) = stop {
            assert_eq!(stop, Stop::Returned);
            break;
        }
    }
    assert!(on_a_command > 10, "{on_a_command}");
    assert_eq!(commands, 4 * 3000);
}

#[test]
fn a_run_restored_during_commands_and_writes_continues_the_same() {
    let file = geometry_program(40);
    let mut whole = Ps1::new(&file).unwrap();
    assert_eq!(whole.run(PLENTY), Stop::Returned);
    let end = whole.state_hash();

    let mut console = Ps1::new(&file).unwrap();
    let mut restored = Ps1::new(&file).unwrap();
    let mut both = 0;
    while console.step().is_none() {
        let cpu = &console.machine.cpu;
        let (written, busy) = (cpu.gte.pending_count > 0, cpu.gte.ready_at > cpu.clock);
        if written || busy {
            both += u32::from(written && busy);
            restored.load_state(&console.save_state()).unwrap();
            assert_eq!(restored.state_hash(), console.state_hash());
            assert_eq!(restored.run(PLENTY), Stop::Returned);
            assert_eq!(restored.state_hash(), end, "saved at {}", console.machine.cpu.clock);
        }
    }
    assert!(both > 40, "{both}");
}

const WHOLE_AREA: u32 = 0xE400_0000 | 511 << 10 | 1023;
const IDLE: u32 = 1 << 26;

/// A list of three nodes with a large rectangle each, and when that is through
/// one more from the processor, with more dots behind it than can wait.
fn drawing_program() -> Vec<u8> {
    let node =
        |next: u32, color: u32, y| [3 << 24 | next, 0x6000_0000 | color, at(0, y), at(100, 40)];
    let mut dots = vec![0x6000_00FF, at(0, 200), at(100, 40)];
    dots.extend((0..20).flat_map(|x| [0x6800_FFFF, at(x, 220)]));
    let code = [
        &[lui(8, DEVICES), lui(12, 0x8001)][..],
        &put_words(0x2000, &node(0x1_2010, 0xF8, 0)),
        &put_words(0x2010, &node(0x1_2020, 0xF800, 40)),
        &put_words(0x2020, &node(0x00FF_FFFF, 0xF8_0000, 80)),
        &set_register(0x10F0, 1 << 11),
        &draw(&[WHOLE_AREA]),
        &set_register(GPU_STATUS, 0x0400_0002),
        &transfer(0x1_2000, 0, 0x0100_0401),
        &draw(&dots),
        &[JR_RA, NOP],
    ]
    .concat();
    program(&code)
}

/// Reads a device register that reading does not change, without taking time.
fn look(console: &mut Ps1, offset: u32) -> u32 {
    let mut clock = console.machine.cpu.clock;
    console.machine.bus.read(&mut clock, 0x1F80_0000 + offset, 4).unwrap()
}

#[test]
fn a_run_restored_while_drawing_continues_the_same() {
    let file = drawing_program();
    let mut whole = Ps1::new(&file).unwrap();
    assert_eq!(whole.run(PLENTY), Stop::Returned);
    let end = whole.state_hash();
    let picture = [(0, 0), (99, 40), (0, 119), (99, 239), (19, 220), (20, 220)];
    assert_eq!(
        picture.map(|(x, y)| whole.vram().get(x, y)),
        [0x1F, 0x3E0, 0x7C00, 0x1F, 0x3FF, 0x1F],
        "every dot is there"
    );

    let mut console = Ps1::new(&file).unwrap();
    let mut restored = Ps1::new(&file).unwrap();
    // Points at which it draws, a node waits for that, and the processor waited.
    let (mut drawing, mut waiting, mut stalls) = (0, 0, 0);
    let mut clock = 0;
    while console.run(1) == Stop::Limit {
        let state = console.save_state();
        restored.load_state(&state).unwrap();
        let busy = look(&mut restored, GPU_STATUS) & IDLE == 0;
        let list = look(&mut restored, 0x10A8) & 1 << 24 != 0;
        let stalled = console.machine.cpu.clock - clock > 1000;
        clock = console.machine.cpu.clock;
        drawing += u32::from(busy);
        waiting += u32::from(busy && list);
        stalls += u32::from(stalled && !list);
        // The wait for the list is a long loop: a few of its turns will do.
        if busy && waiting % 40 < 7 || stalled {
            restored.load_state(&state).unwrap();
            assert_eq!(restored.run(PLENTY), Stop::Returned);
            assert!(restored.state_hash() == end, "saved at {clock}");
        }
    }
    assert!(drawing > 100 && waiting > 100 && stalls > 0, "{drawing} {waiting} {stalls}");
}

#[test]
fn a_node_waits_until_the_one_before_is_drawn() {
    let mut console = Ps1::new(&drawing_program()).unwrap();
    // When each node was fetched: the address moves on.
    let mut fetched = Vec::new();
    let mut address = 0;
    while fetched.len() < 4 && console.run(1) == Stop::Limit {
        let now = look(&mut console, 0x10A0);
        if now != address {
            address = now;
            fetched.push((now, console.machine.cpu.clock));
        }
    }
    let addresses: Vec<u32> = fetched.iter().map(|&(address, _)| address).collect();
    assert_eq!(addresses, [0x1_2000, 0x1_2010, 0x1_2020, 0x00FF_FFFF]);
    for pair in fetched[1..].windows(2) {
        // At least a quarter of a cycle for each of the 4,000 pixels.
        assert!(pair[1].1 - pair[0].1 > 1000, "{fetched:?}");
    }
}

/// Shows a red corner in a picture of the given mode and range of rows, and stays.
fn showing_program(mode: u32, rows: u32) -> Vec<u8> {
    let code = [
        &[lui(8, DEVICES)][..],
        &draw(&[WHOLE_AREA, 0x6000_00FF, at(64, 32), at(8, 4)]),
        &[0x0300_0000, 0x0500_0000 | 32 << 10 | 64, 0x06C6_0260, 0x0700_0000 | rows, mode]
            .iter()
            .flat_map(|&word| set_register(GPU_STATUS, word))
            .collect::<Vec<_>>(),
        &[0x1000_FFFF, NOP],
    ]
    .concat();
    program(&code)
}

#[test]
fn both_rates_show_their_picture_at_their_pace() {
    let red = 0xFFFF_0000;
    for (mode, rows, size, rate, cycles) in [
        (0x0800_0001, 256 << 10 | 16, (320, 240), 59.8, 566_121),
        (0x0800_0009, 307 << 10 | 19, (320, 288), 49.8, 680_823),
    ] {
        let mut console = Ps1::new(&showing_program(mode, rows)).unwrap();
        for _ in 0..3 {
            assert_eq!(console.run_frame(), None);
        }
        let picture = console.picture();
        assert_eq!((picture.width, picture.height), size);
        let pixel = |x: usize, y: usize| picture.pixels[y * 320 + x];
        assert_eq!(
            [(0, 0), (7, 3), (8, 0), (0, 4)].map(|(x, y)| pixel(x, y)),
            [red, red, 0xFF00_0000, 0xFF00_0000]
        );
        assert!((console.frame_rate() - rate).abs() < 0.1, "{}", console.frame_rate());

        // A second of frames lasts a second, and interrupts once in each.
        let start = console.machine.cpu.clock;
        let frames = console.frame_rate().round() as u64;
        (0..frames).for_each(|_| _ = console.run_frame());
        let lasted = console.machine.cpu.clock - start;
        assert!(lasted.abs_diff(frames * cycles) < 100, "{lasted}");

        // The same as going one instruction at a time.
        let mut slow = Ps1::new(&showing_program(mode, rows)).unwrap();
        while slow.machine.cpu.instructions < console.machine.cpu.instructions {
            slow.step();
        }
        assert!(slow.state_hash() == console.state_hash());

        // A restored console shows the picture at once.
        let mut restored = Ps1::new(&showing_program(mode, rows)).unwrap();
        restored.load_state(&console.save_state()).unwrap();
        assert_eq!(restored.picture(), console.picture());
    }
}

#[test]
fn a_frame_always_ends() {
    // The rows end below the last line, so vertical blanking never begins.
    let mut console = Ps1::new(&showing_program(0x0800_0001, 1000 << 10 | 16)).unwrap();
    (0..4).for_each(|_| assert_eq!(console.run_frame(), None));
    assert_eq!(console.picture().pixels[0], 0xFFFF_0000);

    let mut ended = Ps1::new(&program(&[JR_RA, NOP])).unwrap();
    assert_eq!(ended.run_frame(), Some(Stop::Returned));
    assert_eq!(ended.run_frame(), Some(Stop::Returned));
}

/// Where the program below has what it sends, and where it puts the answers.
const SENT: u32 = LOAD + 0x400;
const ANSWERS: u32 = LOAD + 0x800;
/// More than any exchange takes.
const LONG: u64 = 1_000_000;

/// Selects the first slot and sends `bytes`, each after the `/ACK` for the one
/// before. It returns after the last, which gets none (PSF-3009).
fn exchange_program(bytes: &[u8]) -> Vec<u8> {
    // Send, select and interrupt on `/ACK`, with the usual speed and mode
    // (PSF-3004 to PSF-3006).
    const SETTINGS: u32 = 0x1003 << 16 | 0x0D;
    const CLEAR: u32 = 1 << 4 << 16;
    let lbu = |rt: u32, rs: u32, offset: u32| 0x24 << 26 | rs << 21 | rt << 16 | offset;
    let sb = |rt: u32, rs: u32, offset: u32| 0x28 << 26 | rs << 21 | rt << 16 | offset;
    let mut code = vec![lui(8, DEVICES)];
    code.extend(set_register(0x104C, 0x88 << 16));
    code.extend(set_register(0x1048, SETTINGS));
    code.extend([lui(13, (SETTINGS | CLEAR) >> 16), ori(13, 13, SETTINGS & 0xFFFF)]);
    code.extend([lui(17, SENT >> 16), ori(17, 17, SENT & 0xFFFF)]);
    code.extend([
        addiu(18, 0, bytes.len() as i16),
        lbu(9, 17, 0), //  0: the next byte
        addiu(18, 18, -1),
        sb(9, 8, 0x1040),
        lw(10, 8, 0x1044), //  3: until an answer is there
        NOP,
        andi(10, 10, 1 << 1),
        beq(10, 0, -4),
        NOP,
        lbu(11, 8, 0x1040),
        NOP,
        sb(11, 17, ANSWERS - SENT),
        beq(18, 0, 10), // 11: to the end
        addiu(17, 17, 1),
        lw(10, 8, 0x1044), // 13: until the request is there and `/ACK` high again
        NOP,
        andi(10, 10, 1 << 9 | 1 << 7),
        addiu(10, 10, -(1 << 9)),
        bne(10, 0, -5),
        NOP,
        sw(13, 8, 0x1048),
        beq(0, 0, -21), // 20: to the next byte
        NOP,
        JR_RA, // 22
        NOP,
    ]);
    code.resize((SENT - LOAD) as usize / 4, NOP);
    code.extend(bytes.chunks(4).map(|chunk| {
        let mut word = [0; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        u32::from_le_bytes(word)
    }));
    program(&code)
}

fn answers(console: &Ps1, count: usize) -> Vec<u8> {
    (0..count as u32).map(|i| console.machine.bus.peek(ANSWERS + i).unwrap()).collect()
}

const READ_PAD: [u8; 5] = [0x01, 0x42, 0, 0, 0];

fn read_sector(sector: u16) -> Vec<u8> {
    let [high, low] = sector.to_be_bytes();
    let mut bytes = vec![0x81, 0x52, 0, 0, high, low];
    bytes.resize(140, 0);
    bytes
}

fn write_sector(sector: u16, data: &[u8; 128]) -> Vec<u8> {
    let [high, low] = sector.to_be_bytes();
    let checksum = data.iter().fold(high ^ low, |sum, byte| sum ^ byte);
    [&[0x81, 0x57, 0, 0, high, low], &data[..], &[checksum, 0, 0, 0]].concat()
}

fn sector_data() -> [u8; 128] {
    std::array::from_fn(|i| 0xC0 ^ i as u8)
}

/// PSF-3101, PSF-3103, PSF-3104.
#[test]
fn a_program_reads_the_pad() {
    let mut console = Ps1::new(&exchange_program(&READ_PAD)).unwrap();
    // Up and square.
    console.set_keys(0, 1 << 4 | 1 << 15);
    assert_eq!(console.run(LONG), Stop::Returned);
    assert_eq!(answers(&console, 5)[1..], [0x41, 0x5A, 0xEF, 0x7F]);

    // Without a pad no `/ACK` comes, and this program waits for it for ever.
    let mut console = Ps1::new(&exchange_program(&READ_PAD)).unwrap();
    console.plug_pad(0, false);
    console.set_keys(0, 0xFFFF);
    assert_eq!(console.run(LONG), Stop::Limit);
    assert_eq!(answers(&console, 2), [0xFF, 0], "nothing after the address");
}

/// PSF-4001, PSF-4003.
#[test]
fn a_card_goes_from_one_console_to_another() {
    let mut console = Ps1::new(&exchange_program(&write_sector(0x40, &sector_data()))).unwrap();
    assert_eq!(console.save_data().unwrap(), Card::formatted().bytes());
    assert_eq!(console.run(LONG), Stop::Returned);
    assert_eq!(answers(&console, 138)[137], 0x47, "good");
    assert!(console.take_save_dirty());
    assert!(!console.take_save_dirty());
    let save = console.save_data().unwrap().to_vec();

    let mut other = Ps1::new(&exchange_program(&read_sector(0x40))).unwrap();
    assert!(!other.load_save_data(&save[1..]), "not the size of a card");
    assert!(other.load_save_data(&save));
    assert_eq!(other.run(LONG), Stop::Returned);
    assert_eq!(answers(&other, 138)[10..], sector_data());
    assert!(!other.take_save_dirty(), "it was only read");
}

/// A pad read, a sector read and a sector write, restored at many points of each.
#[test]
fn a_run_restored_in_the_middle_of_an_exchange_continues_the_same() {
    let (read, write) = (read_sector(0), write_sector(0x3FF, &sector_data()));
    for (bytes, stride) in [(&READ_PAD[..], 53), (&read[..], 1511), (&write[..], 1511)] {
        let file = exchange_program(bytes);
        let mut whole = Ps1::new(&file).unwrap();
        whole.set_keys(0, 0x1234);
        assert_eq!(whole.run(LONG), Stop::Returned);
        let end = whole.state_hash();

        let mut console = Ps1::new(&file).unwrap();
        console.set_keys(0, 0x1234);
        let mut restored = Ps1::new(&file).unwrap();
        let mut points = 0;
        while console.run(stride) == Stop::Limit {
            points += 1;
            restored.load_state(&console.save_state()).unwrap();
            assert_eq!(restored.run(LONG), Stop::Returned);
            assert_eq!(restored.state_hash(), end, "saved at point {points}");
        }
        assert!(points > 10, "{points}");
    }
}

#[test]
fn a_state_with_another_card_has_to_be_written_back() {
    let mut console = Ps1::new(&exchange_program(&write_sector(0x40, &sector_data()))).unwrap();
    let before = console.save_state();
    console.run(LONG);
    console.take_save_dirty();
    console.load_state(&before).unwrap();
    assert!(console.save_data().unwrap() == Card::formatted().bytes());
    assert!(console.take_save_dirty());
    console.load_state(&before).unwrap();
    assert!(!console.take_save_dirty(), "the same content");
}

/// A made-up image in place of a BIOS, of Pipit's own making like everything here:
/// it runs a little code low in RAM, which jumps to where programs begin. The rest
/// is filled with `FILLING`.
fn made_up_bios(start: &[u32]) -> Vec<u8> {
    let mut image: Vec<u8> = start.iter().flat_map(|word| word.to_le_bytes()).collect();
    image.extend(FILLING.iter().cycle().take(BIOS_SIZE - image.len()));
    image
}

const BIOS_SIZE: usize = 512 << 10;
const FILLING: &[u8; 16] = b"made up by Pipit";

fn jumping_bios() -> Vec<u8> {
    made_up_bios(&[
        lui(16, 0x8000),
        lui(9, 0x8003),
        lui(10, jr(9) >> 16),
        ori(10, 10, jr(9) & 0xFFFF),
        sw(10, 16, 0x600),
        sw(0, 16, 0x604),
        ori(11, 16, 0x600),
        jr(11),
        addiu(31, 0, 0x123),
    ])
}

/// PSF-1007, PSF-1009, PSF-1017.
#[test]
fn an_own_bios_runs_and_then_the_program() {
    // `b .` at the end.
    let file = program(&[addiu(2, 0, 5), 0x1000_FFFF, NOP]);
    let image = jumping_bios();
    let mut console = Ps1::with_own_bios(&file, &image).unwrap();
    assert_eq!(console.machine.cpu.pc, 0xBFC0_0000);
    // Nine instructions in the ROM and two low in RAM.
    assert_eq!(console.run(11), Stop::Limit);
    assert_eq!(console.machine.cpu.pc, 0x8003_0000);
    assert_eq!(console.machine.bus.peek_word(LOAD), Some(0), "not in place yet");

    assert_eq!(console.run(1), Stop::Limit);
    let cpu = &console.machine.cpu;
    assert_eq!((cpu.pc, cpu.gpr[2]), (LOAD + 4, 5), "its first instruction ran");
    assert_eq!((cpu.gpr[28], cpu.gpr[29], cpu.gpr[31]), (0x1234, 0x801F_FF10, 0x123));
    assert_eq!(console.run(100), Stop::Limit);
}

#[test]
fn an_own_bios_run_restored_before_and_after_the_program_starts() {
    let file = program(&[addiu(2, 0, 5), 0x1000_FFFF, NOP]);
    let image = jumping_bios();
    let new = || Ps1::with_own_bios(&file, &image).unwrap();
    let mut whole = new();
    whole.run(30);
    let end = whole.state_hash();
    let mut console = new();
    for step in 1..30 {
        console.step();
        let state = console.save_state();
        assert!(!state.windows(FILLING.len()).any(|bytes| bytes == FILLING), "none of its bytes");
        let mut restored = new();
        restored.load_state(&state).unwrap();
        restored.run(30 - step);
        assert_eq!(restored.state_hash(), end, "saved after step {step}");
    }
    // The state belongs to this image.
    let state = console.save_state();
    assert!(Ps1::with_own_bios(&file, &made_up_bios(&[NOP])).unwrap().load_state(&state).is_err());
    assert!(Ps1::with_bios(&file).unwrap().load_state(&state).is_err());
    assert!(Ps1::new(&file).unwrap().load_state(&state).is_err());
}

#[test]
fn an_own_bios_has_one_size_and_no_way_into_pipit() {
    let file = program(&[JR_RA, NOP]);
    let image = jumping_bios();
    for size in [0, BIOS_SIZE - 1, BIOS_SIZE / 2] {
        let error = Ps1::with_own_bios(&file, &image[..size]).err();
        assert_eq!(error, Some(ExeError::NotABios { found: size }));
    }
    // The `break` with which Pipit's own BIOS ends a run is an exception here.
    let image = made_up_bios(&[0x9_1001 << 6 | 0x0D]);
    let mut console = Ps1::with_own_bios(&file, &image).unwrap();
    assert_eq!(console.step(), None);
    let cpu = &console.machine.cpu;
    assert_eq!((cpu.pc, cpu.epc), (0xBFC0_0180, 0xBFC0_0000));
}
