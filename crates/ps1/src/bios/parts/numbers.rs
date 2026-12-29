//! Characters as digits and letters, and numbers from text.

use super::super::asm::reg::*;
use super::Call;

/// What todigit gives for anything but a digit or letter (PSF-1401).
const NO_DIGIT: u32 = 0x0098_967F;

fn value(byte: u8) -> Option<u32> {
    (byte as char).to_digit(36)
}

/// todigit (PSF-1401). Own choice: the fact leaves `80h` to `FFh` unknown; they are
/// no digits either.
pub(super) fn digit(call: &mut Call) {
    call.cycles = super::BYTE;
    call.end(value(call.get(A0) as u8).unwrap_or(NO_DIGIT));
}

/// toupper (PSF-1402). Own choice: the fact leaves unknown which values from `80h`
/// on change; none.
pub(super) fn upper_case(call: &mut Call) {
    call.cycles = super::BYTE;
    call.end(u32::from((call.get(A0) as u8).to_ascii_uppercase()));
}

/// tolower, with the same choice.
pub(super) fn lower_case(call: &mut Call) {
    call.cycles = super::BYTE;
    call.end(u32::from((call.get(A0) as u8).to_ascii_lowercase()));
}

/// Which service reads the number, in `A3`.
pub(in super::super) const STRTOL: u32 = 0;
pub(in super::super) const STRTOUL: u32 = 1;
/// atoi and atol.
pub(in super::super) const ATOI: u32 = 2;
/// atob: `A1` is where the value goes, and the result where the reading stopped.
pub(in super::super) const ATOB: u32 = 3;

/// Reads the number at `A0`. For strtol and strtoul `A1` is where to store the
/// address it stopped at, and `A2` the base (PSF-1403 to PSF-1407). `T0` is the
/// number so far, `T1` whether it is negative.
pub(super) fn read(call: &mut Call) {
    const DIGITS: u32 = 2;
    let service = call.get(A3);
    if call.get(A0) == 0 {
        return call.end(0);
    }
    if call.begins() {
        call.set(T0, 0);
        call.set(T1, 0);
        if !(2..=36).contains(&call.get(A2)) {
            call.set(A2, 10);
        }
    }
    while call.get(T9) != DIGITS && call.goes_on() {
        // Own choice: PSF-1403 names no blanks above 7Fh; none are.
        let first = call.byte(call.get(A0));
        if matches!(first, 9..=13 | b' ') {
            call.step(A0);
            continue;
        }
        if first == b'-' && service != STRTOUL {
            call.set(T1, 1);
            call.step(A0);
        }
        prefix(call, service == ATOI);
        call.set(T9, DIGITS);
    }
    while call.get(T9) == DIGITS && call.goes_on() {
        let (at, base) = (call.get(A0), call.get(A2));
        let byte = call.byte(at);
        if let Some(digit) = value(byte).filter(|&digit| digit < base) {
            call.set(T0, call.get(T0).wrapping_mul(base).wrapping_add(digit));
            call.step(A0);
            continue;
        }
        let number = if call.get(T1) != 0 { call.get(T0).wrapping_neg() } else { call.get(T0) };
        let (stored, result) = if service == ATOB { (number, at) } else { (at, number) };
        if call.get(A1) != 0 {
            call.put_word(call.get(A1), stored);
        }
        return call.end(result);
    }
}

/// Goes over a prefix and takes the base it stands for.
fn prefix(call: &mut Call, zero_is_octal: bool) {
    let at = call.get(A0);
    let (base, length) = match call.byte(at) {
        b'0' => match call.byte(at.wrapping_add(1)) {
            b'b' => (2, 2),
            b'x' => (16, 2),
            _ if zero_is_octal => (8, 1),
            _ => return,
        },
        b'o' if !zero_is_octal => (8, 1),
        _ => return,
    };
    call.set(A2, base);
    call.set(A0, at.wrapping_add(length));
}
