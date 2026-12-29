//! Areas of memory, a byte at a time.

use super::super::asm::reg::*;
use super::Call;

/// Cycles for each byte (facts-calls.md, "Memory fill, copy, compare and search").
/// The others are taken to be like the first, which is a choice.
const COPIED: u64 = 160;
const FILLED: u64 = 105;

/// Lengths above this do nothing (PSF-1201, PSF-1202, PSF-1205).
const LONGEST: u32 = 0x7FFF_FFFF;

/// How a copy goes on, in `T9`.
const FORWARDS: u32 = 1;
const BACKWARDS: u32 = 2;

fn forwards(call: &mut Call) {
    while call.get(A2) != 0 && call.goes_on() {
        let byte = call.peek(call.get(A1));
        call.put(call.get(A0), byte);
        call.step(A0);
        call.step(A1);
        call.set(A2, call.get(A2) - 1);
        call.cycles += COPIED;
    }
    if call.get(A2) == 0 {
        call.set(T8, 0);
    }
}

/// memcpy: to `A0` from `A1`, `A2` bytes (PSF-1201).
pub(super) fn copy(call: &mut Call) {
    if call.begins() {
        call.set(V0, call.get(A0));
        if call.get(A0) == 0 || call.get(A2) > LONGEST {
            return;
        }
    }
    forwards(call);
}

/// bcopy: from `A0` to `A1`, and the source is the result (PSF-1206).
pub(super) fn copy_swapped(call: &mut Call) {
    if call.begins() {
        let (from, to) = (call.get(A0), call.get(A1));
        call.set(V0, from);
        if from == 0 || call.get(A2) > LONGEST {
            return;
        }
        call.set(A0, to);
        call.set(A1, from);
    }
    forwards(call);
}

/// memmove, with its fault (PSF-1203).
pub(super) fn move_faulty(call: &mut Call) {
    if call.begins() {
        let [to, from, length] = [A0, A1, A2].map(|register| call.get(register));
        call.set(V0, to);
        if to == 0 || length > LONGEST {
            return;
        }
        if from < to && u64::from(to) >= u64::from(from) + u64::from(length) {
            // The first byte moved is the one behind the end: one too many.
            call.set(T9, BACKWARDS);
            call.set(T0, length + 1);
        }
    }
    if call.get(T9) == FORWARDS {
        return forwards(call);
    }
    while call.get(T0) != 0 && call.goes_on() {
        let left = call.get(T0) - 1;
        let byte = call.peek(call.get(A1).wrapping_add(left));
        call.put(call.get(A0).wrapping_add(left), byte);
        call.set(T0, left);
        call.cycles += COPIED;
    }
    if call.get(T0) == 0 {
        call.set(T8, 0);
    }
}

/// memset: at `A0` the byte `A1`, `A2` times (PSF-1202).
pub(super) fn fill(call: &mut Call) {
    if call.begins() {
        let (to, length) = (call.get(A0), call.get(A2));
        if to == 0 || length == 0 || length > LONGEST {
            return call.end(0);
        }
        call.set(V0, to);
    }
    while call.get(A2) != 0 && call.goes_on() {
        call.put(call.get(A0), call.get(A1) as u8);
        call.step(A0);
        call.set(A2, call.get(A2) - 1);
        call.cycles += FILLED;
    }
    if call.get(A2) == 0 {
        call.set(T8, 0);
    }
}

/// memcmp, with its fault: the difference it returns is that of the bytes behind
/// the first pair that differs (PSF-1204).
pub(super) fn compare_faulty(call: &mut Call) {
    let (first, second) = (call.get(A0), call.get(A1));
    if first == 0 || second == 0 {
        return call.end(0);
    }
    while call.goes_on() {
        if call.get(A2) == 0 {
            return call.end(0);
        }
        let (first, second) = (call.get(A0), call.get(A1));
        call.step(A0);
        call.step(A1);
        if call.byte(first) != call.byte(second) {
            let next = [A0, A1].map(|register| u32::from(call.byte(call.get(register))));
            return call.end(next[0].wrapping_sub(next[1]));
        }
        call.set(A2, call.get(A2) - 1);
    }
}

/// memchr: from `A0` on the byte `A1`, within `A2` bytes (PSF-1205).
pub(super) fn find(call: &mut Call) {
    if call.get(A0) == 0 || call.get(A2) > LONGEST {
        return call.end(0);
    }
    while call.goes_on() {
        if call.get(A2) == 0 {
            return call.end(0);
        }
        let at = call.get(A0);
        if call.byte(at) == call.get(A1) as u8 {
            return call.end(at);
        }
        call.step(A0);
        call.set(A2, call.get(A2) - 1);
    }
}

/// For qsort: the two areas of `A2` bytes at `A0` and `A1` change places.
pub(super) fn swap(call: &mut Call) {
    while call.get(A2) != 0 && call.goes_on() {
        let places = [A0, A1].map(|register| call.get(register));
        let bytes = places.map(|place| call.byte(place));
        call.put(places[0], bytes[1]);
        call.put(places[1], bytes[0]);
        call.step(A0);
        call.step(A1);
        call.set(A2, call.get(A2) - 1);
    }
    if call.get(A2) == 0 {
        call.set(T8, 0);
    }
}
