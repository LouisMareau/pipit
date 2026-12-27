//! The comparison of two backends: it must find nothing between two interpreters,
//! and a planted fault at exactly the step where it happens.

#[allow(dead_code)] // Only its search for test files is used here.
#[path = "../../../tests/expectations/ps1.rs"]
mod expectations;

use pipit_ps1::compare::{compare, Difference, Failure, Options, Summary};
use pipit_ps1::{Backend, Bus, Config, Cpu, Grain, Interpreter, Ps1, Stop};

const LOAD: u32 = 0x8001_0000;
/// Where the program keeps its byte, in RAM.
const DATA: usize = 0x1_1000;

/// Stores a byte, counts down from 2,000 without looking at it, then prints it
/// and exits with it.
fn program() -> Vec<u8> {
    let code: [u32; 19] = [
        0x3C10_8001, //  0: lui   r16, 8001h
        0x2411_07D0, //  1: addiu r17, r0, 2000
        0x2408_0055, //  2: addiu r8, r0, 55h
        0xA208_1000, //  3: sb    r8, 1000h(r16)
        0x2631_FFFF, //  4: loop: addiu r17, r17, -1
        0x1620_FFFE, //  5: bne   r17, r0, loop
        0x0000_0000, //  6: nop
        0x9204_1000, //  7: lbu   r4, 1000h(r16)
        0x0000_0000, //  8: nop
        0x3C1F_8001, //  9: lui   r31, 8001h
        0x37FF_003C, // 10: ori   r31, r31, 3Ch (to 15)
        0x240A_00B0, // 11: addiu r10, r0, B0h
        0x0140_0008, // 12: jr    r10 (put character)
        0x2409_003D, // 13: addiu r9, r0, 3Dh
        0x0000_0000, // 14: nop
        0x240A_00A0, // 15: addiu r10, r0, A0h
        0x0140_0008, // 16: jr    r10 (exit)
        0x2409_003A, // 17: addiu r9, r0, 3Ah
        0x0000_0000, // 18: nop
    ];
    file(&code)
}

/// A program file with `code` loaded and entered at `LOAD`.
fn file(code: &[u32]) -> Vec<u8> {
    let mut file = b"PS-X EXE".to_vec();
    file.resize(0x800, 0);
    for (at, value) in [(0x10, LOAD), (0x18, LOAD), (0x1C, 4 * code.len() as u32)] {
        file[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    file.extend(code.iter().flat_map(|word| word.to_le_bytes()));
    file
}

/// The instruction that stores the byte, and the one that loads it, from 1.
const STORE: u64 = 4;
const READ: u64 = 4 + 3 * 2000 + 1;
/// All of it: up to the exit call's own `break`.
const INSTRUCTIONS: u64 = READ + 6 + 1 + 3 + 1;

#[derive(Clone, Copy, PartialEq)]
enum Fault {
    Register,
    StoredByte,
    Cycle,
    /// Like `Register`, but gone once the backend is reset, as a translation
    /// of code that has since changed would be.
    Forgotten,
}

/// The interpreter, with something wrong after instruction `at`. It is made only
/// of what `pipit-mips` and `pipit-ps1` offer to any backend.
struct Faulty {
    fault: Fault,
    at: u64,
    resets: u32,
}

impl Faulty {
    fn new(fault: Fault, at: u64) -> Self {
        Self { fault, at, resets: 0 }
    }
}

impl Backend<Bus> for Faulty {
    fn run(&mut self, config: &Config, cpu: &mut Cpu, bus: &mut Bus, until: u64, grain: Grain) {
        let before = cpu.instructions;
        Interpreter.run(config, cpu, bus, until, grain);
        if !(before + 1..=cpu.instructions).contains(&self.at) {
            return;
        }
        match self.fault {
            Fault::Register => cpu.gpr[12] ^= 1,
            Fault::StoredByte => bus.ram[DATA] ^= 1,
            Fault::Cycle => cpu.clock += 1,
            // The comparison loads the starting state once.
            Fault::Forgotten if self.resets <= 1 => cpu.gpr[12] ^= 1,
            Fault::Forgotten => {}
        }
    }

    fn reset(&mut self) {
        self.resets += 1;
    }
}

fn start(program: &[u8]) -> Vec<u8> {
    Ps1::new(program).unwrap().save_state()
}

fn difference(fault: Fault, at: u64, options: &Options) -> Difference {
    let file = program();
    match compare(&file, &start(&file), Interpreter, Faulty::new(fault, at), options) {
        Err(Failure::Difference(difference)) => *difference,
        other => panic!("no difference: {other:?}"),
    }
}

/// The names of what differs, with both values.
fn items(difference: &Difference) -> Vec<[&str; 3]> {
    assert_eq!(difference.more, 0);
    difference.items.iter().map(|i| [&*i.name, &*i.reference, &*i.candidate]).collect()
}

#[test]
fn two_interpreters_do_not_differ() {
    let file = program();
    for grain in [Grain::Instruction, Grain::Block] {
        let options = Options { grain, ..Options::default() };
        let summary = compare(&file, &start(&file), Interpreter, Interpreter, &options).unwrap();
        assert_eq!((summary.instructions, summary.stop), (INSTRUCTIONS, Stop::Exited(0x55)));
        if grain == Grain::Instruction {
            assert_eq!(summary.steps, INSTRUCTIONS);
        } else {
            // The loop's 2,000 blocks and a few around it.
            assert!((2000..2010).contains(&summary.steps), "{summary:?}");
        }
    }
}

#[test]
fn it_ends_at_the_limit_and_starts_from_any_state() {
    let file = program();
    let options = Options { max_steps: 100, ..Options::default() };
    let limited = Summary { steps: 100, instructions: 100, stop: Stop::Limit };
    let mut console = Ps1::new(&file).unwrap();
    console.run(3000);
    let state = console.save_state();
    assert_eq!(compare(&file, &state, Interpreter, Interpreter, &options).unwrap(), limited);

    // Steps count from the state, here 3,000 instructions in.
    let faulty = Faulty::new(Fault::Cycle, 3050);
    match compare(&file, &state, Interpreter, faulty, &options) {
        Err(Failure::Difference(difference)) => assert_eq!(difference.step, 50),
        other => panic!("{other:?}"),
    }

    // A stopped program has nothing left to compare.
    console.run(10_000);
    let summary =
        compare(&file, &console.save_state(), Interpreter, Interpreter, &options).unwrap();
    assert_eq!(summary, Summary { steps: 0, instructions: 0, stop: Stop::Exited(0x55) });
}

#[test]
fn a_wrong_register_is_found_at_its_instruction() {
    let found = difference(Fault::Register, 3000, &Options::default());
    assert_eq!((found.step, found.last_equal), (3000, 2999));
    // Instruction 5 is the first of the loop, so 3000 is its second.
    assert_eq!((found.pc, &found.code[..]), (LOAD + 20, &[(LOAD + 20, 0x1620_FFFE)][..]));
    assert_eq!(items(&found), [["r12", "00000000", "00000001"]]);
    assert_eq!(
        found.to_string(),
        "different after step 3000, which started at 80010014\n  \
         80010014 1620FFFE\n  r12: reference 00000000, candidate 00000001\n"
    );
}

#[test]
fn a_wrong_byte_is_found_at_the_store_and_not_where_it_is_read() {
    // With memory compared now and then, and never: then the load sees it first.
    for full_every in [1, 1024, u64::MAX] {
        let options = Options { full_every, max_steps: READ + 3, ..Options::default() };
        let found = difference(Fault::StoredByte, STORE, &options);
        assert_eq!((found.step, found.last_equal), (STORE, STORE - 1), "{full_every}");
        assert_eq!(found.code, [(LOAD + 12, 0xA208_1000)]);
        assert_eq!(items(&found), [["ram[00011000]", "00000055", "00000054"]]);
    }
}

#[test]
fn a_wrong_byte_nobody_reads_is_found_at_the_end() {
    let options = Options { full_every: u64::MAX, max_steps: 50, ..Options::default() };
    let found = difference(Fault::StoredByte, 20, &options);
    assert_eq!((found.step, found.last_equal), (20, 19));
}

#[test]
fn one_cycle_too_many_is_found_at_its_instruction() {
    let found = difference(Fault::Cycle, READ, &Options::default());
    assert_eq!((found.step, found.code[0].0), (READ, LOAD + 28));
    let [[name, reference, candidate]] = items(&found)[..] else { panic!("{found}") };
    let cycles = |text: &str| text.parse::<u64>().unwrap();
    assert_eq!((name, cycles(candidate)), ("clock", cycles(reference) + 1));
}

#[test]
fn between_blocks_the_block_is_named() {
    let options = Options { grain: Grain::Block, ..Options::default() };
    let found = difference(Fault::Register, 3000, &options);
    // The first block is instructions 1 to 7, then one for each time round.
    assert_eq!((found.step, found.last_equal), (999, 998));
    let code = [(LOAD + 16, 0x2631_FFFF), (LOAD + 20, 0x1620_FFFE), (LOAD + 24, 0)];
    assert_eq!((found.pc, &found.code[..]), (LOAD + 16, &code[..]));
    assert_eq!(items(&found), [["r12", "00000000", "00000001"]]);
}

#[test]
fn the_code_shown_is_what_ran_and_not_what_memory_holds() {
    let file = file(&[
        0x3C10_8001, // 0: lui   r16, 8001h
        0x2408_0002, // 1: addiu r8, r0, 2
        0x2529_0001, // 2: loop: addiu r9, r9, 1
        0xAE00_0008, // 3: sw    r0, 8(r16), over instruction 2
        0x2508_FFFF, // 4: addiu r8, r8, -1
        0x1500_FFFC, // 5: bne   r8, r0, loop
        0x0000_0000, // 6: nop
    ]);
    // Instruction 8 is number 2 again, now only in the cache.
    let faulty = Faulty::new(Fault::Cycle, 8);
    match compare(&file, &start(&file), Interpreter, faulty, &Options::default()) {
        Err(Failure::Difference(found)) => assert_eq!(found.code, [(LOAD + 8, 0x2529_0001)]),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_difference_that_does_not_come_back_is_still_reported() {
    let found = difference(Fault::Forgotten, 3000, &Options::default());
    // Memory was last compared after step 2,048.
    assert_eq!((found.step, found.last_equal), (3000, 2048));
    assert_eq!(items(&found), [["r12", "00000000", "00000001"]]);
    assert!(found.to_string().contains("not exact"), "{found}");
}

#[test]
fn a_backend_leaves_no_trace_in_a_state() {
    let file = program();
    let mut reference = Ps1::new(&file).unwrap();
    let mut faulty = Ps1::with_backend(&file, Faulty::new(Fault::Register, 3000)).unwrap();
    reference.run(2999);
    faulty.run(2999);
    assert!(reference.save_state() == faulty.save_state());
    reference.run(1);
    faulty.run(1);
    assert!(reference.save_state() != faulty.save_state());
}

#[test]
fn a_file_or_state_that_does_not_load_is_not_a_difference() {
    let file = program();
    let options = Options::default();
    let result = compare(b"no", &start(&file), Interpreter, Interpreter, &options);
    assert!(matches!(result, Err(Failure::Program(_))));
    let result = compare(&file, b"no", Interpreter, Interpreter, &options);
    assert!(matches!(result, Err(Failure::State(_))));
}

/// Real programs, with exceptions, cache tricks and code that changes itself.
fn nugget(name: &str) {
    let path = format!("nugget/{name}.ps-exe");
    let Some(path) = expectations::test_file(&path, "build-ps1-tests.sh") else {
        return;
    };
    let file = std::fs::read(path).unwrap();
    for grain in [Grain::Instruction, Grain::Block] {
        let options = Options { grain, max_steps: 5_000_000, ..Options::default() };
        match compare(&file, &start(&file), Interpreter, Interpreter, &options) {
            Ok(summary) => {
                println!("{name}, {grain:?}: {summary:?}");
                assert!(matches!(summary.stop, Stop::Exited(_)), "{summary:?}");
            }
            Err(failure) => panic!("{name}, {grain:?}: {failure}"),
        }
    }
}

#[test]
fn two_interpreters_do_not_differ_on_nugget_cpu() {
    nugget("cpu");
}

#[test]
fn two_interpreters_do_not_differ_on_nugget_load_delay() {
    nugget("load-delay");
}

#[test]
fn two_interpreters_do_not_differ_on_nugget_icache() {
    nugget("icache");
}
