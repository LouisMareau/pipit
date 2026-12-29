//! The geometry coprocessor's registers, commands and flags.
//!
//! Every expected value here was worked out by hand from the rules in
//! `docs/research/ps1-3d-design.md`, section 2, with numbers chosen to make that
//! easy: 1000h is 1.0 in the matrices and in IR0, and a colour of 80h is 800h in MAC
//! and IR. None is copied from what Pipit printed. The wide check is ps1-tests
//! `gte/test-all`, which holds 50 recorded cases of each command.

use pipit_mips::gte::flag;
use pipit_mips::Gte;

/// Results shifted right by 12.
const SF: u32 = 1 << 19;
/// IR1 to IR3 not below 0.
const LM: u32 = 1 << 10;

// Data registers.
const VXY0: u32 = 0;
const VZ0: u32 = 1;
const VXY1: u32 = 2;
const VZ1: u32 = 3;
const VXY2: u32 = 4;
const VZ2: u32 = 5;
const RGBC: u32 = 6;
const OTZ: u32 = 7;
const IR0: u32 = 8;
const IR1: u32 = 9;
const SXY0: u32 = 12;
const SXY1: u32 = 13;
const SXY2: u32 = 14;
const SXYP: u32 = 15;
const SZ0: u32 = 16;
const SZ1: u32 = 17;
const SZ2: u32 = 18;
const SZ3: u32 = 19;
const RGB0: u32 = 20;
const MAC0: u32 = 24;
const MAC1: u32 = 25;
const IRGB: u32 = 28;
const ORGB: u32 = 29;
const LZCS: u32 = 30;
const LZCR: u32 = 31;

// Control registers, numbered from 32 here to tell them apart.
const RT: u32 = 32;
const TR: u32 = 32 + 5;
const LLM: u32 = 32 + 8;
const BK: u32 = 32 + 13;
const LCM: u32 = 32 + 16;
const FC: u32 = 32 + 21;
const OFX: u32 = 32 + 24;
const OFY: u32 = 32 + 25;
const H: u32 = 32 + 26;
const DQA: u32 = 32 + 27;
const DQB: u32 = 32 + 28;
const ZSF3: u32 = 32 + 29;
const ZSF4: u32 = 32 + 30;
const FLAG: u32 = 32 + 31;

fn read(gte: &Gte, reg: u32) -> u32 {
    gte.read(reg & 31, reg >= 32)
}

fn write(gte: &mut Gte, reg: u32, value: u32) {
    gte.write(reg & 31, reg >= 32, value);
}

fn with(registers: &[(u32, u32)]) -> Gte {
    let mut gte = Gte::new();
    for (reg, value) in registers {
        write(&mut gte, *reg, *value);
    }
    gte
}

/// Two signed halves, the low one first.
fn pair(low: i32, high: i32) -> u32 {
    (high as u32) << 16 | low as u32 & 0xFFFF
}

fn set_matrix(gte: &mut Gte, first: u32, m: [i32; 9]) {
    for i in 0..4 {
        write(gte, first + i, pair(m[2 * i as usize], m[2 * i as usize + 1]));
    }
    write(gte, first + 4, m[8] as u32);
}

fn set_three(gte: &mut Gte, first: u32, values: [i32; 3]) {
    for (i, value) in values.into_iter().enumerate() {
        write(gte, first + i as u32, value as u32);
    }
}

fn three(gte: &Gte, first: u32) -> [i32; 3] {
    [0, 1, 2].map(|i| read(gte, first + i) as i32)
}

const IDENTITY: [i32; 9] = [0x1000, 0, 0, 0, 0x1000, 0, 0, 0, 0x1000];
const COUNTING: [i32; 9] = [1, 2, 3, 4, 5, 6, 7, 8, 9];

// --- Registers ---

#[test]
fn registers_of_32_bits_keep_them_all() {
    let data = [0, 2, 4, 6, 12, 13, 14, 20, 21, 22, 23, 24, 25, 26, 27, 30];
    let narrow_control = [4, 12, 20, 26, 27, 29, 30, 31].map(|reg| reg + 32);
    let control = (32..64).filter(|reg| !narrow_control.contains(reg));
    for reg in data.into_iter().chain(control) {
        for value in [0x89AB_CDEF, 0x7654_3210] {
            assert_eq!(read(&with(&[(reg, value)]), reg), value, "register {reg}");
        }
    }
}

#[test]
fn registers_of_16_bits_extend_them() {
    // The Z of vectors, IR, the last matrix elements, H, DQA and the two factors.
    // H reads back signed too, although commands take it as unsigned.
    for reg in [1, 3, 5, 8, 9, 10, 11, 36, 44, 52, H, DQA, ZSF3, ZSF4] {
        assert_eq!(read(&with(&[(reg, 0x1234_8765)]), reg), 0xFFFF_8765, "register {reg}");
        assert_eq!(read(&with(&[(reg, 0xFFFF_1234)]), reg), 0x1234, "register {reg}");
    }
    for reg in [OTZ, SZ0, SZ1, SZ2, SZ3] {
        assert_eq!(read(&with(&[(reg, 0x1234_8765)]), reg), 0x8765, "register {reg}");
    }
}

#[test]
fn writing_sxyp_moves_the_queue_and_reading_it_does_not() {
    let gte = with(&[(SXY0, 1), (SXY1, 2), (SXY2, 3), (SXYP, 4)]);
    assert_eq!([SXYP, SXY0, SXY1, SXY2, SXYP].map(|reg| read(&gte, reg)), [4, 2, 3, 4, 4]);
}

#[test]
fn irgb_unpacks_into_ir_and_both_views_pack_it() {
    // Red 1, green 2, blue 1Fh; bit 15 is not used.
    let gte = with(&[(IRGB, 0xFFFF_8000 | 0x1F << 10 | 2 << 5 | 1)]);
    assert_eq!(three(&gte, IR1), [0x80, 0x100, 0xF80]);
    assert_eq!([IRGB, ORGB].map(|reg| read(&gte, reg)), [0x7C41; 2]);

    // Outside 0 to 1Fh the fields are limited, without a flag.
    let gte = with(&[(IR1, -1i32 as u32), (IR1 + 1, 0x7FFF), (IR1 + 2, 0xFF)]);
    assert_eq!([IRGB, ORGB].map(|reg| read(&gte, reg)), [0x1F << 5 | 1 << 10; 2]);
    assert_eq!(read(&gte, FLAG), 0);
}

#[test]
fn orgb_and_lzcr_cannot_be_written() {
    let gte = with(&[(IR1, 0x80), (LZCS, 1), (ORGB, 0x7FFF), (LZCR, 7)]);
    assert_eq!((read(&gte, IR1), read(&gte, ORGB), read(&gte, LZCR)), (0x80, 1, 31));
}

#[test]
fn lzcr_counts_the_bits_equal_to_the_top_one() {
    for (value, count) in [
        (0, 32),
        (0xFFFF_FFFF, 32),
        (1, 31),
        (0xFFFF_FFFE, 31),
        (0x7FFF_FFFF, 1),
        (0x8000_0000, 1),
        (0x00FF_0000, 8),
        (0xFF00_FFFF, 8),
    ] {
        assert_eq!(read(&with(&[(LZCS, value)]), LZCR), count, "{value:08X}");
    }
}

#[test]
fn flag_keeps_bits_12_to_30_and_works_out_bit_31() {
    assert_eq!(read(&with(&[(FLAG, 0xFFFF_FFFF)]), FLAG), 0xFFFF_F000);
    assert_eq!(read(&with(&[(FLAG, 0x8000_0FFF)]), FLAG), 0);
    for bit in 12..31 {
        let error = matches!(bit, 13..=18 | 23..=30);
        let expected = 1 << bit | if error { flag::ERROR } else { 0 };
        assert_eq!(read(&with(&[(FLAG, 1 << bit)]), FLAG), expected, "bit {bit}");
    }
}

// --- Time and FLAG, all commands ---

/// The times psx-spx gives, which nugget `timing` measured as well.
#[test]
fn every_command_says_its_time_and_clears_flag() {
    let commands = [
        (0x01, 15), // RTPS
        (0x06, 8),  // NCLIP
        (0x0C, 6),  // OP
        (0x10, 8),  // DPCS
        (0x11, 8),  // INTPL
        (0x12, 8),  // MVMVA
        (0x13, 19), // NCDS
        (0x14, 13), // CDP
        (0x16, 44), // NCDT
        (0x1B, 17), // NCCS
        (0x1C, 11), // CC
        (0x1E, 14), // NCS
        (0x20, 30), // NCT
        (0x28, 5),  // SQR
        (0x29, 8),  // DCPL
        (0x2A, 17), // DPCT
        (0x2D, 5),  // AVSZ3
        (0x2E, 6),  // AVSZ4
        (0x30, 23), // RTPT
        (0x3D, 5),  // GPF
        (0x3E, 5),  // GPL
        (0x3F, 39), // NCCT
    ];
    for number in 0..0x40 {
        let known = commands.iter().find(|(command, _)| *command == number);
        // A depth of 0 divides by zero, so the two that project set their own flags.
        let own = if matches!(number, 0x01 | 0x30) { flag::ERROR | flag::DIVIDE } else { 0 };
        let mut gte = with(&[(FLAG, 0xFFFF_FFFF)]);
        // Bits 20-24 and the opcode's own mean nothing to the unit.
        let cycles = gte.command(0x4BF0_0000 | number);
        assert_eq!(cycles, known.map_or(1, |(_, cycles)| *cycles), "command {number:02X}");
        assert_eq!(read(&gte, FLAG), own, "command {number:02X}");
    }
}

// --- Points ---

/// No turn, 100h further away, a screen at 200h with its middle at (160, 120).
fn camera() -> Gte {
    let mut gte = with(&[
        (TR + 2, 0x100),
        (OFX, 160 << 16),
        (OFY, 120 << 16),
        (H, 0x200),
        (DQA, 0x10),
        (DQB, 0x30_0000),
        (SZ3, 0x77),
    ]);
    set_matrix(&mut gte, RT, IDENTITY);
    gte
}

#[test]
fn rtps_turns_moves_and_projects_a_point() {
    let mut gte = camera();
    write(&mut gte, VXY0, pair(16, -32));
    write(&mut gte, VZ0, 0x100);
    gte.command(SF | 0x01);
    assert_eq!(three(&gte, MAC1), [16, -32, 0x200]);
    assert_eq!(three(&gte, IR1), [16, -32, 0x200]);
    assert_eq!((read(&gte, SZ2), read(&gte, SZ3)), (0x77, 0x200), "the depth is queued");
    // H / SZ3 is 1, so the point lies 16 right of the middle and 32 above.
    assert_eq!(read(&gte, SXY2), pair(176, 88));
    // 10000h * DQA + DQB.
    assert_eq!((read(&gte, MAC0), read(&gte, IR0)), (0x40_0000, 0x400));
    assert_eq!(read(&gte, FLAG), 0);
}

#[test]
fn rtpt_projects_three_points_and_fades_by_the_last() {
    let mut gte = camera();
    for (reg, value) in [
        (VXY0, pair(16, -32)),
        (VZ0, 0x100),
        (VXY1, 0),
        (VZ1, 0x100),
        (VXY2, pair(-16, 32)),
        (VZ2, 0x300),
    ] {
        write(&mut gte, reg, value);
    }
    gte.command(SF | 0x30);
    // The third point is twice as far, so it moves half as much.
    let points = [pair(176, 88), pair(160, 120), pair(152, 136)];
    assert_eq!([SXY0, SXY1, SXY2].map(|reg| read(&gte, reg)), points);
    assert_eq!([SZ0, SZ1, SZ2, SZ3].map(|reg| read(&gte, reg)), [0x77, 0x200, 0x200, 0x400]);
    assert_eq!(three(&gte, MAC1), [-16, 32, 0x400]);
    assert_eq!((read(&gte, MAC0), read(&gte, IR0)), (0x38_0000, 0x380));
    assert_eq!(read(&gte, FLAG), 0);
}

#[test]
fn a_depth_of_half_the_screen_distance_is_too_near() {
    // H = 2 * SZ3 gives up at 1FFFFh; one less still divides:
    // n = 1FFh << 7 = FF80h, d = 8000h, reciprocal 20000h, FF80h * 20000h >> 16.
    for (h, quotient, flags) in
        [(0x200, 0x1_FFFF, flag::DIVIDE | flag::ERROR), (0x1FF, 0x1_FF00, 0)]
    {
        let mut gte = with(&[(VZ0, 0x100), (H, h), (DQA, 1)]);
        set_matrix(&mut gte, RT, IDENTITY);
        gte.command(SF | 0x01);
        assert_eq!((read(&gte, MAC0), read(&gte, FLAG)), (quotient, flags), "H {h:X}");
    }
}

#[test]
fn h_is_unsigned_for_the_division() {
    // 8000h / 8000h is 1; the depth comes from the translation.
    let mut gte = with(&[(TR + 2, 0x8000), (H, 0x8000), (DQA, 1)]);
    gte.command(SF | 0x01);
    assert_eq!(read(&gte, MAC0), 0x1_0000);
    // Only IR3 is too large.
    assert_eq!(read(&gte, FLAG), flag::IR >> 2);
}

#[test]
fn the_flag_of_ir3_looks_at_the_depth_not_at_the_value() {
    // Not shifted, 10h * 1000h does not fit IR3; the depth, 10h, would.
    let mut gte = with(&[(VZ0, 0x10), (H, 0x10)]);
    set_matrix(&mut gte, RT, IDENTITY);
    gte.command(0x01);
    assert_eq!((read(&gte, MAC1 + 2), read(&gte, IR1 + 2)), (0x1_0000, 0x7FFF));
    assert_eq!((read(&gte, SZ3), read(&gte, FLAG)), (0x10, 0));

    // Limited to 0 below, IR3 changes; the depth is still inside the signed range.
    write(&mut gte, VZ0, -0x10i32 as u32);
    gte.command(SF | LM | 0x01);
    assert_eq!((read(&gte, MAC1 + 2) as i32, read(&gte, IR1 + 2)), (-0x10, 0));
    assert_eq!(read(&gte, FLAG), flag::ERROR | flag::Z | flag::DIVIDE);
}

#[test]
fn screen_positions_and_fading_are_limited() {
    // H = 0 leaves the offsets alone: 1024 right, 1025 up, and fading of 1001h.
    let mut gte = with(&[
        (TR + 2, 1),
        (OFX, 0x400 << 16),
        (OFY, (-0x401i32 as u32) << 16),
        (DQB, 0x1001 << 12),
    ]);
    gte.command(SF | 0x01);
    assert_eq!(read(&gte, SXY2), pair(0x3FF, -0x400));
    assert_eq!(read(&gte, IR0), 0x1000);
    assert_eq!(read(&gte, FLAG), flag::ERROR | flag::SX | flag::SY | flag::IR0);
}

#[test]
fn mac0_overflows_are_judged_at_each_step() {
    // Fading: 10000h * 1 + 7FFFFFFFh. IR0 is limited from the whole sum, not from
    // the negative number left in MAC0.
    let mut gte = with(&[(TR + 2, 1), (H, 1), (DQA, 1), (DQB, 0x7FFF_FFFF)]);
    gte.command(SF | 0x01);
    assert_eq!((read(&gte, MAC0), read(&gte, IR0)), (0x8000_FFFF, 0x1000));
    assert_eq!(read(&gte, FLAG), flag::ERROR | flag::MAC0_ABOVE | flag::IR0);

    // The position across: 10000h * -1 + -80000000h. MAC0 itself ends with fading.
    let mut gte = with(&[(TR, -1i32 as u32), (TR + 2, 1), (H, 1), (OFX, 0x8000_0000)]);
    gte.command(SF | 0x01);
    assert_eq!((read(&gte, MAC0), read(&gte, SXY2)), (0, pair(-0x400, 0)));
    assert_eq!(read(&gte, FLAG), flag::ERROR | flag::MAC0_BELOW | flag::SX);
}

#[test]
fn nclip_gives_twice_the_area_with_its_side() {
    let mut gte = with(&[(SXY0, 0), (SXY1, pair(10, 0)), (SXY2, pair(0, 10))]);
    gte.command(0x06);
    assert_eq!((read(&gte, MAC0), read(&gte, FLAG)), (100, 0));
    let mut gte = with(&[(SXY0, 0), (SXY1, pair(0, 10)), (SXY2, pair(10, 0))]);
    gte.command(0x06);
    assert_eq!((read(&gte, MAC0) as i32, read(&gte, FLAG)), (-100, 0));

    // 7FFFh * FFFFh + -8000h * -FFFFh.
    let mut gte = with(&[
        (SXY0, pair(0x7FFF, 0x7FFF)),
        (SXY1, pair(-0x8000, 0x7FFF)),
        (SXY2, pair(0, -0x8000)),
    ]);
    gte.command(0x06);
    assert_eq!(read(&gte, MAC0), 0xFFFE_0001);
    assert_eq!(read(&gte, FLAG), flag::ERROR | flag::MAC0_ABOVE);
}

#[test]
fn avsz_averages_three_or_four_depths() {
    let depths = [(SZ0, 0x400), (SZ1, 0x100), (SZ2, 0x200), (SZ3, 0x300)];
    let mut gte = with(&depths);
    write(&mut gte, ZSF3, 0x555);
    write(&mut gte, ZSF4, 0x400);
    gte.command(0x2D);
    assert_eq!((read(&gte, MAC0), read(&gte, OTZ)), (0x600 * 0x555, 0x1FF));
    gte.command(0x2E);
    assert_eq!((read(&gte, MAC0), read(&gte, OTZ)), (0xA00 * 0x400, 0x280));
    assert_eq!(read(&gte, FLAG), 0);

    write(&mut gte, ZSF3, -0x1000i32 as u32);
    gte.command(0x2D);
    assert_eq!((read(&gte, MAC0) as i32, read(&gte, OTZ)), (-0x60_0000, 0));
    assert_eq!(read(&gte, FLAG), flag::ERROR | flag::Z);
}

// --- Vectors and matrices ---

#[test]
fn op_multiplies_ir_with_the_diagonal() {
    let mut gte = Gte::new();
    set_matrix(&mut gte, RT, [0x1000, 9, 9, 9, 0x2000, 9, 9, 9, 0x3000]);
    set_three(&mut gte, IR1, [4, 5, 6]);
    gte.command(SF | LM | 0x0C);
    // 6*2 - 5*3, 4*3 - 6*1, 5*1 - 4*2.
    assert_eq!(three(&gte, MAC1), [-3, 6, -3]);
    assert_eq!(three(&gte, IR1), [0, 6, 0]);
    assert_eq!(read(&gte, FLAG), flag::ERROR | flag::IR | flag::IR >> 2);
}

#[test]
fn sqr_squares_ir() {
    let mut gte = Gte::new();
    set_three(&mut gte, IR1, [2, -3, 0x100]);
    gte.command(0x28);
    assert_eq!(three(&gte, MAC1), [4, 9, 0x1_0000]);
    assert_eq!(three(&gte, IR1), [4, 9, 0x7FFF]);
    // The third limit is not one of the errors.
    assert_eq!(read(&gte, FLAG), flag::IR >> 2);

    set_three(&mut gte, IR1, [0x1000, -0x2000, 0x40]);
    gte.command(SF | 0x28);
    assert_eq!(three(&gte, MAC1), [0x1000, 0x4000, 1]);
}

#[test]
fn mvmva_takes_any_matrix_vector_and_translation() {
    // The counting matrix by (1, -1, 2) is (5, 11, 17); by IR = (1, 0, 0), (1, 4, 7).
    let product = [5, 11, 17];
    for (matrix, first) in [(0, RT), (1, LLM), (2, LCM)] {
        for (vector, at) in [(0, VXY0), (1, VXY1), (2, VXY2)] {
            for (translation, base) in [(0, TR), (1, BK)] {
                let mut gte = with(&[(at, pair(1, -1)), (at + 1, 2)]);
                set_matrix(&mut gte, first, COUNTING);
                set_three(&mut gte, base, [1, 2, 3]);
                set_three(&mut gte, IR1, [1, 0, 0]);
                let selected = matrix << 17 | vector << 15;

                gte.command(selected | translation << 13 | 0x12);
                assert_eq!(three(&gte, MAC1), [0x1005, 0x200B, 0x3011]);
                assert_eq!(three(&gte, IR1), three(&gte, MAC1));
                gte.command(selected | 3 << 13 | 0x12);
                assert_eq!(three(&gte, MAC1), product, "no translation");
                assert_eq!(read(&gte, FLAG), 0);
            }
        }
    }
    let mut gte = Gte::new();
    set_matrix(&mut gte, RT, COUNTING);
    set_three(&mut gte, IR1, [1, 0, 0]);
    gte.command(3 << 15 | 3 << 13 | 0x12);
    assert_eq!(three(&gte, MAC1), [1, 4, 7], "the vector in IR");
}

#[test]
fn mvmva_with_the_fourth_matrix_multiplies_leftovers() {
    // Red 10h gives 100h; IR0 is 7, RT13 is 3 and RT22 is 5.
    let mut gte = with(&[(RGBC, 0x10), (IR0, 7), (VXY0, pair(1, 2)), (VZ0, 3)]);
    set_matrix(&mut gte, RT, COUNTING);
    gte.command(3 << 17 | 3 << 13 | 0x12);
    assert_eq!(three(&gte, MAC1), [-0x100 + 0x200 + 21, 18, 30]);
}

#[test]
fn mvmva_loses_the_far_colour_and_the_first_product() {
    let mut gte = with(&[(VXY0, pair(1, -1)), (VZ0, 2)]);
    set_matrix(&mut gte, RT, COUNTING);
    set_three(&mut gte, FC, [0x10, 0, -0x10]);
    gte.command(2 << 13 | 0x12);
    assert_eq!(three(&gte, MAC1), [-2 + 6, -5 + 12, -8 + 18]);
    assert_eq!(three(&gte, IR1), three(&gte, MAC1));
    // What was lost, 10001h, 4 and -FFF9h, left its limits behind.
    assert_eq!(read(&gte, FLAG), flag::ERROR | flag::IR | flag::IR >> 2);
}

#[test]
fn two_overflows_of_44_bits_that_cancel_both_show() {
    // 7FFFFFFF000h + 3FFF0001h goes over 2^43 - 1. Kept in 44 bits that is far below
    // zero, and - 3FFF8000h then goes under. The end is right again: 7FFFFFF7001h.
    let mut gte = with(&[(TR, 0x7FFF_FFFF), (RT, 0x7FFF_7FFF), (VXY0, pair(0x7FFF, -0x8000))]);
    gte.command(SF | 0x12);
    assert_eq!((read(&gte, MAC1), read(&gte, IR1)), (0x7FFF_FFF7, 0x7FFF));
    let both = flag::MAC_ABOVE | flag::MAC_BELOW;
    assert_eq!(read(&gte, FLAG), flag::ERROR | both | flag::IR);
}

// --- Colours ---

/// Lights that pass a normal through, a little red behind them, the colour
/// (80h, 80h, 40h) and three normals.
fn lamp() -> Gte {
    let mut gte = with(&[
        (BK, 0x100),
        (RGBC, 0x2C40_8080),
        (VXY0, pair(0x800, 0x400)),
        (VZ0, 0x200),
        (VXY1, pair(0, 0x1000)),
        (VXY2, pair(-0x800, 0)),
    ]);
    set_matrix(&mut gte, LLM, IDENTITY);
    set_matrix(&mut gte, LCM, IDENTITY);
    gte
}

/// Half way towards (0, FF0h, 80h).
fn add_fog(gte: &mut Gte) {
    write(gte, IR0, 0x800);
    set_three(gte, FC, [0, 0xFF0, 0x80]);
}

fn colours(gte: &Gte) -> [u32; 3] {
    [0, 1, 2].map(|i| read(gte, RGB0 + i))
}

/// The third normal points away from the light: limited to 0, with this flag.
const AWAY: u32 = flag::ERROR | flag::IR;

#[test]
fn ncs_and_nct_light_normals() {
    let mut gte = lamp();
    write(&mut gte, RGB0 + 2, 0x55);
    gte.command(SF | LM | 0x1E);
    assert_eq!(three(&gte, MAC1), [0x900, 0x400, 0x200]);
    assert_eq!(three(&gte, IR1), [0x900, 0x400, 0x200]);
    assert_eq!((colours(&gte), read(&gte, FLAG)), ([0, 0x55, 0x2C20_4090], 0));

    // The second is (100h, 1000h, 0), one too green; the third (100h, 0, 0).
    gte.command(SF | LM | 0x20);
    assert_eq!(colours(&gte), [0x2C20_4090, 0x2C00_FF10, 0x2C00_0010]);
    assert_eq!(read(&gte, FLAG), AWAY | flag::COLOUR >> 1);
}

#[test]
fn nccs_and_ncct_light_a_colour() {
    let mut gte = lamp();
    gte.command(SF | LM | 0x1B);
    // Half of 900h and 400h, a quarter of 200h.
    assert_eq!(three(&gte, MAC1), [0x480, 0x200, 0x80]);
    assert_eq!((colours(&gte)[2], read(&gte, FLAG)), (0x2C08_2048, 0));
    gte.command(SF | LM | 0x3F);
    assert_eq!(colours(&gte), [0x2C08_2048, 0x2C00_8008, 0x2C00_0008]);
    assert_eq!(read(&gte, FLAG), AWAY);
}

#[test]
fn cc_starts_from_the_lights_in_ir() {
    let mut gte = lamp();
    set_three(&mut gte, IR1, [0x800, 0x400, 0x200]);
    gte.command(SF | LM | 0x1C);
    assert_eq!((colours(&gte)[2], read(&gte, FLAG)), (0x2C08_2048, 0));
}

#[test]
fn ncds_and_ncdt_light_a_colour_and_fade_it() {
    let mut gte = lamp();
    add_fog(&mut gte);
    gte.command(SF | LM | 0x13);
    // Half way from (480h, 200h, 80h). Red goes down: LM does not touch that step.
    assert_eq!(three(&gte, MAC1), [0x240, 0x8F8, 0x80]);
    assert_eq!((colours(&gte)[2], read(&gte, FLAG)), (0x2C08_8F24, 0));
    gte.command(SF | LM | 0x16);
    assert_eq!(colours(&gte), [0x2C08_8F24, 0x2C04_BF04, 0x2C04_7F04]);
    assert_eq!(read(&gte, FLAG), AWAY);
}

#[test]
fn cdp_and_dcpl_join_that_chain_later() {
    let mut gte = lamp();
    add_fog(&mut gte);
    set_three(&mut gte, IR1, [0x800, 0x400, 0x200]);
    gte.command(SF | LM | 0x14);
    assert_eq!((colours(&gte)[2], read(&gte, FLAG)), (0x2C08_8F24, 0));

    set_three(&mut gte, IR1, [0x900, 0x400, 0x200]);
    write(&mut gte, RGB0 + 2, 0);
    gte.command(SF | LM | 0x29);
    assert_eq!((colours(&gte)[2], read(&gte, FLAG)), (0x2C08_8F24, 0));
}

#[test]
fn dpcs_and_intpl_fade_a_colour_and_a_vector() {
    // Both start from (800h, 400h, 200h).
    let mut gte = with(&[(RGBC, 0x2C20_4080)]);
    add_fog(&mut gte);
    gte.command(SF | LM | 0x10);
    assert_eq!(three(&gte, MAC1), [0x400, 0x9F8, 0x140]);
    assert_eq!((colours(&gte)[2], read(&gte, FLAG)), (0x2C14_9F40, 0));

    write(&mut gte, RGB0 + 2, 0);
    set_three(&mut gte, IR1, [0x800, 0x400, 0x200]);
    gte.command(SF | LM | 0x11);
    assert_eq!((colours(&gte)[2], read(&gte, FLAG)), (0x2C14_9F40, 0));
}

#[test]
fn dpct_fades_the_three_colours_of_the_queue() {
    // Their code bytes, 11h here, are replaced by that of RGBC.
    let queue = [(RGB0, 0x1120_4080), (RGB0 + 1, 0x1100_0000), (RGB0 + 2, 0x11FF_FFFF)];
    let mut gte = with(&queue);
    write(&mut gte, RGBC, 0x2C12_3456);
    add_fog(&mut gte);
    gte.command(SF | 0x2A);
    assert_eq!(colours(&gte), [0x2C14_9F40, 0x2C04_7F00, 0x2C83_FF7F]);
    assert_eq!(read(&gte, FLAG), 0);
}

#[test]
fn gpf_and_gpl_scale_ir_and_add_mac() {
    let mut gte = with(&[(RGBC, 0x2C00_0000), (IR0, 0x800)]);
    set_three(&mut gte, IR1, [0x200, 0x100, -0x100]);
    gte.command(SF | 0x3D);
    assert_eq!(three(&gte, MAC1), [0x100, 0x80, -0x80]);
    // Blue would be negative. That is no error, so bit 31 stays clear.
    assert_eq!((colours(&gte)[2], read(&gte, FLAG)), (0x2C00_0810, flag::COLOUR >> 2));

    set_three(&mut gte, IR1, [0x200, 0x100, -0x100]);
    set_three(&mut gte, MAC1, [0x10, 0x20, 0x100]);
    gte.command(SF | 0x3E);
    assert_eq!(three(&gte, MAC1), [0x110, 0xA0, 0x80]);
    assert_eq!((colours(&gte)[2], read(&gte, FLAG)), (0x2C08_0A11, 0));
}

#[test]
fn gpl_checks_44_bits_on_the_sum() {
    // 7FFFFFFF000h + 7FFFh * 1000h.
    let mut gte = with(&[(MAC1, 0x7FFF_FFFF), (IR1, 0x7FFF), (IR0, 0x1000)]);
    gte.command(SF | 0x3E);
    assert_eq!((read(&gte, MAC1), read(&gte, IR1) as i32), (0x8000_7FFE, -0x8000));
    let flags = flag::MAC_ABOVE | flag::IR | flag::COLOUR;
    assert_eq!(read(&gte, FLAG), flag::ERROR | flags);
}
