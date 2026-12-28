//! The MIPS R3000A as the PlayStation has it: registers, branch and load
//! delays, the system coprocessor with its exceptions, the instruction cache,
//! and the time multiplication and division take. Memory with its costs, the
//! interrupt line and coprocessor 2 come through the [`Bus`] trait.
//!
//! The model is one instruction at a time. `Cpu::pc` is the instruction about
//! to run and `Cpu::next_pc` the one after it; a branch only changes `next_pc`,
//! which is what makes the instruction behind it run first. A load puts its
//! value in `load_reg` and `load_value`, and it reaches the register one
//! instruction later.
//!
//! The rules and where each comes from are in `docs/research/ps1-core-design.md`;
//! the sources themselves are listed in `docs/sources.md`. Comments name them
//! briefly: "psx-spx", "IDT" (the software developer's guide) and "nugget"
//! (what its processor tests measured on consoles, or expect).

mod cop0;
mod icache;
mod interpreter;

pub use cop0::{cause, code, sr};
pub use icache::ICache;
pub use interpreter::{ends_block, Interpreter, Step};

use serde::{Deserialize, Serialize};

/// What differs between machines built around this processor. The PlayStation 2
/// has one too, at another clock speed and without the geometry coprocessor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// Cycles per second. The interpreter counts cycles and never reads this;
    /// it is for whoever turns them into seconds.
    pub clock_hz: u32,
    /// What the processor revision register reads.
    pub prid: u32,
    /// Whether something answers as coprocessor 2.
    pub cop2: bool,
}

impl Config {
    /// 44,100 Hz x 300h cycles per second, and revision 2 (both psx-spx).
    pub const PLAYSTATION: Config = Config { clock_hz: 33_868_800, prid: 2, cop2: true };
}

/// Nothing answered at the address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BusError;

/// What a console must provide for the processor to run on it.
///
/// Addresses are the program's own, all 32 bits, because the same memory is not
/// reachable through every region. `clock` is the time in cycles, exact at every
/// call; the bus adds what the access costs beyond the instruction's own cycle.
pub trait Bus {
    /// Reads `width` bytes, 1 to 4, from `addr`, the lowest byte touched. Three
    /// come only from `LWL` and `LWR`. The value is in the low bits.
    fn read(&mut self, clock: &mut u64, addr: u32, width: u32) -> Result<u32, BusError>;
    /// Writes `width` bytes at `addr`. `value` is the whole register, shifted so
    /// that its low byte belongs at `addr`: narrow stores to some PlayStation
    /// registers write all of it, while memory takes only `width` bytes.
    fn write(&mut self, clock: &mut u64, addr: u32, width: u32, value: u32)
        -> Result<(), BusError>;
    /// Reads up to `want` words of code from `addr` and returns how many came,
    /// at least 1. Fewer than `want` when that memory does not fill whole lines.
    fn fetch(
        &mut self,
        clock: &mut u64,
        addr: u32,
        want: u32,
        out: &mut [u32; 4],
    ) -> Result<u32, BusError>;
    /// The interrupt controller's output.
    fn irq_line(&self) -> bool;
    /// The cycle at which something next happens beside the processor. A run ends
    /// there at the latest, and an access can bring it nearer.
    fn deadline(&self) -> u64 {
        u64::MAX
    }
    /// A `break` instruction: true when the machine handled it, false to raise
    /// the exception. Any load has reached its register, and `cpu.pc` is already
    /// the following instruction; the machine sets `pc` and `next_pc` to go
    /// somewhere else.
    fn breakpoint(&mut self, cpu: &mut Cpu, opcode: u32) -> bool {
        let _ = (cpu, opcode);
        false
    }
    /// Reads a data or control register of coprocessor 2.
    fn cop2_read(&mut self, clock: &mut u64, reg: u32, control: bool) -> u32 {
        let _ = (clock, reg, control);
        0
    }
    /// Writes a data or control register of coprocessor 2.
    fn cop2_write(&mut self, clock: &mut u64, reg: u32, control: bool, value: u32) {
        let _ = (clock, reg, control, value);
    }
    /// Runs a coprocessor 2 command, the low 25 bits of its opcode.
    fn cop2_command(&mut self, clock: &mut u64, command: u32) {
        let _ = (clock, command);
    }
}

/// How often interrupts and the end of a run are looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grain {
    /// Before every instruction.
    Instruction,
    /// Between blocks only, as [`ends_block`] cuts them. For comparing the
    /// interpreter with a translator, which can only stop there.
    Block,
}

/// Something that runs the processor: the interpreter, or later a translator.
/// All must leave the same registers, cache, memory and clock at every boundary.
pub trait Backend<B: Bus> {
    /// Runs at least one step, and on until `cpu.clock` has reached `until` or the
    /// bus's deadline, checked at each boundary of `grain`.
    fn run(&mut self, config: &Config, cpu: &mut Cpu, bus: &mut B, until: u64, grain: Grain);
    /// Memory was replaced from outside (a state or a program was loaded):
    /// forget everything derived from it.
    fn reset(&mut self) {}
}

/// The whole state of the processor, in a fixed layout with no pointers, so that
/// a translator can reach every field by its offset.
#[repr(C)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cpu {
    pub gpr: [u32; 32],
    pub hi: u32,
    pub lo: u32,
    /// The instruction about to run.
    pub pc: u32,
    /// The one after it: the branch target inside a taken delay slot.
    pub next_pc: u32,
    /// Whether `pc` is a delay slot: 0 no, 1 of a branch not taken, 2 of a taken one.
    pub branch: u32,
    /// The address of that branch.
    pub branch_pc: u32,
    /// The register a load is on its way to, 0 for none.
    pub load_reg: u32,
    pub load_value: u32,
    /// 1 when a data bus error is waiting to be raised.
    pub bus_error: u32,
    pub sr: u32,
    /// Without bit 10, which is the bus's interrupt line itself.
    pub cause: u32,
    pub epc: u32,
    pub bad_vaddr: u32,
    pub tar: u32,
    pub dcic: u32,
    pub bpc: u32,
    pub bpcm: u32,
    pub bda: u32,
    pub bdam: u32,
    /// The cache control register, at [`BCC`].
    pub bcc: u32,
    /// Cycles since power-on.
    pub clock: u64,
    /// The clock at which HI and LO can be read.
    pub muldiv_ready: u64,
    /// Instructions run since power-on (statistics; not timing).
    pub instructions: u64,
    pub icache: ICache,
}

/// The address of the cache control register, inside the processor.
pub const BCC: u32 = 0xFFFE_0130;
/// Cache control bit 2: isolated accesses reach the tags (psx-spx).
pub(crate) const BCC_TAG: u32 = 1 << 2;
/// Cache control bits 8-9: 0 fills two words from the start of a line, 1 four (psx-spx).
pub(crate) const BCC_REFILL: u32 = 3 << 8;
/// Cache control bit 11: the instruction cache is on (psx-spx).
pub(crate) const BCC_ICACHE: u32 = 1 << 11;
/// Cache control bits 6 and 10 always read 0 (psx-spx).
pub(crate) const BCC_MASK: u32 = !(1 << 6 | 1 << 10);
/// What the console's own start-up code leaves in it, the same on every model
/// nugget measured (`bus-boundary`): cache on, four words a fill.
const BCC_AFTER_START_UP: u32 = 0x0001_E988;

/// Where the processor starts (IDT, psx-spx).
const RESET_VECTOR: u32 = 0xBFC0_0000;

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    /// The processor at power-on: at the reset vector, in kernel mode, with
    /// interrupts off and exceptions going to the ROM (IDT). The rest is
    /// undefined on hardware and 0 here, except the cache control register.
    pub fn new() -> Self {
        Self {
            gpr: [0; 32],
            hi: 0,
            lo: 0,
            pc: RESET_VECTOR,
            next_pc: RESET_VECTOR + 4,
            branch: 0,
            branch_pc: 0,
            load_reg: 0,
            load_value: 0,
            bus_error: 0,
            sr: sr::BEV,
            cause: 0,
            epc: 0,
            bad_vaddr: 0,
            tar: 0,
            dcic: 0,
            bpc: 0,
            bpcm: 0,
            bda: 0,
            bdam: 0,
            bcc: BCC_AFTER_START_UP,
            clock: 0,
            muldiv_ready: 0,
            instructions: 0,
            icache: ICache::default(),
        }
    }

    /// Continues at `addr`, outside any delay slot.
    pub fn jump(&mut self, addr: u32) {
        self.pc = addr;
        self.next_pc = addr.wrapping_add(4);
        self.branch = 0;
    }
}
