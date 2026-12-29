//! When the processor's accesses to the geometry coprocessor take effect: a write
//! lands a little after the instruction that makes it, and a command runs on while
//! the processor does other things.
//!
//! The rules were measured on consoles by nugget (`tests/gte`: `store-delay`,
//! `write-to-use`, `read-delay`, `store-results` and `timing`).
//!
//! Known difference: a command takes all its inputs when it is issued. On a
//! console it reads some of them later, so a write while it runs can still change
//! its result (nugget `latency`).

use super::{control, data, Gte};
use serde::{Deserialize, Serialize};

/// The most writes that can be on their way. A write lands at the latest before
/// the fourth instruction after it, so those of three instructions can wait when
/// one more comes. One to IRGB counts as three, of which that to IR3 lands an
/// instruction earlier: 2 + 3 + 3, and 3 for the new one.
pub const MOST_PENDING: usize = 11;

/// After how many further instructions a read sees a write.
const READ_DELAY: u64 = 2;

/// Set in a register number for the control registers.
const CONTROL: u32 = 32;

/// When an instruction runs.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// The clock when it does its work, before its own cycle is counted.
    pub clock: u64,
    /// Its number, counted from power-on.
    pub instruction: u64,
}

/// A write on its way to a register. All 0 when unused.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pending {
    /// The number of the instruction that wrote.
    pub instruction: u64,
    /// The clock at its end.
    pub clock: u64,
    /// How many cycles later a read sees the value.
    pub delay: u64,
    /// A data register, or 32 and up for a control register.
    pub reg: u32,
    pub value: u32,
}

impl Pending {
    /// Whether the write is over for an instruction at `now` that needs `delay`
    /// cycles in between. The instruction right behind a write never sees it, even
    /// when fetching that instruction took long (nugget `write-to-use`, uncached).
    fn over(&self, delay: u64, now: Moment) -> bool {
        delay == 0 || now.instruction >= self.instruction + 2 && now.clock >= self.clock + delay
    }
}

/// How many instructions must lie between a write to `reg` and the command that
/// reads it, for the command to see the new value.
///
/// Taken from the "min N" columns of nugget's `write-to-use/RESULTS.md`, measured on
/// six consoles; every input not named here needs none. Where that file says a
/// zero in its scene hides the delay, the larger value it gives is used. It
/// measured `MVMVA` with some operands only; the others are taken to be alike,
/// since the delay went with the place in the matrix or vector. Of the colours
/// `DPCT` reads, a console delays one that depends on how many were queued before;
/// here it is always the first.
fn input_delay(opcode: u32, reg: u32) -> u64 {
    const VXY0: u32 = data::VXY0 as u32;
    const RGBC: u32 = data::RGBC as u32;
    const IR0: u32 = data::IR0 as u32;
    const IR1: u32 = data::IR1 as u32;
    const IR2: u32 = IR1 + 1;
    const IR3: u32 = IR1 + 2;
    const SXY0: u32 = data::SXY0 as u32;
    const SXY1: u32 = SXY0 + 1;
    const SXY2: u32 = data::SXY2 as u32;
    const SXYP: u32 = data::SXYP as u32;
    const SZ1: u32 = data::SZ1 as u32;
    const SZ2: u32 = SZ1 + 1;
    const RGB0: u32 = data::RGB0 as u32;
    const MAC1: u32 = data::MAC1 as u32;
    const MAC2: u32 = MAC1 + 1;
    // Two elements of a matrix share a register.
    const RT11_RT12: u32 = CONTROL + control::ROTATION as u32;
    const RT22_RT23: u32 = RT11_RT12 + 2;
    const RT31_RT32: u32 = RT11_RT12 + 3;
    const RT33: u32 = RT11_RT12 + 4;
    const TRX: u32 = CONTROL + control::TRANSLATION as u32;
    const TRZ: u32 = TRX + 2;
    const L11_L12: u32 = CONTROL + control::LIGHT as u32;
    const L13_L21: u32 = L11_L12 + 1;
    const RBK: u32 = CONTROL + control::BACK_COLOUR as u32;
    const GBK: u32 = RBK + 1;
    const LR1_LR2: u32 = CONTROL + control::LIGHT_COLOUR as u32;
    const LR3_LG1: u32 = LR1_LR2 + 1;
    const RFC: u32 = CONTROL + control::FAR_COLOUR as u32;
    const GFC: u32 = RFC + 1;
    const ZSF3: u32 = CONTROL + control::ZSF3 as u32;
    const ZSF4: u32 = CONTROL + control::ZSF4 as u32;

    match (opcode & 0x3F, reg) {
        // RTPS and RTPT.
        (0x01 | 0x30, VXY0 | RT31_RT32 | TRZ) => 2,
        (0x30, RT11_RT12 | TRX) => 1,
        // NCLIP. A write to SXYP moves all three points.
        (0x06, SXY0 | SXY2 | SXYP) => 2,
        (0x06, SXY1) => 1,
        // OP.
        (0x0C, IR3 | RT22_RT23) => 2,
        (0x0C, IR2 | RT11_RT12 | RT33) => 1,
        // DPCS, INTPL, DCPL and DPCT.
        (0x10 | 0x29, RGBC) | (0x2A, RGB0) | (0x11 | 0x29, IR1) => 2,
        (0x10 | 0x11 | 0x29 | 0x2A, RFC) => 2,
        (0x11 | 0x29, IR2) | (0x10 | 0x11 | 0x29 | 0x2A, GFC) => 1,
        (0x12, _) => mvmva_input_delay(opcode, reg),
        // NCDS, NCDT, NCCS, NCS, NCT and NCCT.
        (0x13 | 0x16 | 0x1B | 0x1E | 0x20 | 0x3F, VXY0 | L11_L12) => 2,
        (0x13 | 0x16 | 0x1B | 0x1E | 0x20 | 0x3F, L13_L21) => 1,
        // CDP and CC.
        (0x14 | 0x1C, IR1 | LR1_LR2 | RBK) => 2,
        (0x14 | 0x1C, IR2 | LR3_LG1 | GBK) => 1,
        // SQR.
        (0x28, IR1) => 2,
        (0x28, IR2) => 1,
        // AVSZ3 and AVSZ4.
        (0x2D, SZ1 | ZSF3) | (0x2E, SZ1 | ZSF4) => 2,
        (0x2D | 0x2E, SZ2) => 1,
        // GPF and GPL.
        (0x3D | 0x3E, IR0 | IR1) | (0x3E, MAC1) => 2,
        (0x3D | 0x3E, IR2) | (0x3E, MAC2) => 1,
        _ => 0,
    }
}

/// [`input_delay`] for `MVMVA`, whose opcode chooses the operands: the first register
/// of the matrix and of the translation needs two, the second one.
fn mvmva_input_delay(opcode: u32, reg: u32) -> u64 {
    let matrix = [control::ROTATION, control::LIGHT, control::LIGHT_COLOUR]
        .get((opcode >> 17 & 3) as usize)
        .map(|&first| CONTROL + first as u32);
    let translation = [control::TRANSLATION, control::BACK_COLOUR, control::FAR_COLOUR]
        .get((opcode >> 13 & 3) as usize)
        .map(|&first| CONTROL + first as u32);
    let (x, y) = match opcode >> 15 & 3 {
        3 => (data::IR1 as u32, Some(data::IR1 as u32 + 1)),
        // X and Y share a register.
        number => (data::VXY0 as u32 + 2 * number, None),
    };
    if reg == x || Some(reg) == matrix || Some(reg) == translation {
        2
    } else if Some(reg) == y
        || reg
            .checked_sub(1)
            .is_some_and(|r| r >= CONTROL && (Some(r) == matrix || Some(r) == translation))
    {
        1
    } else {
        0
    }
}

impl Gte {
    /// Whether an opcode is a command of this coprocessor, not a move.
    pub fn is_command(opcode: u32) -> bool {
        opcode >> 25 == 0x4A00_0000 >> 25
    }

    /// The clock at which an instruction that needs the command to be over can go
    /// on: all but writes do. With a single cycle left nothing waits (nugget
    /// `store-results`).
    pub fn free_at(&self, clock: u64) -> u64 {
        if self.ready_at > clock + 1 {
            self.ready_at
        } else {
            clock
        }
    }

    /// Reads a register for the instruction at `now`.
    pub fn read_at(&mut self, now: Moment, reg: u32, control: bool) -> u32 {
        self.land(|write| write.over(write.delay, now));
        self.read(reg, control)
    }

    /// Writes a register on behalf of the instruction at `now`.
    pub fn write_at(&mut self, now: Moment, reg: u32, control: bool, value: u32) {
        self.land(|write| write.over(write.delay, now));
        let mut start = |reg: u32, value: u32, delay: u64| {
            let Moment { clock, instruction } = now;
            let write = Pending { instruction, clock: clock + 1, delay, reg, value };
            self.pending[self.pending_count as usize] = write;
            self.pending_count += 1;
        };
        if !control && reg as usize & 31 == data::IRGB {
            // IR1 and IR2 follow a cycle after IR3 (nugget `read-delay`).
            for (i, late) in [1, 1, 0].into_iter().enumerate() {
                let field = value >> (5 * i) & 0x1F;
                start((data::IR1 + i) as u32, field << 7, READ_DELAY + late);
            }
        } else {
            start(reg & 31 | if control { CONTROL } else { 0 }, value, READ_DELAY);
        }
    }

    /// Runs a command as the instruction at `now`. It reads the old value of an
    /// input written too shortly before, and that write then lands on top of
    /// whatever the command left in the register.
    pub fn command_at(&mut self, now: Moment, opcode: u32) {
        self.land(|write| {
            let late = write.delay - READ_DELAY;
            write.over(input_delay(opcode, write.reg) + late, now)
        });
        // Counted from the end of the instruction (nugget `timing`, "Gap").
        self.ready_at = now.clock + 1 + u64::from(self.command(opcode));
        self.commands += 1;
    }

    /// Finishes the writes for which `over` holds, in the order they were made.
    #[inline]
    fn land(&mut self, over: impl Fn(&Pending) -> bool) {
        let count = self.pending_count as usize;
        let mut kept = 0;
        for i in 0..count {
            let write = self.pending[i];
            if over(&write) {
                self.write(write.reg & 31, write.reg & CONTROL != 0, write.value);
            } else {
                self.pending[kept] = write;
                kept += 1;
            }
        }
        // Nothing stale stays behind, so that equal states compare as equal.
        self.pending[kept..count].fill(Pending::default());
        self.pending_count = kept as u64;
    }
}
