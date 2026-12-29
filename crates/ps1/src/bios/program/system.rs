//! Stopping, and what the BIOS says of itself.

use super::super::asm::{reg::*, Assembler};
use super::super::host;
use super::ram::*;

/// The day this BIOS was written, as packed decimal (PSF-1940).
const DATE: u32 = 0x2026_1229;
/// The version text (PSF-1940). No region letter ends it (PSF-1942).
const VERSION: &[u8] = b"Pipit's own BIOS, version 1\0";

/// What GetSystemInfo gives for 0 to 0Eh (PSF-1940, PSF-1941), except for the two
/// that are worked out.
const INFORMATION: [u32; 15] = [DATE, 3, 0, 0, 0, 0, 0, 0x400, 0, 0x200, 0, 0, 1, 1, 1];
const TEXT: i16 = 2;
const KILOBYTES: i16 = 5;

pub(super) fn write(a: &mut Assembler) {
    // A 06h, A 3Ah and B 38h (PSF-1950).
    a.label("exit");
    a.mov(A1, A0);
    // A A1h (PSF-1952). Own choice: what the codes mean is unknown; the run ends
    // with the code as if the program had ended itself.
    a.label("SystemError");
    a.li(A0, 1);
    a.seam(host::STOP);
    a.go("SystemError");

    // A B4h.
    a.label("GetSystemInfo");
    a.li(T0, TEXT as u32);
    a.beq(A0, T0, "the version");
    a.li(T0, KILOBYTES as u32);
    a.beq(A0, T0, "the memory size");
    a.sltiu(T0, A0, INFORMATION.len() as i16);
    a.if_zero(T0, "nothing");
    a.la(T1, "information");
    a.sll(T0, A0, 2);
    a.addu(T1, T1, T0);
    a.lw(V0, 0, T1);
    a.ret();
    a.label("the version");
    a.la(V0, "version text");
    a.ret();
    a.label("the memory size");
    a.var(V0, MEGABYTES);
    a.jr(RA);
    a.sll(V0, V0, 10);

    a.label("information");
    INFORMATION.iter().for_each(|&word| a.word(word));
    a.label("version text");
    a.bytes(VERSION);
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::Stop;

    /// PSF-1940, PSF-1941. The size is tested with SetMem.
    #[test]
    fn system_information() {
        let asks: Vec<_> = (0..=0x11).map(|index| ask(0xA0, 0xB4, &[index])).collect();
        let (results, console) = results(&asks);
        assert_eq!(results[..2], [DATE, 3]);
        assert_eq!(bytes(&console, results[2], VERSION.len() as u32), VERSION);
        assert_eq!(results[3..6], [0, 0, 2048]);
        assert_eq!(results[6..], [0, 0x400, 0, 0x200, 0, 0, 1, 1, 1, 0, 0, 0]);
    }

    /// PSF-1952. That the code is the one the run ends with is a choice.
    #[test]
    fn system_error() {
        let (stop, _) = stopped(|a| call(a, &ask(0xA0, 0xA1, &[u32::from(b'B'), 7])));
        assert_eq!(stop, Stop::Exited(7));
        let (stop, _) = stopped(|a| call(a, &ask(0xA0, 0x40, &[])));
        assert!(matches!(stop, Stop::Exception { .. }));
    }
}
