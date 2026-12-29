//! What the tests of the program share. Each runs a small program of its own on a
//! console with this BIOS.

use super::super::asm::{reg::*, Assembler};
use crate::{Ps1, Stop};
use std::cell::RefCell;

pub(super) const LOAD: u32 = 0x8001_0000;
/// A routine in every program that compares two words, for sorting.
pub(super) const COMPARE: u32 = LOAD + 8;
/// Where a program puts what the test looks at afterwards.
pub(super) const KEPT: u32 = 0x8003_0000;
/// Where [`put`] puts things.
const DATA: u32 = 0x8002_0000;
/// Far more than any of the programs needs, writing two blocks to a card included: about
/// 330 picture frames.
const PLENTY: u64 = 150_000_000;

thread_local! {
    /// The data of the program being written. Every test has a thread of its own.
    static PUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Puts bytes into the program, at a multiple of 4, and returns their address.
pub(super) fn put(bytes: &[u8]) -> u32 {
    PUT.with_borrow_mut(|data| {
        data.resize(data.len().next_multiple_of(4), 0);
        let at = DATA + data.len() as u32;
        data.extend(bytes);
        at
    })
}

pub(super) fn put_words(words: &[u32]) -> u32 {
    put(&words.iter().flat_map(|word| word.to_le_bytes()).collect::<Vec<_>>())
}

/// A request: the address it goes through, the number and the arguments.
#[derive(Clone)]
pub(super) struct Ask {
    through: u32,
    number: u32,
    arguments: Vec<u32>,
}

pub(super) fn ask(through: u32, number: u32, arguments: &[u32]) -> Ask {
    Ask { through, number, arguments: arguments.to_vec() }
}

/// Makes the request (PSF-1101, PSF-1102). The stack has room for it.
pub(super) fn call(a: &mut Assembler, ask: &Ask) {
    for (i, &argument) in ask.arguments.iter().enumerate() {
        if i < 4 {
            a.li(A0 + i as u32, argument);
        } else {
            a.li(T0, argument);
            a.sw(T0, 4 * i as i16, SP);
        }
    }
    ask_with_registers(a, ask.through, ask.number);
}

/// Makes a request with the arguments that are in the registers.
pub(super) fn ask_with_registers(a: &mut Assembler, through: u32, number: u32) {
    a.li(T1, number);
    a.li(T2, through);
    a.jalr(RA, T2);
    a.nop();
}

/// Keeps a register for the test, as word `index` at [`KEPT`].
pub(super) fn keep(a: &mut Assembler, register: u32, index: u32) {
    a.lui(AT, (KEPT >> 16) as u16);
    a.sw(register, 4 * index as i16, AT);
}

/// A program file, with the routine at [`COMPARE`] behind its first jump.
pub(super) fn program(write: impl FnOnce(&mut Assembler)) -> Vec<u8> {
    PUT.with_borrow_mut(Vec::clear);
    let mut a = Assembler::new(LOAD);
    a.beq(ZERO, ZERO, "main");
    a.nop();
    a.get(T0, 0, A0);
    a.get(T1, 0, A1);
    a.jr(RA);
    a.subu(V0, T0, T1);
    a.label("main");
    // Like any routine it gives back R16 to R23, with room for eight arguments.
    let frame = a.enter("the program", &[S0, S1, S2, S3, S4, S5, S6, S7], 0x20);
    write(&mut a);
    a.leave(&frame);
    let code = a.finish();
    let mut body: Vec<u8> = code.iter().flat_map(|word| word.to_le_bytes()).collect();
    assert!(body.len() <= (DATA - LOAD) as usize);
    body.resize((DATA - LOAD) as usize, 0);
    PUT.with_borrow(|data| body.extend(data));
    file(&body)
}

pub(super) fn file(body: &[u8]) -> Vec<u8> {
    let mut file = b"PS-X EXE".to_vec();
    file.resize(0x800, 0);
    for (at, value) in [(0x10, LOAD), (0x18, LOAD), (0x1C, body.len() as u32)] {
        file[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    file.extend(body);
    file
}

/// Runs a program to whatever end it comes to.
pub(super) fn stopped(write: impl FnOnce(&mut Assembler)) -> (Stop, Ps1) {
    let mut console = Ps1::with_bios(&program(write)).unwrap();
    (console.run(PLENTY), console)
}

/// Runs a program that returns on a console that `prepare` was at first.
pub(super) fn run_on(prepare: impl FnOnce(&mut Ps1), write: impl FnOnce(&mut Assembler)) -> Ps1 {
    let mut console = Ps1::with_bios(&program(write)).unwrap();
    prepare(&mut console);
    assert_eq!(console.run(PLENTY), Stop::Returned, "{}", console.registers());
    console
}

/// Runs a program that returns.
pub(super) fn run(write: impl FnOnce(&mut Assembler)) -> Ps1 {
    let (stop, console) = stopped(write);
    assert_eq!(stop, Stop::Returned, "{}", console.registers());
    console
}

/// Makes the requests one after the other and returns their results.
pub(super) fn results(asks: &[Ask]) -> (Vec<u32>, Ps1) {
    results_on(|_| {}, asks)
}

/// The same on a console that `prepare` was at first.
pub(super) fn results_on(prepare: impl FnOnce(&mut Ps1), asks: &[Ask]) -> (Vec<u32>, Ps1) {
    // What the arguments point to was put before the program is written.
    let data = PUT.with_borrow(Vec::clone);
    let console = run_on(prepare, |a| {
        PUT.with_borrow_mut(|put| put.clone_from(&data));
        for (i, ask) in asks.iter().enumerate() {
            call(a, ask);
            keep(a, V0, i as u32);
        }
    });
    ((0..asks.len() as u32).map(|i| word(&console, KEPT + 4 * i)).collect(), console)
}

pub(super) fn word(console: &Ps1, at: u32) -> u32 {
    console.machine.bus.peek_word(at).unwrap()
}

pub(super) fn bytes(console: &Ps1, at: u32, count: u32) -> Vec<u8> {
    (0..count).map(|i| console.machine.bus.peek(at + i).unwrap()).collect()
}
