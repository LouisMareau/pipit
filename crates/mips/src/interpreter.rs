//! The interpreter: the reference every other backend is compared with.
//!
//! Encodings are the MIPS I ones (IDT's instruction reference, table 3.2).

use crate::cop0::{Place, Trap};
use crate::gte::{Gte, Moment};
use crate::{code, sr, Backend, Bus, BusError, Config, Cpu, Grain, ICache, BCC, BCC_MASK};

/// Runs one instruction at a time and keeps no state of its own.
#[derive(Clone, Copy, Debug, Default)]
pub struct Interpreter;

/// What a step did, as far as the end of a block depends on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    /// 0 when nothing was fetched.
    pub opcode: u32,
    /// The instruction sat in a delay slot.
    pub in_slot: bool,
    /// An exception, a `break` the machine handled, or a store to the cache
    /// control register.
    pub event: bool,
}

/// The most instructions in a block, not counting a last delay slot.
///
/// Own choice, set in `docs/research/ps1-core-design.md`, which gives no reason for
/// the number; it is not a fact about the processor.
const BLOCK_LENGTH: u32 = 64;

/// Whether a block ends after `step`, its `length`th instruction, which left the
/// processor as `cpu`. Every backend must cut blocks here, so that two of them
/// can be compared at [`Grain::Block`].
#[inline]
pub fn ends_block(step: &Step, cpu: &Cpu, length: u32) -> bool {
    step.event
        || step.in_slot && !is_branch(step.opcode)
        || writes_cop0(step.opcode)
        || length > BLOCK_LENGTH
        || length == BLOCK_LENGTH && cpu.branch == 0
}

fn is_branch(opcode: u32) -> bool {
    match opcode >> 26 {
        0x00 => matches!(opcode & 0x3F, 0x08 | 0x09),
        0x01..=0x07 => true,
        0x10..=0x13 => opcode >> 21 & 0x1F == 8,
        _ => false,
    }
}

/// `MTC0` and `RFE`, the two that can let an interrupt in or change the mode.
fn writes_cop0(opcode: u32) -> bool {
    opcode >> 26 == 0x10 && (opcode >> 21 & 0x1F == 4 || opcode & 1 << 25 != 0)
}

impl<B: Bus> Backend<B> for Interpreter {
    fn run(&mut self, config: &Config, cpu: &mut Cpu, bus: &mut B, until: u64, grain: Grain) {
        let mut length = 0;
        loop {
            let step = step(config, cpu, bus, length == 0);
            length += 1;
            if grain == Grain::Instruction || ends_block(&step, cpu, length) {
                if cpu.clock >= until.min(bus.deadline()) {
                    return;
                }
                length = 0;
            }
        }
    }
}

/// Runs one instruction, or raises what is waiting in front of it.
#[inline]
fn step<B: Bus>(config: &Config, cpu: &mut Cpu, bus: &mut B, interrupts: bool) -> Step {
    let place = Place::of(cpu);
    let mut step = Step { opcode: 0, in_slot: place.branch != 0, event: false };
    let mut interrupt_behind = false;
    let fetched = if cpu.bus_error != 0 {
        // Consoles report a data bus error with the address after the access
        // (nugget `bus-boundary`, four models). An access in a delay slot was not
        // measured; it is reported at the branch target.
        cpu.bus_error = 0;
        Err(Trap::new(code::BUS_DATA))
    } else if interrupts && cpu.interrupt_due(bus.irq_line()) {
        // A command of the geometry coprocessor still runs, although EPC points at
        // it (psx-spx, "Interrupts vs GTE Commands"), so handlers skip it when they
        // return. That a delay slot is no exception to this is an assumption.
        interrupt_behind = gte_command_next(config, cpu, bus);
        if interrupt_behind {
            fetch(cpu, bus)
        } else {
            Err(Trap::new(code::INTERRUPT))
        }
    } else {
        fetch(cpu, bus)
    };
    let result = match fetched {
        Ok(opcode) => {
            step.opcode = opcode;
            cpu.instructions += 1;
            execute(config, cpu, bus, opcode, &place)
        }
        Err(trap) => {
            Load::take(cpu).land(cpu);
            Err(trap)
        }
    };
    match result {
        Ok(_) if interrupt_behind => {
            cpu.raise(&place, Trap::new(code::INTERRUPT));
            step.event = true;
        }
        Ok(event) => step.event = event,
        Err(trap) => {
            cpu.raise(&place, trap);
            step.event = true;
        }
    }
    // One cycle for every instruction (psx-spx). An exception raised in front of
    // one is charged the same, which nobody measured.
    cpu.clock += 1;
    step
}

/// Whether the instruction about to run is a command the geometry coprocessor will
/// take. Looks without fetching, so an interrupt costs the same as elsewhere.
#[cold]
fn gte_command_next<B: Bus>(config: &Config, cpu: &Cpu, bus: &mut B) -> bool {
    let pc = cpu.pc;
    if !config.gte || cpu.sr & sr::CU0 << 2 == 0 || pc & 3 != 0 || outside_user_area(cpu, pc) {
        return false;
    }
    let opcode = cpu.icache.peek(pc, cpu.bcc).or_else(|| {
        let mut words = [0; 4];
        bus.fetch(&mut 0, pc, 1, &mut words).ok().map(|_| words[0])
    });
    opcode.is_some_and(Gte::is_command)
}

#[inline]
fn fetch<B: Bus>(cpu: &mut Cpu, bus: &mut B) -> Result<u32, Trap> {
    let pc = cpu.pc;
    if pc & 3 != 0 || outside_user_area(cpu, pc) {
        return Err(Trap::address(code::ADDRESS_LOAD, pc));
    }
    let clock = &mut cpu.clock;
    if ICache::covers(pc, cpu.bcc) {
        return Ok(cpu.icache.fetch(pc, cpu.bcc, |want, out| bus.fetch(clock, pc, want, out))?);
    }
    let mut words = [0; 4];
    bus.fetch(clock, pc, 1, &mut words)?;
    Ok(words[0])
}

#[inline]
fn outside_user_area(cpu: &Cpu, addr: u32) -> bool {
    addr >> 31 != 0 && cpu.sr & sr::KUC != 0
}

/// The load that was on its way when an instruction started.
#[derive(Clone, Copy)]
struct Load {
    reg: u32,
    value: u32,
}

impl Load {
    #[inline]
    fn take(cpu: &mut Cpu) -> Self {
        let load = Self { reg: cpu.load_reg, value: cpu.load_value };
        cpu.load_reg = 0;
        cpu.load_value = 0;
        load
    }

    #[inline]
    fn land(self, cpu: &mut Cpu) {
        cpu.gpr[self.reg as usize & 31] = self.value;
        cpu.gpr[0] = 0;
    }
}

/// An instruction being executed, with its operands.
///
/// Its registers are read first, then the load in front of it lands, then it
/// does its work. So it sees the old value of that register, and what it writes
/// itself wins.
struct Instruction<'a, B: Bus> {
    cpu: &'a mut Cpu,
    bus: &'a mut B,
    opcode: u32,
    /// The registers named by the `rs` and `rt` fields.
    rs: u32,
    rt: u32,
    /// The load that has just landed.
    landed: Load,
    /// The address of this instruction.
    pc: u32,
}

/// Runs `opcode`, which was at `place`. Returns whether it was an event for
/// [`Step`], or the exception it raises.
#[inline]
fn execute<B: Bus>(
    config: &Config,
    cpu: &mut Cpu,
    bus: &mut B,
    opcode: u32,
    place: &Place,
) -> Result<bool, Trap> {
    cpu.pc = cpu.next_pc;
    cpu.next_pc = cpu.pc.wrapping_add(4);
    cpu.branch = 0;
    let rs = cpu.gpr[(opcode >> 21 & 31) as usize];
    let rt = cpu.gpr[(opcode >> 16 & 31) as usize];
    let landed = Load::take(cpu);
    landed.land(cpu);
    Instruction { cpu, bus, opcode, rs, rt, landed, pc: place.pc }.run(config)
}

impl<B: Bus> Instruction<'_, B> {
    #[inline]
    fn rt_field(&self) -> u32 {
        self.opcode >> 16 & 31
    }

    #[inline]
    fn rd_field(&self) -> u32 {
        self.opcode >> 11 & 31
    }

    /// The low 16 bits, sign-extended.
    #[inline]
    fn signed(&self) -> u32 {
        self.opcode as i16 as u32
    }

    /// The low 16 bits, zero-extended.
    #[inline]
    fn unsigned(&self) -> u32 {
        self.opcode & 0xFFFF
    }

    #[inline]
    fn set(&mut self, reg: u32, value: u32) {
        self.cpu.gpr[reg as usize & 31] = value;
        self.cpu.gpr[0] = 0;
    }

    /// Starts a load into the `rt` register. One already on its way to the same
    /// register is cancelled: the register keeps its old value for one more
    /// instruction.
    #[inline]
    fn start_load(&mut self, value: u32) {
        let reg = self.rt_field();
        if reg == 0 {
            return;
        }
        if self.landed.reg == reg {
            self.cpu.gpr[reg as usize] = self.rt;
        }
        self.cpu.load_reg = reg;
        self.cpu.load_value = value;
    }

    /// The next instruction is a delay slot, whether the branch is taken or not.
    #[inline]
    fn branch(&mut self, taken: bool, target: u32) {
        self.cpu.branch = 1;
        self.cpu.branch_pc = self.pc;
        if taken {
            self.cpu.branch = 2;
            self.cpu.next_pc = target;
        }
    }

    /// Offsets count from the instruction in the delay slot, which is not always
    /// the one 4 further on: a branch can sit in the slot of another.
    #[inline]
    fn branch_by_offset(&mut self, taken: bool) {
        let target = self.cpu.pc.wrapping_add(self.signed() << 2);
        self.branch(taken, target);
    }

    /// Where a linking branch returns to: after its delay slot.
    #[inline]
    fn link(&mut self, reg: u32) {
        self.set(reg, self.cpu.next_pc);
    }

    #[inline]
    fn run(mut self, config: &Config) -> Result<bool, Trap> {
        let (rs, rt) = (self.rs, self.rt);
        let to = self.rt_field();
        match self.opcode >> 26 {
            0x00 => return self.special(),
            0x01 => {
                // BLTZ, BGEZ, BLTZAL, BGEZAL. The other values of the `rt` field
                // fall into these four: bit 0 is the test, and only 16 and 17
                // link (the r3000 data has all 32). They link even when not taken.
                let negative = (rs as i32) < 0;
                if to & 0x1E == 0x10 {
                    self.link(31);
                }
                self.branch_by_offset(negative == (to & 1 == 0));
            }
            op @ (0x02 | 0x03) => {
                let target = self.cpu.pc & 0xF000_0000 | (self.opcode & 0x03FF_FFFF) << 2;
                if op == 0x03 {
                    self.link(31);
                }
                self.branch(true, target);
            }
            0x04 => self.branch_by_offset(rs == rt),
            0x05 => self.branch_by_offset(rs != rt),
            0x06 => self.branch_by_offset(rs as i32 <= 0),
            0x07 => self.branch_by_offset(rs as i32 > 0),
            0x08 => self.set_checked(to, (rs as i32).checked_add(self.signed() as i32))?,
            0x09 => self.set(to, rs.wrapping_add(self.signed())),
            0x0A => self.set(to, ((rs as i32) < self.signed() as i32) as u32),
            0x0B => self.set(to, (rs < self.signed()) as u32),
            0x0C => self.set(to, rs & self.unsigned()),
            0x0D => self.set(to, rs | self.unsigned()),
            0x0E => self.set(to, rs ^ self.unsigned()),
            0x0F => self.set(to, self.opcode << 16),
            0x10 => self.cop0(config)?,
            0x11 | 0x13 => self.cop_absent()?,
            0x12 => self.cop2(config)?,
            0x20 => self.load(1, |v| v as i8 as u32)?,
            0x21 => self.load(2, |v| v as i16 as u32)?,
            0x22 => self.load_left()?,
            0x23 => self.load(4, |v| v)?,
            0x24 => self.load(1, |v| v)?,
            0x25 => self.load(2, |v| v)?,
            0x26 => self.load_right()?,
            0x28 => return self.store(1),
            0x29 => return self.store(2),
            0x2A => return self.store_left(),
            0x2B => return self.store(4),
            0x2E => return self.store_right(),
            // LWC2 and SWC2.
            0x32 => {
                self.need_cop2(config)?;
                let addr = self.aligned(4, code::ADDRESS_LOAD)?;
                if let Some(value) = self.read(addr, 4) {
                    let now = self.now();
                    self.cpu.gte.write_at(now, to, false, value);
                }
            }
            0x3A => {
                self.need_cop2(config)?;
                let addr = self.aligned(4, code::ADDRESS_STORE)?;
                self.wait_for_gte();
                let now = self.now();
                let value = self.cpu.gte.read_at(now, to, false);
                return Ok(self.write(addr, 4, value));
            }
            // LWCz and SWCz of the coprocessors without data registers: refused
            // unless switched on, and then without effect. For coprocessor 0 that
            // holds in kernel mode too (nugget `cop0-sr`).
            0x30 | 0x31 | 0x33 | 0x38 | 0x39 | 0x3B => self.need_enabled()?,
            _ => return Err(Trap::new(code::RESERVED)),
        }
        Ok(false)
    }

    /// Opcode 0: the operation is in the low six bits.
    #[inline]
    fn special(mut self) -> Result<bool, Trap> {
        let (rs, rt) = (self.rs, self.rt);
        let to = self.rd_field();
        let shift = self.opcode >> 6 & 31;
        match self.opcode & 0x3F {
            0x00 => self.set(to, rt << shift),
            0x02 => self.set(to, rt >> shift),
            0x03 => self.set(to, (rt as i32 >> shift) as u32),
            // Shifts by a register use its low five bits.
            0x04 => self.set(to, rt << (rs & 31)),
            0x06 => self.set(to, rt >> (rs & 31)),
            0x07 => self.set(to, (rt as i32 >> (rs & 31)) as u32),
            0x08 => self.branch(true, rs),
            0x09 => {
                self.link(to);
                self.branch(true, rs);
            }
            0x0C => return Err(Trap::new(code::SYSCALL)),
            0x0D => {
                if self.bus.breakpoint(self.cpu, self.opcode) {
                    return Ok(true);
                }
                return Err(Trap::new(code::BREAK));
            }
            0x10 => {
                self.wait_for_muldiv();
                self.set(to, self.cpu.hi);
            }
            0x11 => {
                self.cancel_muldiv();
                self.cpu.hi = rs;
            }
            0x12 => {
                self.wait_for_muldiv();
                self.set(to, self.cpu.lo);
            }
            0x13 => {
                self.cancel_muldiv();
                self.cpu.lo = rs;
            }
            0x18 => {
                let product = rs as i32 as i64 * rt as i32 as i64;
                // A negative number is as fast as the positive one it mirrors.
                self.multiplied(product as u64, rs ^ (rs as i32 >> 31) as u32);
            }
            0x19 => self.multiplied(rs as u64 * rt as u64, rs),
            0x1A => self.divided(match (rs as i32, rt as i32) {
                // Dividing by zero raises nothing and gives these (psx-spx).
                (n, 0) => (rs, if n < 0 { 1 } else { u32::MAX }),
                // 80000000h / -1 does not fit; wrapping gives what the hardware does.
                (n, d) => (n.wrapping_rem(d) as u32, n.wrapping_div(d) as u32),
            }),
            0x1B => self.divided(match rt {
                0 => (rs, u32::MAX),
                d => (rs % d, rs / d),
            }),
            0x20 => self.set_checked(to, (rs as i32).checked_add(rt as i32))?,
            0x21 => self.set(to, rs.wrapping_add(rt)),
            0x22 => self.set_checked(to, (rs as i32).checked_sub(rt as i32))?,
            0x23 => self.set(to, rs.wrapping_sub(rt)),
            0x24 => self.set(to, rs & rt),
            0x25 => self.set(to, rs | rt),
            0x26 => self.set(to, rs ^ rt),
            0x27 => self.set(to, !(rs | rt)),
            0x2A => self.set(to, ((rs as i32) < rt as i32) as u32),
            0x2B => self.set(to, (rs < rt) as u32),
            _ => return Err(Trap::new(code::RESERVED)),
        }
        Ok(false)
    }

    /// Writes a sum or difference, or raises an overflow and leaves the register.
    #[inline]
    fn set_checked(&mut self, reg: u32, value: Option<i32>) -> Result<(), Trap> {
        self.set(reg, value.ok_or(Trap::new(code::OVERFLOW))? as u32);
        Ok(())
    }

    // --- Multiply and divide ---

    /// The product is ready after 6, 9 or 13 cycles, by the size of `rs` (psx-spx).
    fn multiplied(&mut self, product: u64, size: u32) {
        self.cpu.hi = (product >> 32) as u32;
        self.cpu.lo = product as u32;
        self.muldiv_takes(match size {
            0..=0x7FF => 6,
            0x800..=0xF_FFFF => 9,
            _ => 13,
        });
    }

    /// A division always takes 36 cycles (psx-spx).
    fn divided(&mut self, (hi, lo): (u32, u32)) {
        self.cpu.hi = hi;
        self.cpu.lo = lo;
        self.muldiv_takes(36);
    }

    /// Counted from the end of the instruction that starts it, so that as many
    /// one-cycle instructions fit in between without a wait (psx-spx's example).
    fn muldiv_takes(&mut self, cycles: u64) {
        self.cpu.muldiv_ready = self.cpu.clock + 1 + cycles;
    }

    fn wait_for_muldiv(&mut self) {
        self.cpu.clock = self.cpu.clock.max(self.cpu.muldiv_ready);
    }

    /// Writing HI or LO stops a running multiplication, so nothing waits for it
    /// (nugget `mult-timing`, measured on two consoles). Not measured for a
    /// division; assumed to be the same. The console leaves the other register
    /// half computed; here it already holds the finished result.
    fn cancel_muldiv(&mut self) {
        self.cpu.muldiv_ready = self.cpu.clock;
    }

    // --- Loads and stores ---

    /// `rs` plus the offset, checked for user mode. `code` is the exception.
    #[inline]
    fn address(&self, code: u32) -> Result<u32, Trap> {
        self.aligned(1, code)
    }

    /// The same, and a multiple of `width`.
    #[inline]
    fn aligned(&self, width: u32, code: u32) -> Result<u32, Trap> {
        let addr = self.rs.wrapping_add(self.signed());
        if addr & (width - 1) != 0 || outside_user_area(self.cpu, addr) {
            return Err(Trap::address(code, addr));
        }
        Ok(addr)
    }

    /// Reads `width` bytes, or notes a bus error for the next step.
    #[inline]
    fn read(&mut self, addr: u32, width: u32) -> Option<u32> {
        let mask = u32::MAX >> (32 - 8 * width);
        let cpu = &mut *self.cpu;
        if cpu.sr & sr::ISC != 0 {
            return Some(cpu.icache.isolated_read(addr, cpu.bcc) >> (8 * (addr & 3)) & mask);
        }
        if addr == BCC {
            return Some(cpu.bcc & mask);
        }
        match self.bus.read(&mut cpu.clock, addr, width) {
            Ok(value) => Some(value & mask),
            Err(BusError) => {
                cpu.bus_error = 1;
                None
            }
        }
    }

    /// Writes `width` bytes, or notes a bus error for the next step. Returns
    /// whether that changed the cache control register, an event for [`Step`].
    #[inline]
    fn write(&mut self, addr: u32, width: u32, value: u32) -> bool {
        let cpu = &mut *self.cpu;
        if cpu.sr & sr::ISC != 0 {
            cpu.icache.isolated_write(addr, cpu.bcc, value);
            return false;
        }
        if addr == BCC && width == 4 {
            cpu.bcc = value & BCC_MASK;
            return true;
        }
        if self.bus.write(&mut cpu.clock, addr, width, value).is_err() {
            cpu.bus_error = 1;
        }
        false
    }

    #[inline]
    fn load(&mut self, width: u32, extend: impl FnOnce(u32) -> u32) -> Result<(), Trap> {
        let addr = self.aligned(width, code::ADDRESS_LOAD)?;
        if let Some(value) = self.read(addr, width) {
            self.start_load(extend(value));
        }
        Ok(())
    }

    /// What `LWL` and `LWR` merge into: the value on its way to the same register
    /// if there is one, which is what makes the pair work without a gap.
    fn merge_base(&self) -> u32 {
        if self.landed.reg == self.rt_field() {
            self.landed.value
        } else {
            self.rt
        }
    }

    /// `LWL`: the bytes from the start of the word up to the address, into the
    /// top of the register.
    fn load_left(&mut self) -> Result<(), Trap> {
        let addr = self.address(code::ADDRESS_LOAD)?;
        let width = (addr & 3) + 1;
        if let Some(value) = self.read(addr & !3, width) {
            let shift = 32 - 8 * width;
            let kept = self.merge_base() & !(u32::MAX << shift);
            self.start_load(kept | value << shift);
        }
        Ok(())
    }

    /// `LWR`: the bytes from the address to the end of the word, into the bottom.
    fn load_right(&mut self) -> Result<(), Trap> {
        let addr = self.address(code::ADDRESS_LOAD)?;
        let width = 4 - (addr & 3);
        if let Some(value) = self.read(addr, width) {
            let kept = self.merge_base() & !(u32::MAX >> (32 - 8 * width));
            self.start_load(kept | value);
        }
        Ok(())
    }

    #[inline]
    fn store(&mut self, width: u32) -> Result<bool, Trap> {
        let addr = self.aligned(width, code::ADDRESS_STORE)?;
        Ok(self.write(addr, width, self.rt))
    }

    /// `SWL`: the top of the register, into the bytes up to the address.
    fn store_left(&mut self) -> Result<bool, Trap> {
        let addr = self.address(code::ADDRESS_STORE)?;
        let width = (addr & 3) + 1;
        Ok(self.write(addr & !3, width, self.rt >> (32 - 8 * width)))
    }

    /// `SWR`: the bottom of the register, into the bytes from the address on.
    fn store_right(&mut self) -> Result<bool, Trap> {
        let addr = self.address(code::ADDRESS_STORE)?;
        Ok(self.write(addr, 4 - (addr & 3), self.rt))
    }

    // --- Coprocessors ---

    /// Raises "coprocessor unusable" unless the status register switches on the
    /// one this opcode names, in bits 26-27.
    fn need_enabled(&self) -> Result<(), Trap> {
        let number = self.opcode >> 26 & 3;
        if self.cpu.sr & sr::CU0 << number == 0 {
            return Err(Trap::unusable(number));
        }
        Ok(())
    }

    fn need_cop2(&self, config: &Config) -> Result<(), Trap> {
        if !config.gte {
            return Err(Trap::unusable(2));
        }
        self.need_enabled()
    }

    /// This instruction, for the geometry coprocessor.
    #[inline]
    fn now(&self) -> Moment {
        Moment { clock: self.cpu.clock, instruction: self.cpu.instructions }
    }

    /// Reading from the geometry coprocessor or giving it a command waits until the
    /// one before is over.
    #[inline]
    fn wait_for_gte(&mut self) {
        self.cpu.clock = self.cpu.gte.free_at(self.cpu.clock);
    }

    /// `BCzF` and `BCzT`. No coprocessor drives its condition, which reads false:
    /// the first always branches, the second never, for all four (nugget
    /// `cop-branch`). Only bit 0 of the `rt` field matters.
    fn cop_branch(&mut self) {
        self.branch_by_offset(self.rt_field() & 1 == 0);
    }

    fn cop0(&mut self, config: &Config) -> Result<(), Trap> {
        match self.opcode >> 21 & 31 {
            0 => {
                let line = self.bus.irq_line();
                let value = self.cpu.cop0_read(config, self.rd_field(), line)?;
                self.start_load(value);
            }
            4 => self.cpu.cop0_write(self.rd_field(), self.rt)?,
            // Unlike the moves, this needs the status bit in kernel mode too.
            8 => {
                self.need_enabled()?;
                self.cop_branch();
            }
            16..=31 => {
                if !self.cpu.cop0_usable() {
                    return Err(Trap::unusable(0));
                }
                // RFE is the only command; the others are for address translation.
                if self.opcode & 0x3F != 0x10 {
                    return Err(Trap::new(code::RESERVED));
                }
                self.cpu.return_from_exception();
            }
            // There are no control registers, in either mode (nugget `cop0-sr`).
            _ => return Err(Trap::new(code::RESERVED)),
        }
        Ok(())
    }

    /// Coprocessors 1 and 3 do not exist. Switched on, they raise nothing and
    /// their registers read leftovers on a console (nugget `cop0-sr`), 0 here.
    fn cop_absent(&mut self) -> Result<(), Trap> {
        self.need_enabled()?;
        match self.opcode >> 21 & 31 {
            0 | 2 => self.start_load(0),
            8 => self.cop_branch(),
            _ => {}
        }
        Ok(())
    }

    fn cop2(&mut self, config: &Config) -> Result<(), Trap> {
        self.need_cop2(config)?;
        let reg = self.rd_field();
        match self.opcode >> 21 & 31 {
            field @ (0 | 2) => {
                self.wait_for_gte();
                let now = self.now();
                let value = self.cpu.gte.read_at(now, reg, field == 2);
                self.start_load(value);
            }
            // A write waits for nothing.
            field @ (4 | 6) => {
                let now = self.now();
                self.cpu.gte.write_at(now, reg, field == 6, self.rt);
            }
            8 => self.cop_branch(),
            16..=31 => {
                self.wait_for_gte();
                let now = self.now();
                self.cpu.gte.command_at(now, self.opcode);
            }
            // No meaning is documented for the rest; they do nothing here.
            _ => {}
        }
        Ok(())
    }
}
