//! The geometry coprocessor (GTE): turns and projects points, lights and fades
//! colours, all in fixed point. It is an option of the processor
//! ([`Config::gte`](crate::Config::gte)) and knows nothing of the machine around it.
//!
//! The registers and the steps of each command are in
//! `docs/research/ps1-3d-design.md`, section 2 ("the design" below), restated there
//! from psx-spx and nugget's tests. The programs that prove them are ps1-tests
//! `gte/test-all` ("test-all") and nugget `gte`; `docs/sources.md` lists all three.
//!
//! [`Gte::read`], [`Gte::write`] and [`Gte::command`] are the arithmetic alone: a write
//! counts at once and a command is finished when it returns, with the time it should
//! have taken. The processor uses [`Gte::read_at`], [`Gte::write_at`] and
//! [`Gte::command_at`] instead, which add the delays.

mod delays;

pub use delays::{Moment, Pending, MOST_PENDING};

use serde::{Deserialize, Serialize};

/// Numbers of the data registers.
mod data {
    /// X and Y of vector 0; its Z is next, then vectors 1 and 2 alike.
    pub const VXY0: usize = 0;
    pub const RGBC: usize = 6;
    pub const OTZ: usize = 7;
    pub const IR0: usize = 8;
    pub const IR1: usize = 9;
    pub const SXY0: usize = 12;
    pub const SXY2: usize = 14;
    pub const SXYP: usize = 15;
    pub const SZ0: usize = 16;
    pub const SZ1: usize = 17;
    pub const SZ3: usize = 19;
    pub const RGB0: usize = 20;
    pub const RGB2: usize = 22;
    pub const MAC0: usize = 24;
    pub const MAC1: usize = 25;
    pub const IRGB: usize = 28;
    pub const ORGB: usize = 29;
    pub const LZCS: usize = 30;
    pub const LZCR: usize = 31;
}

/// Numbers of the control registers.
mod control {
    pub const ROTATION: usize = 0;
    pub const TRANSLATION: usize = 5;
    pub const LIGHT: usize = 8;
    pub const BACK_COLOUR: usize = 13;
    pub const LIGHT_COLOUR: usize = 16;
    pub const FAR_COLOUR: usize = 21;
    pub const OFX: usize = 24;
    pub const OFY: usize = 25;
    pub const H: usize = 26;
    pub const DQA: usize = 27;
    pub const DQB: usize = 28;
    pub const ZSF3: usize = 29;
    pub const ZSF4: usize = 30;
    pub const FLAG: usize = 31;
}

/// Bits of the FLAG register. Where three are for the components 1 to 3, this is
/// the first one's; the others are the bits below it.
pub mod flag {
    pub const IR0: u32 = 1 << 12;
    pub const SY: u32 = 1 << 13;
    pub const SX: u32 = 1 << 14;
    pub const MAC0_BELOW: u32 = 1 << 15;
    pub const MAC0_ABOVE: u32 = 1 << 16;
    pub const DIVIDE: u32 = 1 << 17;
    /// SZ3 or OTZ was limited.
    pub const Z: u32 = 1 << 18;
    pub const COLOUR: u32 = 1 << 21;
    pub const IR: u32 = 1 << 24;
    pub const MAC_BELOW: u32 = 1 << 27;
    pub const MAC_ABOVE: u32 = 1 << 30;
    /// Set while any of bits 23-30 or 13-18 is.
    pub const ERROR: u32 = 1 << 31;
    pub(super) const ERRORS: u32 = 0x7F87_E000;
    /// The bits that keep what is written.
    pub(super) const WRITABLE: u32 = 0x7FFF_F000;
}

type Vector = [i64; 3];
type Matrix = [Vector; 3];

/// First guesses for the reciprocal of a divisor between 8000h and FFFFh, less
/// 101h: entry `i` is `max(0, (40000h / (i + 100h) + 1) / 2 - 101h)` (psx-spx), where
/// adding 1 before halving rounds to the nearest.
const RECIPROCALS: [u8; 257] = {
    let mut table = [0; 257];
    let mut i = 0;
    while i < table.len() {
        let rounded = (0x4_0000 / (i + 0x100)).div_ceil(2);
        table[i] = rounded.saturating_sub(0x101) as u8;
        i += 1;
    }
    table
};

/// `h / z` with 16 bits of fraction, as the hardware approximates it: a guess
/// from the table, refined once. `None` when the result would reach 2.
fn divide(h: u16, z: u16) -> Option<u32> {
    if u32::from(h) >= u32::from(z) * 2 {
        return None;
    }
    let shift = z.leading_zeros();
    let n = u64::from(h) << shift;
    let d = u32::from(z) << shift;
    let guess = u32::from(RECIPROCALS[(d as usize - 0x7FC0) >> 7]) + 0x101;
    let correction = (0x200_0080 - d * guess) >> 8;
    let reciprocal = (0x80 + correction * guess) >> 8;
    Some(((n * u64::from(reciprocal) + 0x8000) >> 16).min(0x1_FFFF) as u32)
}

/// The low and high halves of a register, both signed.
fn halves(value: u32) -> (i64, i64) {
    (i64::from(value as i16), i64::from((value >> 16) as i16))
}

/// The whole state of the coprocessor.
#[repr(C)]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gte {
    /// A slot holds what reading that register gives; those worked out on reading
    /// (SXYP, IRGB, ORGB, LZCR) leave theirs at 0.
    pub data: [u32; 32],
    pub control: [u32; 32],
    /// Writes that have not landed, the oldest first.
    pub pending: [Pending; MOST_PENDING],
    pub pending_count: u64,
    /// The clock at which the last command is over.
    pub ready_at: u64,
    /// Commands run since power-on (statistics).
    pub commands: u64,
}

impl Gte {
    /// All registers 0. What a console holds at power-on is not documented.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads a data register, or a control register.
    pub fn read(&self, reg: u32, control: bool) -> u32 {
        let reg = reg as usize & 31;
        if control {
            return self.control[reg];
        }
        match reg {
            data::SXYP => self.data[data::SXY2],
            data::IRGB | data::ORGB => (0..3).fold(0, |packed, i| {
                let ir = self.data[data::IR1 + i] as i32;
                packed | ((ir >> 7).clamp(0, 0x1F) as u32) << (5 * i)
            }),
            data::LZCR => {
                let value = self.data[data::LZCS] as i32;
                // Turned over when negative, so that zeros are counted either way.
                (value ^ value >> 31).leading_zeros()
            }
            _ => self.data[reg],
        }
    }

    /// Writes a data register, or a control register.
    pub fn write(&mut self, reg: u32, control: bool, value: u32) {
        let reg = reg as usize & 31;
        let sign_extended = value as i16 as u32;
        if control {
            self.control[reg] = match reg {
                // The last element of each matrix, H, DQA, ZSF3 and ZSF4. H reads
                // back signed although commands take it as unsigned.
                4 | 12 | 20 | control::H | control::DQA | control::ZSF3 | control::ZSF4 => {
                    sign_extended
                }
                control::FLAG => with_error_bit(value & flag::WRITABLE),
                _ => value,
            };
            return;
        }
        match reg {
            // The Z of the three vectors, and IR0 to IR3.
            1 | 3 | 5 | data::IR0..=11 => self.data[reg] = sign_extended,
            data::OTZ | data::SZ0..=data::SZ3 => self.data[reg] = value & 0xFFFF,
            data::SXYP => self.push(data::SXY0, data::SXY2, value),
            data::IRGB => {
                for i in 0..3 {
                    self.data[data::IR1 + i] = (value >> (5 * i) & 0x1F) << 7;
                }
            }
            data::ORGB | data::LZCR => {}
            _ => self.data[reg] = value,
        }
    }

    /// Runs a command, given its opcode, and returns the cycles it takes (psx-spx;
    /// nugget `timing` measured the same on two consoles).
    pub fn command(&mut self, opcode: u32) -> u32 {
        let mut run = Run {
            shift: if opcode >> 19 & 1 != 0 { 12 } else { 0 },
            lm: opcode >> 10 & 1 != 0,
            flag: 0,
            gte: self,
        };
        let cycles = match opcode & 0x3F {
            0x01 => {
                run.project(0);
                run.fade_by_depth();
                15
            }
            0x06 => {
                run.nclip();
                8
            }
            0x0C => {
                run.outer_product();
                6
            }
            0x10 => {
                let colour = run.colour(data::RGBC);
                run.fade_and_push(colour.map(|c| c << 16));
                8
            }
            0x11 => {
                let ir = run.ir();
                run.fade_and_push(ir.map(|c| c << 12));
                8
            }
            0x12 => {
                run.mvmva(opcode);
                8
            }
            0x13 => {
                run.normal_colour_depth(0);
                19
            }
            0x14 => {
                run.light_colour();
                run.depth_colour();
                13
            }
            0x16 => {
                (0..3).for_each(|v| run.normal_colour_depth(v));
                44
            }
            0x1B => {
                run.normal_colour_colour(0);
                17
            }
            0x1C => {
                run.light_colour();
                run.colour_colour();
                11
            }
            0x1E => {
                run.normal_colour(0);
                14
            }
            0x20 => {
                (0..3).for_each(|v| run.normal_colour(v));
                30
            }
            0x28 => {
                let ir = run.ir();
                run.set_all(ir.map(|c| c * c));
                5
            }
            0x29 => {
                run.depth_colour();
                8
            }
            0x2A => {
                // Each push moves the next colour to the front.
                for _ in 0..3 {
                    let colour = run.colour(data::RGB0);
                    run.fade_and_push(colour.map(|c| c << 16));
                }
                17
            }
            0x2D => {
                run.average_z(control::ZSF3, data::SZ1);
                5
            }
            0x2E => {
                run.average_z(control::ZSF4, data::SZ0);
                6
            }
            0x30 => {
                (0..3).for_each(|v| run.project(v));
                run.fade_by_depth();
                23
            }
            0x3D => {
                run.interpolate([0; 3]);
                5
            }
            0x3E => {
                let mac = run.mac().map(|m| m << run.shift);
                run.interpolate(mac);
                5
            }
            0x3F => {
                (0..3).for_each(|v| run.normal_colour_colour(v));
                39
            }
            // The other numbers do something on a console, but what is not
            // documented. Clearing FLAG in one cycle is Pipit's choice.
            _ => 1,
        };
        let flag = run.flag;
        self.control[control::FLAG] = with_error_bit(flag);
        cycles
    }

    /// Puts `value` at the end of a queue of registers; the first one drops out.
    fn push(&mut self, first: usize, last: usize, value: u32) {
        self.data.copy_within(first + 1..=last, first);
        self.data[last] = value;
    }
}

fn with_error_bit(value: u32) -> u32 {
    if value & flag::ERRORS != 0 {
        value | flag::ERROR
    } else {
        value
    }
}

/// A command being worked out.
struct Run<'a> {
    gte: &'a mut Gte,
    /// By how much results are shifted right: 12 or 0 (the opcode's `sf` bit).
    shift: u32,
    /// Whether IR1 to IR3 are limited to 0 below, not -8000h.
    lm: bool,
    flag: u32,
}

impl Run<'_> {
    // --- Registers as numbers ---

    /// A signed 32-bit control register.
    fn word(&self, reg: usize) -> i64 {
        i64::from(self.gte.control[reg] as i32)
    }

    fn vector(&self, number: usize) -> Vector {
        let at = data::VXY0 + 2 * number;
        let (x, y) = halves(self.gte.data[at]);
        [x, y, halves(self.gte.data[at + 1]).0]
    }

    fn ir(&self) -> Vector {
        [0, 1, 2].map(|i| i64::from(self.gte.data[data::IR1 + i] as i32))
    }

    fn ir0(&self) -> i64 {
        i64::from(self.gte.data[data::IR0] as i32)
    }

    fn mac(&self) -> Vector {
        [0, 1, 2].map(|i| i64::from(self.gte.data[data::MAC1 + i] as i32))
    }

    /// Red, green and blue of a colour register.
    fn colour(&self, reg: usize) -> Vector {
        [0, 1, 2].map(|i| i64::from(self.gte.data[reg] >> (8 * i) & 0xFF))
    }

    /// Three 32-bit control registers: the translation or one of the colours.
    fn control_vector(&self, first: usize) -> Vector {
        [0, 1, 2].map(|i| self.word(first + i))
    }

    /// Nine elements, two to a register, the low half first.
    fn matrix(&self, first: usize) -> Matrix {
        let element = |i: usize| {
            let halves = halves(self.gte.control[first + i / 2]);
            [halves.0, halves.1][i % 2]
        };
        [0, 1, 2].map(|row| [0, 1, 2].map(|column| element(3 * row + column)))
    }

    // --- Results and their limits ---

    fn limit(&mut self, value: i64, low: i64, high: i64, flag: u32) -> i64 {
        if value < low || value > high {
            self.flag |= flag;
        }
        value.clamp(low, high)
    }

    /// Adds in the 44 bits of accumulator `i`. Every addition is checked, so two
    /// overflows that cancel both show in FLAG.
    fn add(&mut self, i: usize, a: i64, b: i64) -> i64 {
        const LIMIT: i64 = 1 << 43;
        let sum = a + b;
        if sum >= LIMIT {
            self.flag |= flag::MAC_ABOVE >> i;
        } else if sum < -LIMIT {
            self.flag |= flag::MAC_BELOW >> i;
        }
        sum << 20 >> 20
    }

    /// `start` plus a matrix row times a vector.
    fn row(&mut self, i: usize, start: i64, row: Vector, v: Vector) -> i64 {
        (0..3).fold(start, |sum, k| self.add(i, sum, row[k] * v[k]))
    }

    /// Puts a sum in MAC1, 2 or 3 and returns what was put there.
    fn set_mac(&mut self, i: usize, sum: i64) -> i64 {
        let value = (sum >> self.shift) as i32;
        self.gte.data[data::MAC1 + i] = value as u32;
        i64::from(value)
    }

    /// Puts a value in IR1, 2 or 3, limited.
    fn set_ir(&mut self, i: usize, value: i64, lm: bool) {
        let low = if lm { 0 } else { -0x8000 };
        let limited = self.limit(value, low, 0x7FFF, flag::IR >> i);
        self.gte.data[data::IR1 + i] = limited as u32;
    }

    /// Puts a sum in MAC1, 2 or 3 and in the IR register of the same number.
    fn set(&mut self, i: usize, sum: i64) {
        let value = self.set_mac(i, sum);
        self.set_ir(i, value, self.lm);
    }

    fn set_all(&mut self, sums: Vector) {
        for (i, sum) in sums.into_iter().enumerate() {
            self.set(i, sum);
        }
    }

    /// Puts a sum in MAC0. The register takes the low 32 bits; what is worked out
    /// further uses the whole sum.
    fn set_mac0(&mut self, sum: i64) -> i64 {
        if sum > i64::from(i32::MAX) {
            self.flag |= flag::MAC0_ABOVE;
        } else if sum < i64::from(i32::MIN) {
            self.flag |= flag::MAC0_BELOW;
        }
        self.gte.data[data::MAC0] = sum as u32;
        sum
    }

    /// Puts MAC1 to MAC3 on the colour queue, with the code byte of RGBC.
    fn push_colour(&mut self) {
        let mut colour = self.gte.data[data::RGBC] & 0xFF00_0000;
        for (i, mac) in self.mac().into_iter().enumerate() {
            colour |= (self.limit(mac >> 4, 0, 0xFF, flag::COLOUR >> i) as u32) << (8 * i);
        }
        self.gte.push(data::RGB0, data::RGB2, colour);
    }

    // --- Points ---

    /// Turns, moves and projects a vector: the common part of RTPS and RTPT.
    fn project(&mut self, number: usize) {
        let (matrix, v) = (self.matrix(control::ROTATION), self.vector(number));
        let start = self.control_vector(control::TRANSLATION).map(|t| t << 12);
        let sums = [0, 1, 2].map(|i| self.row(i, start[i], matrix[i], v));
        self.set(0, sums[0]);
        self.set(1, sums[1]);

        // The flag of IR3 looks at the depth, always shifted by 12 and always with
        // the signed range; the value is limited like the others.
        let depth = sums[2] >> 12;
        self.limit(depth, -0x8000, 0x7FFF, flag::IR >> 2);
        let mac3 = self.set_mac(2, sums[2]);
        let low = if self.lm { 0 } else { -0x8000 };
        self.gte.data[data::IR1 + 2] = mac3.clamp(low, 0x7FFF) as u32;

        let z = self.limit(depth, 0, 0xFFFF, flag::Z) as u32;
        self.gte.push(data::SZ0, data::SZ3, z);

        let scale = self.scale();
        let [x, y, _] = self.ir();
        let x = self.set_mac0(scale * x + self.word(control::OFX)) >> 16;
        let y = self.set_mac0(scale * y + self.word(control::OFY)) >> 16;
        let x = self.limit(x, -0x400, 0x3FF, flag::SX) as u32;
        let y = self.limit(y, -0x400, 0x3FF, flag::SY) as u32;
        self.gte.push(data::SXY0, data::SXY2, y << 16 | x & 0xFFFF);
    }

    /// The distance of the screen divided by the depth last queued.
    fn scale(&mut self) -> i64 {
        let h = self.gte.control[control::H] as u16;
        let z = self.gte.data[data::SZ3] as u16;
        i64::from(divide(h, z).unwrap_or_else(|| {
            self.flag |= flag::DIVIDE;
            0x1_FFFF
        }))
    }

    /// The end of RTPS and RTPT: how far the last point has faded, in IR0.
    fn fade_by_depth(&mut self) {
        // The quotient is the one of the last point; its flag is set already.
        let sum = self.scale() * self.word(control::DQA) + self.word(control::DQB);
        let fade = self.set_mac0(sum) >> 12;
        self.gte.data[data::IR0] = self.limit(fade, 0, 0x1000, flag::IR0) as u32;
    }

    /// Twice the area of the triangle on the screen; the sign tells which side of
    /// it is seen.
    fn nclip(&mut self) {
        let [(x0, y0), (x1, y1), (x2, y2)] =
            [0, 1, 2].map(|i| halves(self.gte.data[data::SXY0 + i]));
        self.set_mac0(x0 * (y1 - y2) + x1 * (y2 - y0) + x2 * (y0 - y1));
    }

    /// The mean depth of the points from `first` to the last, by a factor.
    fn average_z(&mut self, factor: usize, first: usize) {
        let sum: i64 = self.gte.data[first..=data::SZ3].iter().map(|z| i64::from(*z)).sum();
        let mean = self.set_mac0(self.word(factor) * sum) >> 12;
        self.gte.data[data::OTZ] = self.limit(mean, 0, 0xFFFF, flag::Z) as u32;
    }

    /// OP: IR and the diagonal of the rotation matrix.
    fn outer_product(&mut self) {
        let [[d1, _, _], [_, d2, _], [_, _, d3]] = self.matrix(control::ROTATION);
        let [x, y, z] = self.ir();
        self.set_all([z * d2 - y * d3, x * d3 - z * d1, y * d1 - x * d2]);
    }

    /// MVMVA: any matrix, any vector, any translation.
    fn mvmva(&mut self, opcode: u32) {
        let matrix = match opcode >> 17 & 3 {
            0 => self.matrix(control::ROTATION),
            1 => self.matrix(control::LIGHT),
            2 => self.matrix(control::LIGHT_COLOUR),
            // There is no fourth: the hardware multiplies with leftovers.
            _ => {
                let red = self.colour(data::RGBC)[0] << 4;
                let rotation = self.matrix(control::ROTATION);
                [[-red, red, self.ir0()], [rotation[0][2]; 3], [rotation[1][1]; 3]]
            }
        };
        let v = match opcode >> 15 & 3 {
            3 => self.ir(),
            number => self.vector(number as usize),
        };
        let start = match opcode >> 13 & 3 {
            0 => self.control_vector(control::TRANSLATION),
            1 => self.control_vector(control::BACK_COLOUR),
            2 => return self.mvmva_far_colour(matrix, v),
            _ => [0; 3],
        };
        for i in 0..3 {
            let sum = self.row(i, start[i] << 12, matrix[i], v);
            self.set(i, sum);
        }
    }

    /// MVMVA with the far colour, which the hardware gets wrong: the colour and the
    /// first product set flags and are then lost. Not settled by any test read so
    /// far: whether `lm` counts for the flag of IR in that lost part. Here it does not.
    fn mvmva_far_colour(&mut self, matrix: Matrix, v: Vector) {
        let far = self.control_vector(control::FAR_COLOUR);
        for i in 0..3 {
            let lost = self.add(i, far[i] << 12, matrix[i][0] * v[0]);
            self.set_ir(i, i64::from((lost >> self.shift) as i32), false);
            let second = self.add(i, 0, matrix[i][1] * v[1]);
            let sum = self.add(i, second, matrix[i][2] * v[2]);
            self.set(i, sum);
        }
    }

    // --- Colours ---

    /// How much of each light falls on a normal, then the colour that gives.
    fn light(&mut self, number: usize) {
        let (matrix, normal) = (self.matrix(control::LIGHT), self.vector(number));
        for (i, row) in matrix.into_iter().enumerate() {
            let sum = self.row(i, 0, row, normal);
            self.set(i, sum);
        }
        self.light_colour();
    }

    /// The colour of the lights in IR, on top of the background colour.
    fn light_colour(&mut self) {
        let (matrix, lights) = (self.matrix(control::LIGHT_COLOUR), self.ir());
        let back = self.control_vector(control::BACK_COLOUR);
        for i in 0..3 {
            let sum = self.row(i, back[i] << 12, matrix[i], lights);
            self.set(i, sum);
        }
    }

    /// The colour in RGBC times the light in IR.
    fn lit_colour(&self) -> Vector {
        let (colour, ir) = (self.colour(data::RGBC), self.ir());
        [0, 1, 2].map(|i| (colour[i] * ir[i]) << 4)
    }

    /// Moves `from` towards the far colour by IR0 and queues the result.
    fn fade_and_push(&mut self, from: Vector) {
        let (far, fade) = (self.control_vector(control::FAR_COLOUR), self.ir0());
        for i in 0..3 {
            let distance = self.add(i, far[i] << 12, -from[i]);
            // This step keeps negative values whatever the command says.
            self.set_ir(i, i64::from((distance >> self.shift) as i32), false);
            let sum = self.add(i, self.ir()[i] * fade, from[i]);
            self.set(i, sum);
        }
        self.push_colour();
    }

    /// NCS and one third of NCT.
    fn normal_colour(&mut self, number: usize) {
        self.light(number);
        self.push_colour();
    }

    /// NCCS and one third of NCCT.
    fn normal_colour_colour(&mut self, number: usize) {
        self.light(number);
        self.colour_colour();
    }

    /// NCDS and one third of NCDT.
    fn normal_colour_depth(&mut self, number: usize) {
        self.light(number);
        self.depth_colour();
    }

    /// The end of CC and NCCS.
    fn colour_colour(&mut self) {
        let lit = self.lit_colour();
        self.set_all(lit);
        self.push_colour();
    }

    /// DCPL, and the end of CDP and NCDS.
    fn depth_colour(&mut self) {
        let lit = self.lit_colour();
        self.fade_and_push(lit);
    }

    /// GPF and GPL: IR times IR0, on top of `start`.
    fn interpolate(&mut self, start: Vector) {
        let (ir, factor) = (self.ir(), self.ir0());
        for i in 0..3 {
            let sum = self.add(i, start[i], ir[i] * factor);
            self.set(i, sum);
        }
        self.push_colour();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reciprocal_table_has_the_ends_psx_spx_gives() {
        assert_eq!((RECIPROCALS[0], RECIPROCALS[256]), (0xFF, 0));
        assert!(RECIPROCALS.windows(2).all(|pair| pair[0] >= pair[1]));
    }

    /// Worked out by hand from the steps in the design.
    #[test]
    fn division_is_the_hardwares_approximation() {
        // d = 8000h, guess 200h, correction 10000h, reciprocal 20000h: exact.
        assert_eq!(divide(1, 1), Some(0x1_0000));
        assert_eq!(divide(0, 5), Some(0));
        // n = 4000h, d = C000h, table entry 80h = 54h, guess 155h, correction 10040h,
        // reciprocal 15555h; 4000h * 15555h + 8000h = 5555C000h.
        assert_eq!(divide(1, 3), Some(0x5555));
        // From twice the depth on it gives up, and just below it does not.
        assert_eq!(divide(200, 100), None);
        assert_eq!(divide(0, 0), None);
        assert_eq!(divide(0xFFFF, 0x7FFF), None);
        // Not the exact 1FFFEh: n = 1FFFAh, d = FFFEh, last table entry 0, guess 101h,
        // correction FF02h, reciprocal 10001h; 1FFFAh * 10001h + 8000h = 1FFFC7FFAh.
        assert_eq!(divide(0xFFFD, 0x7FFF), Some(0x1_FFFC));
    }
}
