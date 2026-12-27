//! Coprocessor 0: the status and cause registers, exceptions, and the return
//! from them.

use crate::{BusError, Config, Cpu};

/// Bits of the status register.
pub mod sr {
    /// Interrupts are on.
    pub const IEC: u32 = 1 << 0;
    /// User mode: only addresses below 80000000h.
    pub const KUC: u32 = 1 << 1;
    /// Loads and stores reach the instruction cache instead of memory.
    pub const ISC: u32 = 1 << 16;
    /// Exceptions go to the ROM instead of RAM.
    pub const BEV: u32 = 1 << 22;
    /// Coprocessor 0 can be used, for what kernel mode does not allow already.
    /// Coprocessors 1 to 3 follow in the next bits.
    pub const CU0: u32 = 1 << 28;
    /// The bits that exist. The others read 0 whatever is written (nugget
    /// `cop0-sr`, five models): 0-5, 8-19, 22 and 28-31.
    pub const MASK: u32 = 0xF04F_FF3F;
}

/// Bits of the cause register.
pub mod cause {
    /// The two interrupts a program can raise itself.
    pub const SOFTWARE: u32 = 3 << 8;
    /// The interrupt controller's line.
    pub const LINE: u32 = 1 << 10;
    /// The exception happened in the delay slot of a taken branch.
    pub const BT: u32 = 1 << 30;
    /// The exception happened in a delay slot; EPC is the branch.
    pub const BD: u32 = 1 << 31;
}

/// Exception codes, in bits 2-6 of the cause register (psx-spx).
pub mod code {
    pub const INTERRUPT: u32 = 0;
    pub const ADDRESS_LOAD: u32 = 4;
    pub const ADDRESS_STORE: u32 = 5;
    pub const BUS_FETCH: u32 = 6;
    pub const BUS_DATA: u32 = 7;
    pub const SYSCALL: u32 = 8;
    pub const BREAK: u32 = 9;
    pub const RESERVED: u32 = 10;
    pub const COPROCESSOR: u32 = 11;
    pub const OVERFLOW: u32 = 12;
}

/// The bits of DCIC, register 7, that can be written: 0-5, 12-15 and 23-31 (psx-spx).
const DCIC_MASK: u32 = 0xFF80_F03F;

/// An exception about to be raised.
pub(crate) struct Trap {
    code: u32,
    /// Which coprocessor was missing, for "coprocessor unusable" only.
    coprocessor: u32,
    /// Only address errors record the address.
    bad_vaddr: Option<u32>,
}

impl Trap {
    pub(crate) const fn new(code: u32) -> Self {
        Self { code, coprocessor: 0, bad_vaddr: None }
    }

    pub(crate) const fn address(code: u32, addr: u32) -> Self {
        Self { code, coprocessor: 0, bad_vaddr: Some(addr) }
    }

    pub(crate) const fn unusable(coprocessor: u32) -> Self {
        Self { code: code::COPROCESSOR, coprocessor, bad_vaddr: None }
    }
}

impl From<BusError> for Trap {
    /// For fetches. A data bus error waits in `Cpu::bus_error` instead.
    fn from(_: BusError) -> Self {
        Self::new(code::BUS_FETCH)
    }
}

/// Where an instruction sits, as its exceptions report it.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub(crate) pc: u32,
    pub(crate) branch: u32,
    branch_pc: u32,
    /// The instruction after it: the branch target in a taken delay slot.
    next_pc: u32,
}

impl Place {
    /// The instruction about to run.
    #[inline]
    pub(crate) fn of(cpu: &Cpu) -> Self {
        Self { pc: cpu.pc, branch: cpu.branch, branch_pc: cpu.branch_pc, next_pc: cpu.next_pc }
    }
}

impl Cpu {
    /// Goes to the exception handler on behalf of the instruction at `place`.
    pub(crate) fn raise(&mut self, place: &Place, trap: Trap) {
        self.cause = self.cause & cause::SOFTWARE | trap.code << 2 | trap.coprocessor << 28;
        self.epc = place.pc;
        if place.branch != 0 {
            // The branch's own address, not "4 before": a delay slot reached
            // through a jump is elsewhere (nugget `cpu_SYSCALL_in_nested_delay_slot`).
            self.epc = place.branch_pc;
            self.cause |= cause::BD;
        }
        if place.branch == 2 {
            self.cause |= cause::BT;
            self.tar = place.next_pc;
        }
        if let Some(addr) = trap.bad_vaddr {
            self.bad_vaddr = addr;
        }
        // The three pairs of mode bits move up by one: kernel mode, interrupts off.
        self.sr = self.sr & !0x3F | self.sr << 2 & 0x3F;
        self.jump(if self.sr & sr::BEV != 0 { 0xBFC0_0180 } else { 0x8000_0080 });
    }

    /// `RFE`: the mode bits move back down; the oldest pair stays as it is.
    pub fn return_from_exception(&mut self) {
        self.sr = self.sr & !0xF | self.sr >> 2 & 0xF;
    }

    #[inline]
    pub(crate) fn interrupt_due(&self, line: bool) -> bool {
        self.sr & sr::IEC != 0 && self.sr & self.cause_with(line) & 0xFF00 != 0
    }

    /// The cause register as a program reads it. Bits 11-15 are never set
    /// (nugget `cop0-sr`).
    #[inline]
    fn cause_with(&self, line: bool) -> u32 {
        self.cause | if line { cause::LINE } else { 0 }
    }

    /// Whether a program may use coprocessor 0 now.
    #[inline]
    pub(crate) fn cop0_usable(&self) -> bool {
        self.sr & (sr::KUC | sr::CU0) != sr::KUC
    }

    /// `MFC0`. Registers 0-2, 4 and 10 belong to the address translation this
    /// processor does not have (psx-spx).
    pub(crate) fn cop0_read(&self, config: &Config, reg: u32, line: bool) -> Result<u32, Trap> {
        // 16-31 hold leftovers on a console and work even in user mode (psx-spx).
        if reg >= 16 {
            return Ok(0);
        }
        if !self.cop0_usable() {
            return Err(Trap::unusable(0));
        }
        Ok(match reg {
            3 => self.bpc,
            5 => self.bda,
            6 => self.tar,
            7 => self.dcic,
            8 => self.bad_vaddr,
            9 => self.bdam,
            11 => self.bpcm,
            12 => self.sr,
            13 => self.cause_with(line),
            14 => self.epc,
            15 => config.prid,
            _ => return Err(Trap::new(code::RESERVED)),
        })
    }

    /// `MTC0`. The breakpoint registers (3, 5, 7, 9 and 11) keep their values but
    /// never trigger: hardware breakpoints are not built.
    pub(crate) fn cop0_write(&mut self, reg: u32, value: u32) -> Result<(), Trap> {
        if reg >= 16 {
            return Ok(());
        }
        if !self.cop0_usable() {
            return Err(Trap::unusable(0));
        }
        match reg {
            3 => self.bpc = value,
            5 => self.bda = value,
            7 => self.dcic = value & DCIC_MASK,
            9 => self.bdam = value,
            11 => self.bpcm = value,
            12 => self.sr = value & sr::MASK,
            13 => self.cause = self.cause & !cause::SOFTWARE | value & cause::SOFTWARE,
            // TAR, BadVaddr, EPC and PRID are read-only (psx-spx).
            6 | 8 | 14 | 15 => {}
            _ => return Err(Trap::new(code::RESERVED)),
        }
        Ok(())
    }
}
