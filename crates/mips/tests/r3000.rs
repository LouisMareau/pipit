//! The SingleStepTests r3000 data: 1,000 random cases for each of 55
//! instructions, each one step from a full state to the next.
//!
//! It was generated from another emulator, not measured on a console, so it is a
//! cross-check and not the proof. It has exceptions (5,468 cases), and none of
//! the coprocessor, interrupt, bus error or cache cases: `processor.rs` has those.
//!
//! The files are not part of the repository: `scripts/fetch-ps1-tests.sh` gets
//! them. `docs/research/ps1-test-programs.md` describes the format.

#[path = "../../../tests/expectations/ps1.rs"]
mod expectations;

use pipit_common::expectations::Score;
use pipit_mips::{Backend, Bus, BusError, Config, Cpu, Grain, Interpreter};
use std::collections::BTreeMap;
use std::path::PathBuf;

const CASES: u32 = 1000;

/// CAUSE bits that are not compared. 8-15: the data starts from random bits
/// there, which the hardware does not allow. 28-29: the data copies them from the
/// opcode; the documentation gives them a meaning only for a missing coprocessor.
const CAUSE_IGNORED: u32 = 0xFF00 | 3 << 28;

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> [u8; N] {
        let (head, rest) = self.0.split_first_chunk().expect("the file ends too early");
        self.0 = rest;
        *head
    }

    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.bytes())
    }

    fn u64(&mut self) -> u64 {
        u64::from_le_bytes(self.bytes())
    }
}

/// Registers, HI, LO, EPC, TAR, CAUSE, PC, then the branch (target, slot, taken)
/// and the load on its way (register or -1, value).
#[derive(Clone, Copy)]
struct State([u32; 43]);

impl State {
    fn read(reader: &mut Reader) -> Self {
        Self(std::array::from_fn(|_| reader.u32()))
    }

    fn cpu(&self) -> Cpu {
        let s = &self.0;
        let mut cpu = Cpu::new();
        cpu.sr = 0;
        cpu.bcc = 0;
        cpu.gpr.copy_from_slice(&s[..32]);
        [cpu.hi, cpu.lo, cpu.epc, cpu.tar, cpu.cause] = s[32..37].try_into().unwrap();
        cpu.jump(s[37]);
        if s[39] != 0 {
            cpu.branch = 1;
            cpu.branch_pc = cpu.pc.wrapping_sub(4);
            if s[40] != 0 {
                cpu.branch = 2;
                cpu.next_pc = s[38];
            }
        }
        if s[41] as i32 > 0 {
            (cpu.load_reg, cpu.load_value) = (s[41], s[42]);
        }
        cpu
    }
}

/// What is compared, by name. The branch target counts only when it is followed.
fn compared(cpu: &Cpu) -> impl PartialEq + std::fmt::Debug {
    (
        (cpu.gpr, cpu.hi, cpu.lo),
        ("epc", cpu.epc, "tar", cpu.tar, "cause", cpu.cause & !CAUSE_IGNORED),
        ("pc", cpu.pc, "next", cpu.next_pc, "branch", cpu.branch),
        ("load", cpu.load_reg, cpu.load_value),
    )
}

/// All 32 address bits as plain memory. Reads are answered from the case, byte by
/// byte; what is read and written is recorded.
struct CaseBus {
    opcode: u32,
    memory: BTreeMap<u32, u8>,
    read: BTreeMap<u32, u8>,
    written: BTreeMap<u32, u8>,
}

impl Bus for CaseBus {
    fn read(&mut self, _: &mut u64, addr: u32, width: u32) -> Result<u32, BusError> {
        let mut value = 0;
        for i in 0..width {
            let at = addr.wrapping_add(i);
            // A byte the case does not have shows up in the comparison.
            let byte = self.memory.get(&at).copied().unwrap_or(0);
            self.read.insert(at, byte);
            value |= (byte as u32) << (8 * i);
        }
        Ok(value)
    }

    fn write(&mut self, _: &mut u64, addr: u32, width: u32, value: u32) -> Result<(), BusError> {
        for i in 0..width {
            self.written.insert(addr.wrapping_add(i), (value >> (8 * i)) as u8);
        }
        Ok(())
    }

    fn fetch(&mut self, _: &mut u64, _: u32, _: u32, out: &mut [u32; 4]) -> Result<u32, BusError> {
        out[0] = self.opcode;
        Ok(1)
    }

    fn irq_line(&self) -> bool {
        false
    }
}

/// Runs the cases of one file. Returns how many matched, and the first that did not.
fn run(data: &[u8]) -> (u32, Option<String>) {
    let mut reader = Reader(data);
    let (mut passed, mut first) = (0, None);
    assert_eq!(reader.u32(), CASES);
    for case in 0..CASES {
        let _name: [u8; 51] = reader.bytes();
        let opcode = reader.u32();
        let _address = reader.u32();
        let start = State::read(&mut reader);
        let end = State::read(&mut reader);
        let (mut reads, mut writes) = (BTreeMap::new(), BTreeMap::new());
        for _ in 0..reader.u32() {
            let value = reader.u64();
            let action = reader.u32();
            let addr = reader.u64() as u32;
            let size = reader.u32();
            // 1 reads, 2 writes, 4 fetches the opcode.
            let bytes = match action {
                1 => &mut reads,
                2 => &mut writes,
                _ => continue,
            };
            for i in 0..size {
                bytes.insert(addr.wrapping_add(i), (value >> (8 * i)) as u8);
            }
        }

        let mut cpu = start.cpu();
        let mut bus =
            CaseBus { opcode, memory: reads, read: BTreeMap::new(), written: BTreeMap::new() };
        let config = Config { cop2: false, ..Config::PLAYSTATION };
        Interpreter.run(&config, &mut cpu, &mut bus, 0, Grain::Instruction);

        let expected = end.cpu();
        if compared(&cpu) == compared(&expected) && bus.read == bus.memory && bus.written == writes
        {
            passed += 1;
        } else if first.is_none() {
            first = Some(format!(
                "case {case}, opcode {opcode:08X}\n  got      {:X?}\n  expected {:X?}\n  \
                 read {:X?} of {:X?}\n  wrote {:X?}, expected {writes:X?}",
                compared(&cpu),
                compared(&expected),
                bus.read,
                bus.memory,
                bus.written,
            ));
        }
    }
    assert!(reader.0.is_empty(), "the file goes on after its last case");
    (passed, first)
}

#[test]
fn r3000_single_steps() {
    let Some(directory) = expectations::test_file("r3000/v1", "fetch-ps1-tests.sh") else {
        return;
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_string_lossy().ends_with(".json.bin"))
        .collect();
    files.sort();

    let mut measured = Vec::new();
    for path in &files {
        let file = path.file_name().unwrap().to_string_lossy();
        // This one holds the store halfword instruction, SH, not a shift.
        let name = match file.trim_end_matches(".json.bin") {
            "SHL" => "SH",
            name => name,
        };
        let (passed, first) = run(&std::fs::read(path).unwrap());
        if let Some(first) = first {
            println!("{name}: {passed} of {CASES}; first failure: {first}");
        }
        measured.push((name.to_string(), Score::Count(passed)));
    }
    expectations::compare("r3000", &measured);
}
