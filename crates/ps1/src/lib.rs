//! PlayStation emulation core, at its first stage: the processor
//! (`pipit-mips`) with its memory, interrupt controller and one DMA channel,
//! running console programs that print text. There are no pictures, sound,
//! discs or controllers yet, and no BIOS.
//!
//! The design and its reasons are in `docs/research/ps1-core-design.md`, the
//! sources in `docs/sources.md`. Comments name them briefly: "psx-spx", and
//! "nugget" for what its tests measured on consoles or expect.

pub mod compare;
pub mod dma;
pub mod exe;
pub mod irq;
pub mod memory;
mod placeholders;
pub mod report;
mod standin;

pub use exe::ExeError;
pub use memory::Bus;
pub use pipit_common::snapshot::StateError;
pub use pipit_mips::{Backend, Config, Cpu, Grain, Interpreter};
pub use standin::Stop;

use pipit_common::snapshot;
use serde::{Deserialize, Serialize};

const STATE_FORMAT: snapshot::Format = snapshot::Format { magic: *b"PIPS", version: 1 };

/// Everything a save state holds. There is deliberately no place in it for a
/// backend: what a translator keeps can always be made again.
#[derive(Serialize, Deserialize)]
pub struct Machine {
    pub cpu: Cpu,
    pub bus: Bus,
}

/// A whole PlayStation, running its processor with `B`.
///
/// Rule: `machine` and the memory arrays inside it stay at the same address as
/// long as the console exists, so that a translator can keep pointers to them.
pub struct Ps1<B = Interpreter> {
    pub machine: Box<Machine>,
    pub backend: B,
    /// Which program this is, so that a state of another one is refused.
    program_id: String,
}

impl Ps1 {
    /// A console with a program file (`PS-X EXE`) loaded, run by the interpreter.
    pub fn new(program: &[u8]) -> Result<Self, ExeError> {
        Self::with_backend(program, Interpreter)
    }
}

impl<B: Backend<Bus>> Ps1<B> {
    pub fn with_backend(program: &[u8], backend: B) -> Result<Self, ExeError> {
        let mut machine = Box::new(Machine { cpu: Cpu::new(), bus: Bus::new() });
        standin::install(&mut machine.bus);
        exe::load(program, &mut machine)?;
        let program_id = format!("EXE-{:08X}", fnv1a(program));
        Ok(Self { machine, backend, program_id })
    }

    /// Runs one step: an instruction, or an exception raised in front of one.
    /// A program that has stopped stays stopped.
    #[inline]
    pub fn step(&mut self) -> Option<Stop> {
        let Machine { cpu, bus } = &mut *self.machine;
        if bus.stop.is_none() {
            self.backend.run(&Config::PLAYSTATION, cpu, bus, 0, Grain::Instruction);
        }
        bus.stop
    }

    /// Runs until the program stops, for at most `max_instructions` steps.
    pub fn run(&mut self, max_instructions: u64) -> Stop {
        for _ in 0..max_instructions {
            if let Some(stop) = self.step() {
                return stop;
            }
        }
        self.machine.bus.stop.unwrap_or(Stop::Limit)
    }

    /// The bytes the program printed since the last call.
    pub fn take_text(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.machine.bus.text)
    }

    pub fn save_state(&self) -> Vec<u8> {
        let mut out = Vec::new();
        snapshot::write_into(&STATE_FORMAT, &self.program_id, &*self.machine, &mut out);
        out
    }

    /// A hash of the whole machine state, to check that two emulations agree.
    pub fn state_hash(&self) -> u64 {
        self.save_state().iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        })
    }

    /// Restores a state of the same program. One that cannot be read leaves the
    /// console as it was.
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), StateError> {
        let restored: Machine = snapshot::read(&STATE_FORMAT, &self.program_id, data)?;
        self.machine.cpu = restored.cpu;
        self.machine.bus.restore(restored.bus);
        self.backend.reset();
        Ok(())
    }

    /// The processor registers, for people.
    pub fn registers(&self) -> String {
        const NAMES: [&str; 32] = [
            "zero", "at", "v0", "v1", "a0", "a1", "a2", "a3", "t0", "t1", "t2", "t3", "t4", "t5",
            "t6", "t7", "s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "t8", "t9", "k0", "k1",
            "gp", "sp", "fp", "ra",
        ];
        let c = &self.machine.cpu;
        let mut out = String::new();
        for (i, (name, value)) in NAMES.iter().zip(c.gpr).enumerate() {
            out += &format!("{name:>4}={value:08X}{}", if i % 8 == 7 { "\n" } else { " " });
        }
        out + &format!(
            "  pc={:08X}   hi={:08X}   lo={:08X}   sr={:08X} cause={:08X}  epc={:08X}\n\
             {} instructions, {} cycles",
            c.pc, c.hi, c.lo, c.sr, c.cause, c.epc, c.instructions, c.clock
        )
    }

    /// The instruction about to run, as it is in memory (the cache may hold an
    /// older one), and the registers that are not 0.
    pub fn trace_line(&self) -> String {
        let c = &self.machine.cpu;
        let opcode = self.machine.bus.peek_word(c.pc).unwrap_or(0);
        let mut line = format!("{:08X} {opcode:08X}", c.pc);
        for (i, value) in c.gpr.iter().enumerate().filter(|(_, &value)| value != 0) {
            line += &format!(" r{i}={value:X}");
        }
        line
    }
}

/// The 32-bit FNV-1a hash: starting value and multiplier are the algorithm's own.
fn fnv1a(data: &[u8]) -> u32 {
    data.iter().fold(0x811C_9DC5, |h, &b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}
