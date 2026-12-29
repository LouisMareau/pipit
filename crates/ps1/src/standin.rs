//! **Test scaffolding, not the start of Pipit's BIOS.** Without a BIOS a program
//! has nobody to print its text or answer its calls, so this answers the few the
//! nugget tests and the ps1-tests pictures make, and stops the program at any
//! other, naming it.
//! The BIOS has its own card, and whoever writes it should not read this file.
//!
//! One `break` with a number of Pipit's own sits at each address a program can
//! arrive at. An exception is raised as on a console and gets here only if the
//! program has not put a handler of its own at the vector.

use crate::memory::Bus;
use pipit_mips::{cause, code, Cpu, Gte};
use serde::{Deserialize, Serialize};

/// Why a program is not running any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stop {
    /// It ended itself, with this exit code.
    Exited(u32),
    /// Its first function returned.
    Returned,
    /// It called a BIOS function that nothing answers.
    UnknownCall { vector: u32, function: u32 },
    /// An exception it does not handle itself.
    Exception { code: u32, epc: u32, bad_vaddr: u32 },
    /// It did not stop within the instructions it was given.
    Limit,
}

/// `break` with a number that has no meaning elsewhere. It counts only at the
/// addresses below, so a program using the same number still gets its exception.
const HOOK: u32 = 0x5_0531 << 6 | 0x0D;

/// The debug and general exception vectors and the three BIOS call addresses.
const DEBUG_VECTOR: u32 = 0x40;
const VECTOR: u32 = 0x80;
const CALLS_A: u32 = 0xA0;
const CALLS_B: u32 = 0xB0;
const CALLS_C: u32 = 0xC0;
/// The return address a program starts with: any free word would do.
pub(crate) const RETURNED: u32 = 0x8000_00F0;

/// How the nugget tests end: `break` with this number and the exit code in `$a0`.
const TEST_END: u32 = 0x0004_000D;

/// The most a formatted print may produce, against a text without an end.
const PRINT_LIMIT: usize = 1 << 16;

/// What a program did to get its interrupts, which it takes through the BIOS.
/// The calls and the order of the block are facts from psx-spx.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Interrupts {
    /// The address of the 12 registers to go on with, 0 for none.
    pub(crate) block: u32,
    /// The registers as they were when the interrupt came.
    pub(crate) gpr: [u32; 32],
    pub(crate) hi: u32,
    pub(crate) lo: u32,
    pub(crate) sr: u32,
    pub(crate) epc: u32,
}

/// The registers in the block, behind the address to go on at: `sp`, `fp`, `s0`
/// to `s7` and `gp`.
const BLOCK: [usize; 11] = [29, 30, 16, 17, 18, 19, 20, 21, 22, 23, 28];

const V0: usize = 2;
const A0: usize = 4;
const T1: usize = 9;
const SP: usize = 29;
const RA: usize = 31;

pub(crate) fn install(bus: &mut Bus) {
    for at in [DEBUG_VECTOR, VECTOR, CALLS_A, CALLS_B, CALLS_C, RETURNED & 0xFFFF] {
        bus.write_ram(at as usize, 4, HOOK);
    }
}

/// A `break` ran. Returns whether it was one of ours, and then has dealt with it.
pub(crate) fn call(cpu: &mut Cpu, bus: &mut Bus, opcode: u32) -> bool {
    // `pc` is already the following instruction.
    let at = cpu.pc.wrapping_sub(4) & 0x1FFF_FFFF;
    if opcode != HOOK {
        return false;
    }
    let stop = match at {
        VECTOR => exception(cpu, bus),
        CALLS_A | CALLS_B | CALLS_C => bios_call(cpu, bus, at),
        DEBUG_VECTOR => Some(Stop::UnknownCall { vector: at, function: 0 }),
        _ if at == RETURNED & 0x1FFF_FFFF => Some(Stop::Returned),
        _ => return false,
    };
    bus.stop = stop;
    true
}

fn exception(cpu: &mut Cpu, bus: &mut Bus) -> Option<Stop> {
    let code = cpu.cause >> 2 & 31;
    let in_slot = cpu.cause & cause::BD != 0;
    match code {
        code::SYSCALL if !in_slot => {
            // The interrupt switch as it was before the exception.
            const WAS_ON: u32 = 1 << 2;
            match cpu.gpr[A0] {
                // Enter a critical section: interrupts off, and tell if they were on.
                1 => {
                    cpu.gpr[V0] = u32::from(cpu.sr & WAS_ON != 0);
                    cpu.sr &= !WAS_ON;
                }
                // Leave it: interrupts on.
                2 => cpu.sr |= WAS_ON,
                function => return Some(Stop::UnknownCall { vector: VECTOR, function }),
            }
            cpu.return_from_exception();
            cpu.jump(cpu.epc.wrapping_add(4));
            None
        }
        code::BREAK if bus.peek_word(cpu.epc) == Some(TEST_END) => Some(Stop::Exited(cpu.gpr[A0])),
        code::INTERRUPT if bus.interrupts.block != 0 => {
            let block = bus.interrupts.block;
            let word = |n: u32| bus.peek_word(block.wrapping_add(4 * n)).unwrap_or(0);
            let handler = word(0);
            let registers = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11].map(word);
            let Cpu { gpr, hi, lo, sr, mut epc, .. } = *cpu;
            // A command of the geometry coprocessor has run already (psx-spx).
            if !in_slot && bus.peek_word(epc).is_some_and(Gte::is_command) {
                epc = epc.wrapping_add(4);
            }
            bus.interrupts = Interrupts { block, gpr, hi, lo, sr, epc };
            for (at, value) in BLOCK.into_iter().zip(registers) {
                cpu.gpr[at] = value;
            }
            cpu.jump(handler);
            None
        }
        _ => Some(Stop::Exception { code, epc: cpu.epc, bad_vaddr: cpu.bad_vaddr }),
    }
}

/// Functions are numbered in `$t1`, with the arguments of an ordinary call.
fn bios_call(cpu: &mut Cpu, bus: &mut Bus, vector: u32) -> Option<Stop> {
    let argument = cpu.gpr[A0];
    match (vector, cpu.gpr[T1]) {
        // Put character.
        (CALLS_B, 0x3D) => bus.text.push(argument as u8),
        // Open event. "No" makes the tests give up looking for a debugging host.
        (CALLS_B, 0x08) => cpu.gpr[V0] = u32::MAX,
        // Formatted print.
        (CALLS_A, 0x3F) => {
            let text = print(cpu, bus);
            bus.text.extend(text);
        }
        // Flush the instruction cache.
        (CALLS_A, 0x44) => cpu.icache.invalidate(),
        // Where to go on when an interrupt comes.
        (CALLS_B, 0x19) => bus.interrupts.block = argument,
        // Return from an interrupt.
        (CALLS_B, 0x17) => {
            let Interrupts { gpr, hi, lo, sr, epc, .. } = bus.interrupts;
            (cpu.gpr, cpu.hi, cpu.lo, cpu.sr) = (gpr, hi, lo, sr);
            cpu.return_from_exception();
            cpu.jump(epc);
            return None;
        }
        // Settings of the BIOS's own handlers, which there are none of, and the
        // end of its disc driver.
        (CALLS_B, 0x5B) | (CALLS_C, 0x0A) | (CALLS_A, 0x72) => {}
        // Exit.
        (CALLS_A, 0x3A) => return Some(Stop::Exited(argument)),
        (_, function) => return Some(Stop::UnknownCall { vector, function }),
    }
    cpu.jump(cpu.gpr[RA]);
    None
}

/// The bytes of a text up to its 0, or to the end of readable memory.
fn text_at(bus: &Bus, addr: u32) -> impl Iterator<Item = u8> + '_ {
    (0..PRINT_LIMIT as u32).map_while(move |i| bus.peek(addr.wrapping_add(i)).filter(|&b| b != 0))
}

/// Formats what the nugget tests use: `%c`, `%s`, `%d`, `%x`, the last two also with
/// `l`, a width and a leading 0, `%-20s`, and `%%`. Anything else is printed as it stands.
fn print(cpu: &Cpu, bus: &Bus) -> Vec<u8> {
    // Arguments 1 to 3 are in registers, the rest on the stack behind the room
    // left for the first four.
    let mut arguments = (1..).map(|n: u32| match n {
        1..=3 => cpu.gpr[A0 + n as usize],
        _ => bus.peek_word(cpu.gpr[SP].wrapping_add(4 * n)).unwrap_or(0),
    });
    let format: Vec<u8> = text_at(bus, cpu.gpr[A0]).collect();
    let mut out = Vec::new();
    let mut rest = &format[..];
    while let Some((&byte, after)) = rest.split_first() {
        if out.len() >= PRINT_LIMIT {
            break;
        }
        rest = after;
        if byte != b'%' {
            out.push(byte);
            continue;
        }
        let left = after.first() == Some(&b'-');
        let after = &after[usize::from(left)..];
        let digits = after.iter().take_while(|b| b.is_ascii_digit()).count();
        let (width, kind) = after.split_at(digits);
        let zeros = width.first() == Some(&b'0');
        // At most two digits count, so a width cannot ask for much.
        let width = width.iter().rev().take(2).rev().fold(0, |w, b| w * 10 + usize::from(b - b'0'));
        let long = usize::from(kind.first() == Some(&b'l'));
        let mut argument = || arguments.next().unwrap_or(0);
        let piece = match kind.get(long) {
            Some(b's') if long == 0 && (left || digits == 0) => {
                let mut text: Vec<u8> = text_at(bus, argument()).collect();
                text.resize(text.len().max(width), b' ');
                text
            }
            _ if left => {
                out.extend(b"%-");
                rest = after;
                continue;
            }
            Some(b'd') => {
                let value = argument() as i32;
                if zeros { format!("{value:0width$}") } else { format!("{value:width$}") }
                    .into_bytes()
            }
            Some(b'x') => {
                let value = argument();
                if zeros { format!("{value:0width$x}") } else { format!("{value:width$x}") }
                    .into_bytes()
            }
            Some(b'c') if digits + long == 0 => vec![argument() as u8],
            Some(b'%') if digits + long == 0 => vec![b'%'],
            _ => {
                out.push(b'%');
                continue;
            }
        };
        out.extend(piece);
        rest = &kind[long + 1..];
    }
    out.truncate(PRINT_LIMIT);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatted_print() {
        let mut cpu = Cpu::new();
        let mut bus = Bus::new();
        let mut put = |at: usize, text: &[u8]| bus.ram[at..at + text.len()].copy_from_slice(text);
        put(0x1000, b"%-6s|%d%% %08lx|%5ld|%lx %c %q %-5d 50%\0");
        put(0x2000, b"text\0");
        put(
            0x3010,
            &[(-12i32).to_le_bytes(), 0xABCDi32.to_le_bytes(), 0x4Ei32.to_le_bytes()].concat(),
        );
        cpu.gpr[A0..A0 + 4].copy_from_slice(&[0x1000, 0x2000, 50, 0x1F]);
        cpu.gpr[SP] = 0x3000;
        let text = String::from_utf8(print(&cpu, &bus)).unwrap();
        assert_eq!(text, "text  |50% 0000001f|  -12|abcd N %q %-5d 50%");
    }

    #[test]
    fn formatted_print_has_an_end() {
        let mut cpu = Cpu::new();
        let mut bus = Bus::new();
        bus.ram.fill(b's');
        for at in (0..0x1_0000).step_by(2) {
            bus.ram[at] = b'%';
        }
        cpu.gpr[A0..A0 + 4].fill(0);
        assert_eq!(print(&cpu, &bus).len(), PRINT_LIMIT);
    }
}
