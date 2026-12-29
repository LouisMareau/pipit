//! What the console does for its BIOS: not BIOS code, but what a disc drive, a
//! screen message and a debugging cable would do. Registers are used as in an
//! ordinary call: arguments from `$a0` on, the result in `$v0`.

use crate::memory::Bus;
use crate::standin::Stop;
use pipit_mips::Cpu;

/// Copies the program the player opened into RAM, and bytes 10h to 4Bh of its
/// header to `$a0`. `$v0` is 1, or 0 when there is no program or `$a0` is not in
/// RAM. Nothing is cleared, no register set and no cache emptied.
pub(super) const LOAD_PROGRAM: u32 = 0;
/// Ends the run. `$a0` says why: 0 the program returned, 1 it ended itself with
/// the exit code in `$a1`, 2 the exception in the processor's registers, 3 it
/// called function `$a2` at address `$a1`, without which it cannot go on.
pub(super) const STOP: u32 = 1;
/// Shows the character in `$a0` to whoever runs the console.
pub(super) const TEXT: u32 = 2;

/// Writes a request the BIOS does not know into the log. `$t0` is the address it
/// came through, or 0 for a system call, `$t1` its number, and `$a0` to `$a3` the
/// arguments. It changes no register.
pub(super) const UNKNOWN: u32 = 3;

const V0: usize = 2;
const A0: usize = 4;
const T0: usize = 8;
const T1: usize = 9;

/// Runs `service` and returns the cycles it takes, or `None` if there is none.
/// None of these takes time: a console has nothing like them.
pub(super) fn run(service: u32, cpu: &mut Cpu, bus: &mut Bus) -> Option<u64> {
    let [a0, a1, a2] = [0, 1, 2].map(|n| cpu.gpr[A0 + n]);
    match service {
        LOAD_PROGRAM => {
            let program = bus.program.take();
            let loaded = program.as_ref().is_some_and(|program| program.load(bus, a0));
            bus.program = program;
            cpu.gpr[V0] = u32::from(loaded);
        }
        STOP => {
            bus.stop = Some(match a0 {
                0 => Stop::Returned,
                1 => Stop::Exited(a1),
                2 => Stop::Exception {
                    code: cpu.cause >> 2 & 31,
                    epc: cpu.epc,
                    bad_vaddr: cpu.bad_vaddr,
                },
                3 => Stop::UnknownCall { vector: a1, function: a2 },
                _ => return None,
            });
        }
        TEXT => bus.text.push(a0 as u8),
        UNKNOWN => {
            let arguments = [0, 1, 2, 3].map(|n| cpu.gpr[A0 + n]);
            bus.unknown.add(cpu.gpr[T0], cpu.gpr[T1], arguments);
        }
        _ => return None,
    }
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_and_text() {
        let (mut cpu, mut bus) = (Cpu::new(), Bus::new());
        (cpu.cause, cpu.epc, cpu.bad_vaddr) = (4 << 2, 0x8001_0000, 3);
        for (arguments, stop) in [
            ([0, 0, 0], Stop::Returned),
            ([1, 7, 0], Stop::Exited(7)),
            ([2, 0, 0], Stop::Exception { code: 4, epc: 0x8001_0000, bad_vaddr: 3 }),
            ([3, 0xB0, 0x12], Stop::UnknownCall { vector: 0xB0, function: 0x12 }),
        ] {
            cpu.gpr[A0..A0 + 3].copy_from_slice(&arguments);
            assert_eq!(run(STOP, &mut cpu, &mut bus), Some(0));
            assert_eq!(bus.stop, Some(stop));
        }
        cpu.gpr[A0] = u32::from(b'P');
        run(TEXT, &mut cpu, &mut bus);
        assert_eq!(bus.text, b"P");
    }

    #[test]
    fn an_unknown_request_goes_to_the_log_and_changes_nothing() {
        let (mut cpu, mut bus) = (Cpu::new(), Bus::new());
        cpu.gpr[A0..A0 + 4].copy_from_slice(&[1, 2, 3, 4]);
        (cpu.gpr[T0], cpu.gpr[T1]) = (0xB0, 0x5A);
        let before = cpu.clone();
        assert_eq!(run(UNKNOWN, &mut cpu, &mut bus), Some(0));
        assert_eq!((cpu == before, bus.stop), (true, None));
        let text = bus.unknown.to_string();
        assert!(text.starts_with("Game: none\nB0h function 5Ah, times: 1, first with 00000001h"));
    }

    #[test]
    fn without_a_program_none_is_loaded() {
        let (mut cpu, mut bus) = (Cpu::new(), Bus::new());
        cpu.gpr[V0] = 7;
        run(LOAD_PROGRAM, &mut cpu, &mut bus);
        assert_eq!(cpu.gpr[V0], 0);
    }
}
