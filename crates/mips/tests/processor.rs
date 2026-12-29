//! What the r3000 data does not cover, or not by name: delays, exceptions, the
//! coprocessors, the cache, time, and where blocks end. Every program here is a
//! few opcodes written in the test.

use core::mem::{offset_of, size_of};
use pipit_mips::gte::MOST_PENDING;
use pipit_mips::{
    cause, code, sr, Backend, Bus, BusError, Config, Cpu, Grain, Gte, ICache, Interpreter, BCC,
};

const START: u32 = 0x1000;
/// Memory ends here, in every region; beyond it is a bus error.
const MEMORY: u32 = 0x40_0000;

struct TestBus {
    memory: Vec<u8>,
    line: bool,
    /// The most words a fetch delivers.
    burst: u32,
    /// Each fetch: address and words asked for.
    fetches: Vec<(u32, u32)>,
    accesses: u32,
    handle_breaks: bool,
    /// Cycles a fetch takes beyond the instruction's own.
    fetch_cost: u64,
}

impl TestBus {
    fn word(&self, addr: u32) -> u32 {
        let at = addr as usize;
        u32::from_le_bytes(self.memory[at..at + 4].try_into().unwrap())
    }

    fn set_word(&mut self, addr: u32, value: u32) {
        let at = addr as usize;
        self.memory[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
}

fn physical(addr: u32) -> Result<u32, BusError> {
    let addr = addr & 0x1FFF_FFFF;
    if addr < MEMORY {
        Ok(addr)
    } else {
        Err(BusError)
    }
}

impl Bus for TestBus {
    fn read(&mut self, _: &mut u64, addr: u32, width: u32) -> Result<u32, BusError> {
        self.accesses += 1;
        let at = physical(addr)? as usize;
        Ok((0..width as usize).fold(0, |v, i| v | (self.memory[at + i] as u32) << (8 * i)))
    }

    fn write(&mut self, _: &mut u64, addr: u32, width: u32, value: u32) -> Result<(), BusError> {
        self.accesses += 1;
        let at = physical(addr)? as usize;
        let width = width as usize;
        self.memory[at..at + width].copy_from_slice(&value.to_le_bytes()[..width]);
        Ok(())
    }

    fn fetch(
        &mut self,
        clock: &mut u64,
        addr: u32,
        want: u32,
        out: &mut [u32; 4],
    ) -> Result<u32, BusError> {
        self.fetches.push((addr, want));
        *clock += self.fetch_cost;
        let count = want.min(self.burst);
        for i in 0..count {
            out[i as usize] = self.word(physical(addr)? + 4 * i);
        }
        Ok(count)
    }

    fn irq_line(&self) -> bool {
        self.line
    }

    fn breakpoint(&mut self, cpu: &mut Cpu, _: u32) -> bool {
        if self.handle_breaks {
            cpu.jump(cpu.gpr[2]);
        }
        self.handle_breaks
    }
}

struct Machine {
    config: Config,
    cpu: Cpu,
    bus: TestBus,
}

/// A machine about to run `program` at `START`, in kernel mode with the cache off.
fn machine(program: &[u32]) -> Machine {
    let mut cpu = Cpu::new();
    cpu.sr = 0;
    cpu.bcc = 0;
    cpu.jump(START);
    let bus = TestBus {
        memory: vec![0; MEMORY as usize],
        line: false,
        burst: 4,
        fetches: Vec::new(),
        accesses: 0,
        handle_breaks: false,
        fetch_cost: 0,
    };
    let mut m = Machine { config: Config::PLAYSTATION, cpu, bus };
    m.put(START, program);
    m
}

impl Machine {
    fn put(&mut self, addr: u32, program: &[u32]) {
        for (i, opcode) in program.iter().enumerate() {
            self.bus.set_word(addr + 4 * i as u32, *opcode);
        }
    }

    fn steps(&mut self, count: u32) {
        for _ in 0..count {
            Interpreter.run(&self.config, &mut self.cpu, &mut self.bus, 0, Grain::Instruction);
        }
    }

    /// Runs one block and returns how many instructions it had.
    fn block(&mut self) -> u64 {
        let before = self.cpu.instructions;
        Interpreter.run(&self.config, &mut self.cpu, &mut self.bus, 0, Grain::Block);
        self.cpu.instructions - before
    }

    /// The last step raised `code` at the instruction `epc`, outside a delay slot.
    #[track_caller]
    fn raised(&self, code: u32, epc: u32) {
        assert_eq!((self.cpu.pc, self.cpu.next_pc), (0x8000_0080, 0x8000_0084), "vector");
        assert_eq!(self.cpu.cause >> 2 & 31, code, "code");
        assert_eq!(self.cpu.cause & (cause::BD | cause::BT), 0, "delay slot bits");
        assert_eq!(self.cpu.epc, epc, "EPC");
        assert_eq!((self.cpu.branch, self.cpu.load_reg), (0, 0));
    }
}

const NOP: u32 = 0;
const SYSCALL: u32 = 0x0C;
const BREAK: u32 = 0x0D;
const RFE: u32 = 0x4200_0010;
/// Opcode 3Fh is not in the MIPS I table.
const NOTHING: u32 = 0xFC00_0000;

/// An instruction with an immediate.
fn i(op: u32, rs: u32, rt: u32, imm: u32) -> u32 {
    op << 26 | rs << 21 | rt << 16 | imm & 0xFFFF
}

/// An instruction on three registers.
fn r(funct: u32, rs: u32, rt: u32, rd: u32) -> u32 {
    rs << 21 | rt << 16 | rd << 11 | funct
}

fn addiu(rt: u32, rs: u32, imm: u32) -> u32 {
    i(0x09, rs, rt, imm)
}

fn lw(rt: u32, rs: u32, offset: u32) -> u32 {
    i(0x23, rs, rt, offset)
}

fn sw(rt: u32, rs: u32, offset: u32) -> u32 {
    i(0x2B, rs, rt, offset)
}

fn beq(rs: u32, rt: u32, offset: u32) -> u32 {
    i(0x04, rs, rt, offset)
}

fn bne(rs: u32, rt: u32, offset: u32) -> u32 {
    i(0x05, rs, rt, offset)
}

fn j(target: u32) -> u32 {
    0x02 << 26 | target >> 2
}

fn jal(target: u32) -> u32 {
    0x03 << 26 | target >> 2
}

fn jr(rs: u32) -> u32 {
    r(0x08, rs, 0, 0)
}

/// Copies a register, to see what an instruction read.
fn copy(rd: u32, rs: u32) -> u32 {
    r(0x21, rs, 0, rd)
}

fn mfc0(rt: u32, reg: u32) -> u32 {
    0x10 << 26 | rt << 16 | reg << 11
}

fn mtc0(rt: u32, reg: u32) -> u32 {
    0x10 << 26 | 4 << 21 | rt << 16 | reg << 11
}

// --- Load delay ---

#[test]
fn a_load_arrives_one_instruction_late() {
    let mut m = machine(&[lw(2, 0, 0x100), copy(3, 2), copy(4, 2)]);
    m.bus.set_word(0x100, 7);
    m.cpu.gpr[2] = 1;
    m.steps(3);
    assert_eq!((m.cpu.gpr[3], m.cpu.gpr[4]), (1, 7));
}

#[test]
fn a_write_cancels_the_load_before_it() {
    let mut m = machine(&[lw(2, 0, 0x100), addiu(2, 0, 5), copy(3, 2)]);
    m.bus.set_word(0x100, 7);
    m.steps(3);
    assert_eq!((m.cpu.gpr[2], m.cpu.gpr[3]), (5, 5));
}

#[test]
fn a_second_load_to_the_register_cancels_the_first() {
    let mut m = machine(&[lw(2, 0, 0x100), lw(2, 0, 0x104), copy(3, 2), copy(4, 2)]);
    m.bus.set_word(0x100, 7);
    m.bus.set_word(0x104, 8);
    m.cpu.gpr[2] = 1;
    m.steps(4);
    assert_eq!((m.cpu.gpr[3], m.cpu.gpr[4]), (1, 8));
}

#[test]
fn lwl_and_lwr_work_back_to_back() {
    // LWL and LWR of the word at 101h, across two aligned words.
    let mut m = machine(&[i(0x22, 0, 2, 0x104), i(0x26, 0, 2, 0x101), NOP]);
    m.bus.set_word(0x100, 0x4433_2211);
    m.bus.set_word(0x104, 0x8877_6655);
    m.cpu.gpr[2] = 0xFFFF_FFFF;
    m.steps(3);
    assert_eq!(m.cpu.gpr[2], 0x5544_3322);
}

#[test]
fn a_move_from_a_coprocessor_is_a_load() {
    let mut m = machine(&[mfc0(2, 15), copy(3, 2), copy(4, 2)]);
    m.cpu.gpr[2] = 9;
    m.steps(3);
    assert_eq!((m.cpu.gpr[3], m.cpu.gpr[4]), (9, 2), "the revision register");
}

#[test]
fn register_0_stays_0() {
    let mut m = machine(&[lw(0, 0, 0x100), addiu(0, 0, 5), copy(3, 0)]);
    m.bus.set_word(0x100, 7);
    m.steps(3);
    assert_eq!((m.cpu.gpr[0], m.cpu.gpr[3], m.bus.accesses), (0, 0, 1));
}

// --- Branch delay ---

#[test]
fn a_branch_in_a_taken_delay_slot_counts_from_the_first_target() {
    // j 2000h, with "branch 4 words on" in its slot: one instruction runs at
    // 2000h, and the second branch goes to 2000h + 10h.
    let mut m = machine(&[j(0x2000), beq(0, 0, 4)]);
    m.steps(2);
    assert_eq!((m.cpu.pc, m.cpu.next_pc), (0x2000, 0x2010));
    assert_eq!((m.cpu.branch, m.cpu.branch_pc), (2, START + 4));
}

#[test]
fn a_branch_in_an_untaken_delay_slot_is_an_ordinary_one() {
    let mut m = machine(&[bne(0, 0, 40), beq(0, 0, 4)]);
    m.steps(1);
    assert_eq!((m.cpu.branch, m.cpu.branch_pc), (1, START));
    m.steps(1);
    assert_eq!((m.cpu.pc, m.cpu.next_pc), (START + 8, START + 8 + 0x10));
}

#[test]
fn a_link_in_a_taken_delay_slot_returns_behind_the_first_target() {
    let mut m = machine(&[j(0x2000), jal(0x3000)]);
    m.steps(2);
    assert_eq!(m.cpu.gpr[31], 0x2004);
    assert_eq!((m.cpu.pc, m.cpu.next_pc), (0x2000, 0x3000));
}

#[test]
fn bltzal_links_when_not_taken_and_tests_the_old_value() {
    let mut m = machine(&[i(0x01, 31, 0x10, 4)]);
    m.cpu.gpr[31] = 5;
    m.steps(1);
    assert_eq!((m.cpu.gpr[31], m.cpu.next_pc, m.cpu.branch), (START + 8, START + 8, 1));

    let mut m = machine(&[i(0x01, 31, 0x10, 4)]);
    m.cpu.gpr[31] = 0x8000_0000;
    m.steps(1);
    assert_eq!((m.cpu.gpr[31], m.cpu.next_pc, m.cpu.branch), (START + 8, START + 0x14, 2));
}

// --- Exceptions ---

/// Runs one instruction that raises `code`, on its own and in the delay slots of
/// a taken and an untaken branch, and checks everything an exception changes.
#[track_caller]
fn raises(opcode: u32, code: u32, bad_vaddr: Option<u32>, prepare: impl Fn(&mut Machine)) {
    let check = |m: &Machine, before: &Cpu, slot: u32| {
        let c = &m.cpu;
        let (epc, bits, tar) = match slot {
            0 => (START, 0, 0x7777),
            1 => (START, cause::BD, 0x7777),
            _ => (START, cause::BD | cause::BT, 0x2000),
        };
        assert_eq!(c.cause & !(3 << 28), code << 2 | bits | cause::SOFTWARE, "CAUSE, slot {slot}");
        assert_eq!((c.epc, c.tar), (epc, tar), "EPC and TAR, slot {slot}");
        assert_eq!(c.sr, before.sr & !0x3F | (before.sr & 0xF) << 2, "SR, slot {slot}");
        assert_eq!(c.bad_vaddr, bad_vaddr.unwrap_or(0x6666), "BadVaddr, slot {slot}");
        assert_eq!((c.pc, c.next_pc, c.branch), (0x8000_0080, 0x8000_0084, 0));
        assert_eq!(c.gpr, before.gpr, "no register changes, slot {slot}");
        assert_eq!(c.load_reg, 0);
    };
    for (slot, first) in [(0, None), (1, Some(bne(0, 0, 9))), (2, Some(j(0x2000)))] {
        let program: Vec<u32> = first.into_iter().chain([opcode]).collect();
        let mut m = machine(&program);
        // Mode bits 000100b, so that the move by two is seen.
        m.cpu.sr = 0x04;
        m.cpu.cause = cause::SOFTWARE | 31 << 2 | cause::BD | cause::BT;
        m.cpu.tar = 0x7777;
        m.cpu.bad_vaddr = 0x6666;
        prepare(&mut m);
        let before = m.cpu.clone();
        m.steps(if slot == 0 { 1 } else { 2 });
        check(&m, &before, slot);
    }
}

#[test]
fn every_exception_an_instruction_raises() {
    let none = |_: &mut Machine| {};
    raises(SYSCALL, code::SYSCALL, None, none);
    raises(BREAK, code::BREAK, None, none);
    raises(NOTHING, code::RESERVED, None, none);
    raises(r(0x01, 0, 0, 0), code::RESERVED, None, none);
    raises(0x12 << 26, code::COPROCESSOR, None, none);
    let big = |m: &mut Machine| m.cpu.gpr[2..4].copy_from_slice(&[0x7FFF_FFFF, 0x8000_0000]);
    raises(r(0x20, 2, 2, 4), code::OVERFLOW, None, big);
    raises(r(0x22, 3, 2, 4), code::OVERFLOW, None, big);
    raises(i(0x08, 2, 4, 1), code::OVERFLOW, None, big);
    for op in [0x21, 0x23, 0x25] {
        raises(i(op, 0, 2, 0x101), code::ADDRESS_LOAD, Some(0x101), none);
    }
    raises(lw(2, 0, 0x102), code::ADDRESS_LOAD, Some(0x102), none);
    for op in [0x29, 0x2B] {
        raises(i(op, 0, 2, 0x101), code::ADDRESS_STORE, Some(0x101), none);
    }
}

#[test]
fn a_misaligned_access_never_reaches_the_bus() {
    let mut m = machine(&[lw(2, 0, 0x101)]);
    m.steps(1);
    assert_eq!(m.bus.accesses, 0);
}

#[test]
fn a_load_on_its_way_arrives_when_the_next_instruction_raises() {
    for raising in [SYSCALL, lw(2, 0, 0x101)] {
        let mut m = machine(&[lw(2, 0, 0x100), raising]);
        m.bus.set_word(0x100, 7);
        m.steps(2);
        m.raised(if raising == SYSCALL { code::SYSCALL } else { code::ADDRESS_LOAD }, START + 4);
        assert_eq!(m.cpu.gpr[2], 7);
    }
}

#[test]
fn the_status_register_can_send_exceptions_to_the_rom() {
    let mut m = machine(&[SYSCALL]);
    m.cpu.sr = sr::BEV;
    m.steps(1);
    assert_eq!(m.cpu.pc, 0xBFC0_0180);
}

#[test]
fn a_nested_delay_slot_reports_the_branch_it_belongs_to() {
    // The slot of the second jump is at 2000h, far from the jump itself.
    let mut m = machine(&[j(0x2000), j(0x3000)]);
    m.put(0x2000, &[SYSCALL]);
    m.steps(3);
    assert_eq!((m.cpu.epc, m.cpu.tar), (START + 4, 0x3000));
    assert_eq!(m.cpu.cause, code::SYSCALL << 2 | cause::BD | cause::BT);
}

#[test]
fn a_jump_to_an_odd_address_fails_at_the_target() {
    let mut m = machine(&[jr(2), addiu(3, 0, 1)]);
    m.cpu.gpr[2] = 0x2001;
    m.steps(3);
    m.raised(code::ADDRESS_LOAD, 0x2001);
    assert_eq!((m.cpu.bad_vaddr, m.cpu.gpr[3]), (0x2001, 1));
}

#[test]
fn a_fetch_from_nowhere_is_a_bus_error_there() {
    for bcc in [0, 0x1_E988] {
        let mut m = machine(&[jr(2), NOP]);
        m.cpu.bcc = bcc;
        m.cpu.gpr[2] = MEMORY;
        m.steps(3);
        m.raised(code::BUS_FETCH, MEMORY);
        assert_eq!(m.cpu.instructions, 2);
    }
}

#[test]
fn a_fetch_from_nowhere_in_a_delay_slot_reports_the_branch() {
    let at = MEMORY - 4;
    let mut m = machine(&[]);
    m.put(at, &[beq(0, 0, 4)]);
    m.cpu.jump(at);
    m.steps(2);
    assert_eq!(m.cpu.cause, code::BUS_FETCH << 2 | cause::BD | cause::BT);
    assert_eq!((m.cpu.epc, m.cpu.tar), (at, at + 4 + 0x10));
}

#[test]
fn a_data_bus_error_comes_with_the_next_instruction() {
    for access in [lw(2, 4, 0), sw(2, 4, 0)] {
        let mut m = machine(&[access, addiu(3, 0, 1)]);
        m.cpu.gpr[2] = 5;
        m.cpu.gpr[4] = MEMORY;
        m.cpu.bad_vaddr = 0x6666;
        m.steps(1);
        assert_eq!((m.cpu.pc, m.cpu.bus_error), (START + 4, 1));
        m.steps(1);
        m.raised(code::BUS_DATA, START + 4);
        assert_eq!((m.cpu.gpr[2], m.cpu.gpr[3]), (5, 0));
        assert_eq!((m.cpu.bad_vaddr, m.cpu.bus_error), (0x6666, 0));
    }
}

#[test]
fn a_data_bus_error_from_a_delay_slot_comes_at_the_target() {
    let mut m = machine(&[j(0x2000), lw(2, 4, 0)]);
    m.cpu.gpr[4] = MEMORY;
    m.steps(3);
    m.raised(code::BUS_DATA, 0x2000);
}

#[test]
fn rfe_moves_the_mode_bits_back() {
    let mut m = machine(&[RFE]);
    m.cpu.sr = 0b11_01_00;
    m.steps(1);
    assert_eq!(m.cpu.sr, 0b11_11_01);
}

// --- Interrupts ---

/// The interrupt controller's mask bit in SR, and interrupts on.
const LINE_ON: u32 = cause::LINE | sr::IEC;

#[test]
fn an_interrupt_by_line_and_by_software() {
    let mut m = machine(&[addiu(3, 0, 1)]);
    m.cpu.sr = LINE_ON;
    m.bus.line = true;
    m.steps(1);
    m.raised(code::INTERRUPT, START);
    assert_eq!((m.cpu.gpr[3], m.cpu.instructions), (0, 0));
    assert_eq!(m.cpu.sr, cause::LINE | sr::IEC << 2);

    for bit in [1 << 8, 1 << 9] {
        let mut m = machine(&[mtc0(2, 13), addiu(3, 0, 1)]);
        m.cpu.sr = bit | sr::IEC;
        m.cpu.gpr[2] = bit | !cause::SOFTWARE;
        m.steps(1);
        assert_eq!(m.cpu.cause, bit, "only bits 8-9 can be written");
        m.steps(1);
        m.raised(code::INTERRUPT, START + 4);
        assert_eq!(m.cpu.cause, bit);
    }
}

#[test]
fn a_masked_interrupt_waits() {
    for status in [cause::LINE, sr::IEC, sr::IEC | cause::SOFTWARE, 0] {
        let mut m = machine(&[addiu(3, 0, 1)]);
        m.cpu.sr = status;
        m.bus.line = true;
        m.steps(1);
        assert_eq!(m.cpu.gpr[3], 1, "SR {status:X}");
    }
}

#[test]
fn an_interrupt_lets_the_load_before_it_arrive() {
    let mut m = machine(&[lw(2, 0, 0x100), addiu(2, 0, 1)]);
    m.bus.set_word(0x100, 7);
    m.cpu.sr = LINE_ON;
    m.steps(1);
    m.bus.line = true;
    m.steps(1);
    m.raised(code::INTERRUPT, START + 4);
    assert_eq!(m.cpu.gpr[2], 7);
}

#[test]
fn an_interrupt_in_front_of_a_delay_slot_returns_to_the_branch() {
    let mut m = machine(&[j(0x2000), addiu(3, 0, 1)]);
    m.cpu.sr = LINE_ON;
    m.steps(1);
    m.bus.line = true;
    m.steps(1);
    assert_eq!((m.cpu.epc, m.cpu.tar, m.cpu.gpr[3]), (START, 0x2000, 0));
    assert_eq!(m.cpu.cause, cause::BD | cause::BT);
}

#[test]
fn the_cause_register_shows_the_line() {
    let mut m = machine(&[mfc0(2, 13), NOP]);
    m.bus.line = true;
    m.steps(2);
    assert_eq!((m.cpu.gpr[2], m.cpu.cause), (cause::LINE, 0));
}

// --- Coprocessors ---

#[test]
fn the_status_register_keeps_only_the_bits_that_exist() {
    let mut m = machine(&[mtc0(2, 12)]);
    m.cpu.gpr[2] = 0xFFFF_FFFF;
    m.steps(1);
    assert_eq!(m.cpu.sr, 0xF04F_FF3F);
}

#[test]
fn system_registers_that_do_not_exist_are_reserved() {
    for reg in [0, 1, 2, 4, 10] {
        for opcode in [mfc0(2, reg), mtc0(2, reg)] {
            let mut m = machine(&[opcode]);
            m.steps(1);
            m.raised(code::RESERVED, START);
        }
    }
    // CFC0, CTC0 and the four address translation commands.
    for opcode in [0x4042_0000, 0x40C2_0000, 0x4200_0001, 0x4200_0002, 0x4200_0006, 0x4200_0008] {
        let mut m = machine(&[opcode]);
        m.steps(1);
        m.raised(code::RESERVED, START);
    }
    let mut m = machine(&[mfc0(2, 16), NOP]);
    m.cpu.gpr[2] = 5;
    m.steps(2);
    assert_eq!(m.cpu.gpr[2], 0);
}

#[test]
fn user_mode_is_kept_out_of_the_kernel() {
    let user = |opcode, extra| {
        let mut m = machine(&[opcode]);
        m.cpu.sr = sr::KUC | extra;
        m.cpu.gpr[4] = 0x8000_0100;
        m.steps(1);
        m
    };
    let m = user(lw(2, 4, 0), 0);
    m.raised(code::ADDRESS_LOAD, START);
    assert_eq!((m.cpu.bad_vaddr, m.bus.accesses), (0x8000_0100, 0));
    user(sw(2, 4, 0), 0).raised(code::ADDRESS_STORE, START);
    for opcode in [mfc0(2, 12), mtc0(2, 12), RFE] {
        user(opcode, 0).raised(code::COPROCESSOR, START);
        assert_eq!(user(opcode, sr::CU0).cpu.pc, START + 4);
    }
    let mut m = machine(&[]);
    m.cpu.sr = sr::KUC;
    m.cpu.jump(0x8000_1000);
    m.steps(1);
    m.raised(code::ADDRESS_LOAD, 0x8000_1000);
}

#[test]
fn a_coprocessor_that_is_off_says_which_one() {
    for z in 0..4 {
        // BCzF, LWCz and SWCz.
        let off = [0x4100_0000 | z << 26, i(0x30 + z, 0, 2, 0x100), i(0x38 + z, 0, 2, 0x100)];
        for opcode in off {
            let mut m = machine(&[opcode]);
            m.steps(1);
            m.raised(code::COPROCESSOR, START);
            assert_eq!(m.cpu.cause >> 28 & 3, z, "opcode {opcode:08X}");
            assert_eq!(m.bus.accesses, 0);
        }
    }
}

const GTE_ON: u32 = sr::CU0 << 2;
const IR1: u32 = 9;
const MAC1: u32 = 25;
/// Takes 5 cycles and squares IR1 to IR3 into MAC1 to MAC3.
const SQR: u32 = 0x4A00_0028;

fn mfc2(rt: u32, reg: u32) -> u32 {
    0x4800_0000 | rt << 16 | reg << 11
}
fn cfc2(rt: u32, reg: u32) -> u32 {
    0x4840_0000 | rt << 16 | reg << 11
}
fn mtc2(rt: u32, reg: u32) -> u32 {
    0x4880_0000 | rt << 16 | reg << 11
}
fn ctc2(rt: u32, reg: u32) -> u32 {
    0x48C0_0000 | rt << 16 | reg << 11
}
fn lwc2(reg: u32, offset: u32) -> u32 {
    i(0x32, 0, reg, offset)
}
fn swc2(reg: u32, offset: u32) -> u32 {
    i(0x3A, 0, reg, offset)
}

/// `before`, then `gap` times no operation, then `after`, with coprocessor 2 on.
fn with_gap(before: &[u32], gap: usize, after: &[u32]) -> Machine {
    let mut m = machine(&[before, &vec![NOP; gap], after].concat());
    m.cpu.sr = GTE_ON;
    m
}

#[test]
fn coprocessor_2_needs_the_status_bit_and_the_configuration() {
    let program = [
        mtc2(6, 30),
        ctc2(6, 5),
        lwc2(0, 0x100),
        SQR,
        mfc2(2, 30),
        cfc2(4, 5),
        swc2(0, 0x104),
        NOP,
    ];
    let mut m = machine(&program);
    m.cpu.sr = GTE_ON;
    m.cpu.gpr[6] = 66;
    m.bus.set_word(0x100, 99);
    m.steps(8);
    assert_eq!((m.cpu.gpr[2], m.cpu.gpr[4], m.bus.word(0x104)), (66, 66, 99));
    assert_eq!(m.cpu.gte.commands, 1);

    for opcode in &program[..7] {
        for (status, gte) in [(0, true), (GTE_ON, false)] {
            let mut m = machine(&[*opcode]);
            m.config.gte = gte;
            m.cpu.sr = status;
            m.steps(1);
            m.raised(code::COPROCESSOR, START);
            assert_eq!(m.cpu.cause >> 28 & 3, 2);
            assert!(m.cpu.gte == Gte::new() && m.bus.accesses == 0);
        }
    }
}

// The delays below are nugget's measurements, as `gte/delays.rs` names them.

#[test]
fn a_coprocessor_2_register_is_new_after_two_instructions() {
    // Data register 0 and control register 5 are plain 32-bit registers.
    let data = [mfc2(2, 0), swc2(0, 0x104)];
    let writes = [(mtc2(6, 0), data), (lwc2(0, 0x100), data), (ctc2(6, 5), [cfc2(2, 5); 2])];
    for (write, reads) in writes {
        for read in reads {
            for gap in 0..4 {
                let mut m = with_gap(&[write], gap, &[read, NOP]);
                m.cpu.gte.write(0, false, 2);
                m.cpu.gte.write(5, true, 2);
                m.cpu.gpr[6] = 3;
                m.bus.set_word(0x100, 3);
                m.steps(gap as u32 + 3);
                let seen = m.cpu.gpr[2] | m.bus.word(0x104);
                let expected = if gap < 2 { 2 } else { 3 };
                assert_eq!(seen, expected, "{write:08X}, {gap} between, {read:08X}");
                assert_eq!(m.cpu.clock, u64::from(gap as u32) + 3, "no access waits");
            }
        }
    }
}

#[test]
fn a_branch_and_its_slot_count_between_a_write_and_its_use() {
    for (gap, expected) in [(0, 2), (1, 2), (2, 3)] {
        let mut m = with_gap(&[j(0x2000), mtc2(6, IR1)], 0, &[]);
        let target = [vec![NOP; gap], vec![mfc2(2, IR1), NOP]].concat();
        m.put(0x2000, &target);
        m.cpu.gte.write(IR1, false, 2);
        m.cpu.gpr[6] = 3;
        m.steps(gap as u32 + 4);
        assert_eq!(m.cpu.gpr[2], expected, "written in the slot, {gap} between");
    }
    let mut m = with_gap(&[mtc2(6, IR1), j(0x2000), mfc2(2, IR1)], 0, &[]);
    m.cpu.gte.write(IR1, false, 2);
    m.cpu.gpr[6] = 3;
    m.steps(4);
    assert_eq!(m.cpu.gpr[2], 2, "read in the slot");
}

#[test]
fn the_colour_register_reaches_ir3_before_ir1_and_ir2() {
    for (reg, needs) in [(IR1, 3), (IR1 + 1, 3), (IR1 + 2, 2)] {
        for gap in 0..5 {
            let mut m = with_gap(&[mtc2(6, 28)], gap, &[mfc2(2, reg), NOP]);
            m.cpu.gpr[6] = 0x7FFF;
            m.steps(gap as u32 + 3);
            let expected = if gap < needs { 0 } else { 0xF80 };
            assert_eq!(m.cpu.gpr[2], expected, "register {reg}, {gap} between");
        }
    }
}

#[test]
fn slow_code_leaves_only_the_next_instruction_behind() {
    for (gap, expected) in [(0, 2), (1, 3)] {
        for (read, reg) in [(mfc2(2, IR1), None), (SQR, Some(MAC1))] {
            let mut m = with_gap(&[mtc2(6, IR1)], gap, &[read, NOP]);
            m.bus.fetch_cost = 5;
            m.cpu.gte.write(IR1, false, 2);
            m.cpu.gpr[6] = 3;
            m.steps(gap as u32 + 3);
            match reg {
                None => assert_eq!(m.cpu.gpr[2], expected, "{gap} between"),
                Some(reg) => assert_eq!(m.cpu.gte.read(reg, false), expected * expected),
            }
        }
    }
}

#[test]
fn a_command_needs_some_inputs_earlier_than_others() {
    for (i, needs) in [(0, 2), (1, 1), (2, 0)] {
        for gap in 0..4 {
            let mut m = with_gap(&[mtc2(6, IR1 + i)], gap, &[SQR, mfc2(2, IR1 + i), NOP]);
            m.cpu.gte.write(IR1 + i, false, 2);
            m.cpu.gpr[6] = 3;
            m.steps(gap as u32 + 4);
            let expected = if gap < needs { 4 } else { 9 };
            assert_eq!(m.cpu.gte.read(MAC1 + i, false), expected, "IR{}, {gap} between", i + 1);
            // A write the command did not wait for lands on top of its result.
            let left = if gap < needs { 3 } else { 9 };
            assert_eq!(m.cpu.gpr[2], left, "IR{}, {gap} between", i + 1);
        }
    }
}

#[test]
fn many_writes_in_a_row_all_arrive() {
    let writes = [mtc2(6, 28), mtc2(7, 28), mtc2(6, 28), mtc2(7, 28), mtc2(6, 28), mtc2(7, 15)];
    let mut m = with_gap(&writes, 3, &[mfc2(2, 29), mfc2(3, 15), NOP]);
    m.cpu.gpr[6] = 0x1234;
    m.cpu.gpr[7] = 0x4321;
    m.steps(12);
    assert_eq!((m.cpu.gpr[2], m.cpu.gpr[3]), (0x1234, 0x4321));
    assert_eq!(m.cpu.gte.pending_count, 0);
}

#[test]
fn what_needs_a_command_finished_waits_for_it() {
    // SQR takes 5 cycles; with one left nothing waits any more.
    for (gap, wait) in [(0, 5), (1, 4), (2, 3), (3, 2), (4, 0), (5, 0), (6, 0)] {
        for waits in [mfc2(2, 0), cfc2(2, 0), swc2(0, 0x100), SQR] {
            let mut m = with_gap(&[SQR], gap, &[waits]);
            m.steps(gap as u32 + 2);
            assert_eq!(m.cpu.clock, gap as u64 + 2 + wait, "{waits:08X}, {gap} between");
        }
        for goes_on in [mtc2(2, 0), ctc2(2, 0), lwc2(0, 0x100), NOP] {
            let mut m = with_gap(&[SQR], gap, &[goes_on]);
            m.steps(gap as u32 + 2);
            assert_eq!(m.cpu.clock, gap as u64 + 2, "{goes_on:08X}, {gap} between");
        }
    }
}

#[test]
fn an_interrupt_in_front_of_a_command_lets_it_run() {
    let interrupted = |program: &[u32], steps: u32, status: u32| {
        let mut m = machine(program);
        m.cpu.sr = LINE_ON | status;
        m.steps(steps);
        m.bus.line = true;
        m.steps(1);
        m
    };
    let m = interrupted(&[SQR, NOP], 0, GTE_ON);
    m.raised(code::INTERRUPT, START);
    assert_eq!((m.cpu.gte.commands, m.cpu.instructions, m.cpu.clock), (1, 1, 1));

    // In a delay slot as well, although the branch will run again.
    let m = interrupted(&[j(0x2000), SQR], 1, GTE_ON);
    assert_eq!((m.cpu.epc, m.cpu.cause & cause::BD, m.cpu.gte.commands), (START, cause::BD, 1));

    // Not a move, and not a command that would be refused.
    for (opcode, status) in [(mtc2(2, 0), GTE_ON), (SQR, 0)] {
        let m = interrupted(&[opcode], 0, status);
        m.raised(code::INTERRUPT, START);
        assert_eq!((m.cpu.gte.commands, m.cpu.instructions), (0, 0));
    }
}

#[test]
fn a_state_saved_during_a_command_and_a_write_continues_the_same() {
    let program = [mtc2(6, IR1), SQR, mtc2(7, IR1 + 1), mfc2(2, MAC1), mfc2(3, IR1), mfc2(4, 10)];
    let mut m = with_gap(&program, 0, &[]);
    m.cpu.gte.write(IR1, false, 2);
    (m.cpu.gpr[6], m.cpu.gpr[7]) = (3, 5);
    m.steps(3);
    assert!(m.cpu.gte.pending_count > 0 && m.cpu.gte.ready_at > m.cpu.clock);
    let saved = bincode::serialize(&m.cpu).unwrap();

    let mut again = with_gap(&program, 0, &[]);
    again.cpu = bincode::deserialize(&saved).unwrap();
    m.steps(5);
    again.steps(5);
    assert_eq!((m.cpu.gpr[2], m.cpu.gpr[3], m.cpu.gpr[4]), (4, 3, 5));
    assert!(again.cpu == m.cpu);
}

#[test]
fn a_coprocessor_condition_reads_false() {
    for z in 0..4 {
        for rt in 0..4 {
            let mut m = machine(&[0x4100_0004 | z << 26 | rt << 16]);
            m.cpu.sr = 0xF000_0000;
            m.steps(1);
            let next = if rt & 1 == 0 { START + 0x14 } else { START + 8 };
            assert_eq!((m.cpu.pc, m.cpu.next_pc), (START + 4, next), "z {z}, rt {rt}");
        }
    }
}

#[test]
fn a_break_can_be_handled_by_the_machine() {
    let mut m = machine(&[lw(2, 0, 0x100), BREAK]);
    m.bus.set_word(0x100, 0x2000);
    m.bus.handle_breaks = true;
    m.steps(2);
    assert_eq!((m.cpu.pc, m.cpu.next_pc, m.cpu.cause), (0x2000, 0x2004, 0), "the load arrived");
}

// --- Multiply and divide ---

#[test]
fn reading_a_product_or_quotient_waits_for_it() {
    let mflo = r(0x12, 0, 0, 5);
    let (mult, multu, div) = (0x18, 0x19, 0x1A);
    for (funct, rs, cycles) in [
        (mult, 0x7FF, 6),
        (mult, 0x800, 9),
        (mult, 0x10_0000, 13),
        (mult, -0x800i32 as u32, 6),
        (mult, -0x801i32 as u32, 9),
        (mult, 0x8000_0000, 13),
        (multu, 0x7FF, 6),
        (multu, 0xF_FFFF, 9),
        (multu, -1i32 as u32, 13),
        (div, 1, 36),
    ] {
        let mut m = machine(&[r(funct, 2, 3, 0), mflo]);
        m.cpu.gpr[2] = rs;
        m.cpu.gpr[3] = 1;
        m.steps(2);
        assert_eq!(m.cpu.clock, 1 + cycles + 1, "{funct:X} of {rs:X}");
        assert_eq!(m.cpu.gpr[5], rs);
    }
    // Six other instructions fit in between without a wait (psx-spx's example).
    let mut m = machine(&[r(0x19, 0, 0, 0), NOP, NOP, NOP, NOP, NOP, NOP, mflo]);
    m.steps(8);
    assert_eq!(m.cpu.clock, 8);
}

#[test]
fn writing_hi_or_lo_cancels_the_wait_for_a_product() {
    for (write, read) in [(0x11, 0x10), (0x11, 0x12), (0x13, 0x10), (0x13, 0x12)] {
        let mut m = machine(&[r(0x18, 2, 2, 0), r(write, 3, 0, 0), r(read, 0, 0, 5)]);
        m.cpu.gpr[2] = 0x1234_5678;
        m.cpu.gpr[3] = 7;
        m.steps(3);
        assert_eq!(m.cpu.clock, 3, "{write:X} then {read:X}");
        // MTHI is followed by MFHI, MTLO by MFLO.
        if read + 1 == write {
            assert_eq!(m.cpu.gpr[5], 7);
        }
    }
}

// --- The instruction cache ---

const CACHED: u32 = 0x8000_0000;
const UNCACHED: u32 = 0xA000_0000;
/// The control register with the cache on: fills of four words, and of two.
const FOUR: u32 = 0x1_E988;
const TWO: u32 = 0x1_E888;
const TAG_MODE: u32 = 0x1_E90C;
/// The line of `START`.
const LINE: usize = (START >> 4 & 0xFF) as usize;

/// Runs the instruction at `addr`, on its own.
fn run_at(m: &mut Machine, addr: u32) {
    m.cpu.jump(addr);
    m.steps(1);
}

#[test]
fn a_miss_fills_to_the_end_of_the_line() {
    for (bcc, word, want, valid) in [
        (FOUR, 0, 4, 0xF),
        (FOUR, 1, 3, 0xE),
        (FOUR, 2, 2, 0xC),
        (FOUR, 3, 1, 0x8),
        (TWO, 0, 2, 0x3),
        (TWO, 1, 3, 0xE),
        (TWO, 2, 2, 0xC),
        (TWO, 3, 1, 0x8),
    ] {
        let mut m = machine(&[NOP; 4]);
        m.cpu.bcc = bcc;
        let addr = CACHED | (START + 4 * word);
        run_at(&mut m, addr);
        assert_eq!(m.bus.fetches, [(addr, want)]);
        assert_eq!(m.cpu.icache.tags[LINE], START | valid, "bcc {bcc:X}, word {word}");
        run_at(&mut m, addr);
        assert_eq!(m.bus.fetches.len(), 1, "then it hits");
    }
}

#[test]
fn memory_that_delivers_one_word_fills_one_word() {
    let mut m = machine(&[NOP; 4]);
    m.cpu.bcc = FOUR;
    m.bus.burst = 1;
    run_at(&mut m, CACHED | START);
    assert_eq!(m.cpu.icache.tags[LINE], START | 1);
    run_at(&mut m, CACHED | (START + 8));
    assert_eq!(m.cpu.icache.tags[LINE], START | 5, "the first word stays");
}

#[test]
fn cached_code_goes_stale() {
    let mut m = machine(&[addiu(2, 0, 1)]);
    m.cpu.bcc = FOUR;
    run_at(&mut m, CACHED | START);
    m.put(START, &[addiu(2, 0, 2)]);
    run_at(&mut m, CACHED | START);
    assert_eq!(m.cpu.gpr[2], 1);
    run_at(&mut m, UNCACHED | START);
    assert_eq!(m.cpu.gpr[2], 2, "uncached code sees memory");
    run_at(&mut m, CACHED | START);
    assert_eq!(m.cpu.gpr[2], 1, "and leaves the cache alone");
    m.cpu.icache.invalidate();
    run_at(&mut m, CACHED | START);
    assert_eq!(m.cpu.gpr[2], 2);
}

#[test]
fn which_addresses_share_a_line() {
    let mut m = machine(&[NOP; 4]);
    m.cpu.bcc = FOUR;
    run_at(&mut m, CACHED | START);
    run_at(&mut m, START);
    assert_eq!(m.bus.fetches.len(), 1, "00000000h and 80000000h do");
    run_at(&mut m, CACHED | (START + 0x20_0000));
    assert_eq!(m.bus.fetches.len(), 2, "the repeat of RAM 2 MB on does not");
    assert_eq!(m.cpu.icache.tags[LINE], (START + 0x20_0000) | 0xF, "and takes the line");
}

#[test]
fn other_regions_and_a_disabled_cache_fetch_one_word_each_time() {
    for (bcc, addr) in [(FOUR, UNCACHED | START), (FOUR, 0x4000_0000 | START), (0, START)] {
        let mut m = machine(&[NOP; 4]);
        m.cpu.bcc = bcc;
        run_at(&mut m, addr);
        run_at(&mut m, addr);
        assert_eq!(m.bus.fetches, [(addr, 1), (addr, 1)]);
        assert_eq!(m.cpu.icache, ICache::default());
    }
}

#[test]
fn isolation_with_tag_mode_reaches_the_tags() {
    // SW, SH and SB: valid bits from the value, page from the address.
    for op in [0x2B, 0x29, 0x28] {
        let mut m = machine(&[i(op, 4, 2, 0), lw(3, 4, 0), lw(5, 4, 0x1000), NOP]);
        m.cpu.sr = sr::ISC;
        m.cpu.bcc = TAG_MODE & !(1 << 11);
        m.cpu.gpr[2] = 0xFFFF_FFF5;
        m.cpu.gpr[4] = CACHED | 0x3000;
        m.steps(4);
        assert_eq!(m.cpu.icache.tags[0], 0x3005);
        assert_eq!(m.cpu.gpr[3], 0x15, "valid bits, and the page matches");
        assert_eq!(m.cpu.gpr[5], 0x05, "another page does not");
        assert_eq!(m.bus.accesses, 0);
    }
}

#[test]
fn a_tag_written_through_the_uncached_region_does_not_match() {
    // nugget `bcc-store`: "sw KSEG1" leaves valid bits 5 and no match.
    let mut m = machine(&[sw(2, 4, 0), lw(3, 5, 0), NOP]);
    m.cpu.sr = sr::ISC;
    m.cpu.bcc = TAG_MODE & !(1 << 11);
    m.cpu.gpr[2] = 5;
    m.cpu.gpr[4] = UNCACHED | 0x3000;
    m.cpu.gpr[5] = CACHED | 0x3000;
    m.steps(3);
    assert_eq!(m.cpu.gpr[3], 0x05);
}

#[test]
fn isolation_without_tag_mode_reaches_the_code() {
    let mut m = machine(&[sw(2, 0, 0x3008), lw(3, 0, 0x5008), NOP]);
    m.cpu.sr = sr::ISC;
    m.cpu.icache.tags[0] = 0x4003;
    m.cpu.gpr[2] = 0x1234_5678;
    m.steps(3);
    assert_eq!(m.cpu.icache.code[2], 0x1234_5678);
    assert_eq!(m.cpu.gpr[3], 0x1234_5678, "whatever the page");
    assert_eq!((m.cpu.icache.tags[0], m.bus.accesses), (0x4003, 0));
}

#[test]
fn the_cache_control_register_is_inside_the_processor() {
    let mut m = machine(&[
        sw(2, 4, 0),
        lw(3, 4, 0),
        i(0x25, 4, 5, 0), // LHU
        i(0x24, 4, 6, 0), // LBU
        NOP,
    ]);
    m.cpu.gpr[2] = 0xFFFF_F7FF;
    m.cpu.gpr[4] = BCC;
    m.steps(5);
    // Bits 6 and 10 always read 0.
    assert_eq!(m.cpu.gpr[3], 0xFFFF_F3BF);
    assert_eq!((m.cpu.gpr[5], m.cpu.gpr[6]), (0xF3BF, 0xBF));
    assert_eq!((m.bus.accesses, m.cpu.bus_error), (0, 0));
}

// --- Blocks ---

#[test]
fn a_block_ends_after_a_delay_slot() {
    let mut m = machine(&[NOP, bne(0, 0, 4), NOP, NOP]);
    assert_eq!((m.block(), m.cpu.pc), (3, START + 12));
    // A branch in the slot goes on to its own slot.
    let mut m = machine(&[j(0x2000), j(0x3000)]);
    assert_eq!((m.block(), m.cpu.pc), (3, 0x3000));
}

#[test]
fn a_block_ends_with_an_exception_or_a_handled_break() {
    let mut m = machine(&[NOP, SYSCALL, NOP]);
    assert_eq!((m.block(), m.cpu.pc), (2, 0x8000_0080));
    let mut m = machine(&[NOP, BREAK, NOP]);
    m.bus.handle_breaks = true;
    m.cpu.gpr[2] = 0x2000;
    assert_eq!((m.block(), m.cpu.pc), (2, 0x2000));
    // A data bus error does not wait for the end of the block.
    let mut m = machine(&[lw(2, 4, 0), NOP, NOP]);
    m.cpu.gpr[4] = MEMORY;
    assert_eq!(m.block(), 1);
    m.raised(code::BUS_DATA, START + 4);
}

#[test]
fn a_block_ends_after_a_change_to_the_system_registers() {
    for opcode in [mtc0(0, 12), RFE, sw(0, 4, 0)] {
        let mut m = machine(&[NOP, opcode, NOP]);
        m.cpu.gpr[4] = BCC;
        assert_eq!((m.block(), m.cpu.pc), (2, START + 8), "opcode {opcode:08X}");
    }
}

#[test]
fn a_block_ends_after_64_instructions() {
    let mut m = machine(&[]);
    assert_eq!(m.block(), 64);
    // Unless a delay slot comes next, even when branches follow each other for ever.
    let mut m = machine(&[]);
    m.put(START + 63 * 4, &[beq(0, 0, 4)]);
    assert_eq!(m.block(), 65);
    let mut m = machine(&[j(START), j(START)]);
    assert_eq!(m.block(), 65);
}

#[test]
fn interrupts_wait_for_the_end_of_a_block_only_at_block_grain() {
    let mut m = machine(&[NOP, NOP, j(0x2000), NOP]);
    m.cpu.sr = LINE_ON;
    assert_eq!(m.block(), 4);
    m.bus.line = true;
    assert_eq!(m.block(), 0);
    m.raised(code::INTERRUPT, 0x2000);
}

#[test]
fn both_grains_run_until_the_clock_asks() {
    let mut a = machine(&[addiu(2, 2, 1), j(START), NOP]);
    let mut b = machine(&[addiu(2, 2, 1), j(START), NOP]);
    Interpreter.run(&a.config, &mut a.cpu, &mut a.bus, 100, Grain::Instruction);
    Interpreter.run(&b.config, &mut b.cpu, &mut b.bus, 100, Grain::Block);
    assert_eq!((a.cpu.clock, b.cpu.clock), (100, 102), "the block of three ends later");
    a.steps(2);
    assert!(a.cpu == b.cpu);
}

// --- State ---

#[test]
fn the_layout_is_fixed() {
    assert_eq!(offset_of!(Cpu, gpr), 0);
    assert_eq!(offset_of!(Cpu, pc), 136);
    assert_eq!(offset_of!(Cpu, clock), 208);
    assert_eq!(offset_of!(Cpu, instructions), 224);
    assert_eq!(offset_of!(Cpu, icache) + offset_of!(ICache, tags), 232);
    assert_eq!(offset_of!(Cpu, icache) + offset_of!(ICache, code), 1256);
    assert_eq!(offset_of!(Cpu, gte), 5352);
    assert_eq!(offset_of!(Gte, control), 128);
    assert_eq!(offset_of!(Gte, pending), 256);
    assert_eq!(size_of::<Cpu>(), 5352 + 256 + 32 * MOST_PENDING + 24);
}

#[test]
fn a_saved_state_continues_the_same() {
    // Stop with a load on its way, a product not ready and code in the cache.
    let mut m = machine(&[r(0x19, 3, 3, 0), j(START), lw(3, 0, 0x100)]);
    m.bus.set_word(0x100, 7);
    m.cpu.bcc = FOUR;
    m.steps(5);
    assert_eq!(m.cpu.branch, 2);
    m.steps(1);
    assert_eq!(m.cpu.load_reg, 3);
    let saved = bincode::serialize(&m.cpu).unwrap();
    let restored: Cpu = bincode::deserialize(&saved).unwrap();
    assert!(restored == m.cpu);

    let mut again = machine(&[]);
    again.bus.memory.copy_from_slice(&m.bus.memory);
    again.cpu = restored;
    m.steps(20);
    again.steps(20);
    assert!(again.cpu == m.cpu);
}
