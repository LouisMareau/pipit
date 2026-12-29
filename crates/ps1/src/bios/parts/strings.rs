//! Strings, which end with a zero byte.

use super::super::asm::reg::*;
use super::super::program::TOKEN_ROOM;
use super::Call;

/// The difference of two bytes as strcmp gives it. The bytes themselves are taken
/// without a sign.
fn difference(first: u8, second: u8) -> u32 {
    u32::from(first).wrapping_sub(u32::from(second))
}

/// The result when one or both strings are at address 0, for the services that do
/// nothing then.
fn nowhere(call: &Call) -> bool {
    call.get(A0) == 0 || call.get(A1) == 0
}

/// strlen of `A0` (PSF-1307).
pub(super) fn length(call: &mut Call) {
    if call.get(A0) == 0 {
        return call.end(0);
    }
    if call.begins() {
        call.set(T0, 0);
    }
    while call.goes_on() {
        let length = call.get(T0);
        if call.byte(call.get(A0).wrapping_add(length)) == 0 {
            return call.end(length);
        }
        call.set(T0, length + 1);
    }
}

/// Goes to the end of the string at `T0`. Returns whether it is there.
fn to_the_end(call: &mut Call) -> bool {
    while call.goes_on() {
        if call.byte(call.get(T0)) == 0 {
            return true;
        }
        call.step(T0);
    }
    false
}

/// Copies from `A1` to `T0` up to and with the zero, at most `limit` bytes. Of a
/// longer source the last byte copied becomes a zero if `closed`.
fn copy_up_to(call: &mut Call, limited: bool, closed: bool) {
    while call.goes_on() {
        if limited && call.get(A2) == 0 {
            return call.set(T8, 0);
        }
        let mut byte = call.byte(call.get(A1));
        if closed && call.get(A2) == 1 {
            byte = 0;
        }
        call.put(call.get(T0), byte);
        call.step(A1);
        call.step(T0);
        call.set(A2, call.get(A2).wrapping_sub(1));
        if byte == 0 {
            return call.set(T8, 0);
        }
    }
}

const COPYING: u32 = 2;

fn append_to(call: &mut Call, limited: bool) {
    if nowhere(call) {
        return call.end(0);
    }
    if call.begins() {
        call.set(V0, call.get(A0));
        call.set(T0, call.get(A0));
    }
    if call.get(T9) != COPYING {
        if !to_the_end(call) {
            return;
        }
        call.set(T9, COPYING);
    }
    copy_up_to(call, limited, limited);
}

/// strcat (PSF-1301).
pub(super) fn append(call: &mut Call) {
    append_to(call, false);
}

/// strncat. Own choice: PSF-1302 leaves unknown how many characters are copied at
/// most; the limit counts the bytes written, the zero among them.
pub(super) fn append_limited(call: &mut Call) {
    append_to(call, true);
}

fn compare_up_to(call: &mut Call, limited: bool) {
    match (call.get(A0), call.get(A1)) {
        (0, 0) => return call.end(0),
        (0, _) => return call.end(u32::MAX),
        (_, 0) => return call.end(1),
        _ => {}
    }
    while call.goes_on() {
        if limited && call.get(A2) == 0 {
            return call.end(0);
        }
        let [first, second] = [A0, A1].map(|register| call.byte(call.get(register)));
        if first != second || first == 0 {
            return call.end(difference(first, second));
        }
        call.step(A0);
        call.step(A1);
        call.set(A2, call.get(A2).wrapping_sub(1));
    }
}

/// strcmp (PSF-1303).
pub(super) fn compare(call: &mut Call) {
    compare_up_to(call, false);
}

/// strncmp (PSF-1304).
pub(super) fn compare_limited(call: &mut Call) {
    compare_up_to(call, true);
}

/// strcpy (PSF-1305).
pub(super) fn copy(call: &mut Call) {
    if nowhere(call) {
        return call.end(0);
    }
    if call.begins() {
        call.set(V0, call.get(A0));
        call.set(T0, call.get(A0));
    }
    copy_up_to(call, false, false);
}

/// strncpy (PSF-1306).
pub(super) fn copy_limited(call: &mut Call) {
    if nowhere(call) {
        return call.end(0);
    }
    if call.begins() {
        call.set(V0, call.get(A0));
    }
    while call.goes_on() {
        if call.get(A2) == 0 {
            return;
        }
        // The source stays at its zero, which so fills what is left.
        let byte = call.byte(call.get(A1));
        call.put(call.get(A0), byte);
        if byte != 0 {
            call.step(A1);
        }
        call.step(A0);
        call.set(A2, call.get(A2) - 1);
    }
}

/// strchr and index (PSF-1308).
pub(super) fn find_first(call: &mut Call) {
    if call.get(A0) == 0 {
        return call.end(0);
    }
    while call.goes_on() {
        let at = call.get(A0);
        let byte = call.byte(at);
        if byte == call.get(A1) as u8 {
            return call.end(at);
        }
        if byte == 0 {
            return call.end(0);
        }
        call.step(A0);
    }
}

/// strrchr and rindex (PSF-1309).
pub(super) fn find_last(call: &mut Call) {
    if call.get(A0) == 0 {
        return call.end(0);
    }
    if call.begins() {
        call.set(T0, 0);
    }
    while call.goes_on() {
        let at = call.get(A0);
        let byte = call.byte(at);
        if byte == call.get(A1) as u8 {
            call.set(T0, at);
        }
        if byte == 0 {
            return call.end(call.get(T0));
        }
        call.step(A0);
    }
}

/// Whether `byte` is in the list at `list`.
fn is_listed(call: &mut Call, byte: u8, list: u32) -> bool {
    let mut at = list;
    loop {
        let listed = call.byte(at);
        if listed == 0 || call.failed {
            return false;
        }
        if listed == byte {
            return true;
        }
        at = at.wrapping_add(1);
    }
}

/// strpbrk, with its fault (PSF-1310).
pub(super) fn find_listed(call: &mut Call) {
    if nowhere(call) {
        return call.end(0);
    }
    if call.begins() {
        call.set(T0, call.get(A0));
    }
    while call.goes_on() {
        let at = call.get(T0);
        let byte = call.byte(at);
        if byte == 0 {
            // No match: the string itself, or 0 for an empty one.
            let start = call.get(A0);
            return call.end(if at == start { 0 } else { start });
        }
        if is_listed(call, byte, call.get(A1)) {
            return call.end(at);
        }
        call.step(T0);
    }
}

/// The position of the first character that is in the list, or is not.
fn position(call: &mut Call, stops_at_listed: bool) {
    if nowhere(call) {
        return call.end(0);
    }
    if call.begins() {
        call.set(T0, 0);
    }
    while call.goes_on() {
        let position = call.get(T0);
        let byte = call.byte(call.get(A0).wrapping_add(position));
        if byte == 0 || is_listed(call, byte, call.get(A1)) == stops_at_listed {
            return call.end(position);
        }
        call.set(T0, position + 1);
    }
}

/// strspn. Own choice: PSF-1311 leaves unknown which way round this and strcspn
/// are; as the fact's source describes them.
pub(super) fn until_listed(call: &mut Call) {
    position(call, true);
}

/// strcspn. Own choice: see [`until_listed`].
pub(super) fn while_listed(call: &mut Call) {
    position(call, false);
}

/// Whether the list has two characters that differ, with which strtok fails to
/// skip separators (PSF-1313).
fn is_mixed(call: &mut Call, list: u32) -> bool {
    let first = call.byte(list);
    let mut at = list;
    loop {
        let byte = call.byte(at);
        if byte == 0 || call.failed {
            return false;
        }
        if byte != first {
            return true;
        }
        at = at.wrapping_add(1);
    }
}

/// strtok: a string or 0 in `A0`, the separators in `A1`, and in `A2` the BIOS's
/// word for the place to go on at, with the copy behind it (PSF-1312, PSF-1313).
/// `T0` is the place in the copy, `T1` where the piece begins.
pub(super) fn next_token(call: &mut Call) {
    const CUTTING: u32 = 2;
    const SKIPPING: u32 = 3;
    let (place, copy) = (call.get(A2), call.get(A2) + 4);
    if call.begins() {
        call.set(T0, copy);
        if call.get(A0) == 0 {
            let at = call.word(place);
            call.set(T0, at);
            call.set(T9, CUTTING);
        }
        call.set(T1, call.get(T0));
    }
    if call.get(T9) == 1 {
        // Own choice: PSF-1312 leaves unknown what a longer string does beyond
        // damaging BIOS data; here it is cut off.
        while call.goes_on() {
            let at = call.get(T0);
            let last = at == copy + TOKEN_ROOM - 1;
            let byte = if last { 0 } else { call.byte(call.get(A0)) };
            call.put(at, byte);
            call.step(A0);
            call.step(T0);
            if byte == 0 {
                call.set(T0, copy);
                call.set(T9, CUTTING);
                break;
            }
        }
    }
    while call.get(T9) == CUTTING && call.goes_on() {
        let at = call.get(T0);
        // Before the first string there is no place to go on at.
        let byte = if at == 0 { 0 } else { call.byte(at) };
        if byte == 0 {
            call.put_word(place, at);
            let piece = call.get(T1);
            return call.end(if at == piece { 0 } else { piece });
        }
        call.step(T0);
        if is_listed(call, byte, call.get(A1)) {
            call.put(at, 0);
            call.set(T9, SKIPPING);
            if is_mixed(call, call.get(A1)) {
                call.put_word(place, at + 1);
                return call.end(call.get(T1));
            }
        }
    }
    while call.get(T9) == SKIPPING && call.goes_on() {
        let at = call.get(T0);
        let byte = call.byte(at);
        if byte == 0 || !is_listed(call, byte, call.get(A1)) {
            call.put_word(place, at);
            return call.end(call.get(T1));
        }
        call.step(T0);
    }
}

/// strstr, with its fault: `T0` is how much of the part has been found, and after
/// a failed match the search goes on where it is, not behind the match's first
/// character (PSF-1314).
pub(super) fn find_part(call: &mut Call) {
    if nowhere(call) {
        return call.end(0);
    }
    if call.begins() {
        call.set(T0, 0);
    }
    while call.goes_on() {
        let (at, found) = (call.get(A0), call.get(T0));
        let wanted = call.byte(call.get(A1).wrapping_add(found));
        if wanted == 0 {
            return call.end(at.wrapping_sub(found));
        }
        let byte = call.byte(at);
        if byte == wanted {
            call.step(T0);
            call.step(A0);
        } else if byte == 0 {
            return call.end(0);
        } else {
            // The character that did not fit may still begin a match.
            call.set(T0, 0);
            if found == 0 {
                call.step(A0);
            }
        }
    }
}
