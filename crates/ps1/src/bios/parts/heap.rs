//! A heap: blocks one behind the other, each with a word in front that holds its
//! size, a multiple of 4, and in bit 0 whether it is in use. A heap is two words of
//! the BIOS: where its first block begins and where the last one ends. The layout
//! is Pipit's own; the facts say only what comes out (PSF-1602, PSF-1603).

use super::super::asm::reg::*;
use super::Call;

const USED: u32 = 1;
const WORD: u32 = 4;
/// Cycles for each block looked at. **A choice.**
const LOOK: u64 = 30;

/// Finds a block of `A1` bytes in the heap whose words are at `A0`. The first that
/// is large enough is taken, and free ones behind each other become one on the
/// way. `T0` is the block looked at.
pub(super) fn allocate(call: &mut Call) {
    let heap = call.get(A0);
    let (start, end) = (call.word(heap), call.word(heap + WORD));
    let Some(size) = call.get(A1).checked_next_multiple_of(WORD) else {
        return call.end(0);
    };
    if call.begins() {
        call.set(T0, start);
    }
    while call.goes_on() {
        call.cycles += LOOK;
        let at = call.get(T0);
        // Without a heap both are 0. A size a program has written over must not
        // lead outside.
        if at < start || at >= end {
            return call.end(0);
        }
        let head = call.word(at);
        let room = head & !(WORD - 1);
        let Some(next) = (at + WORD).checked_add(room).filter(|&next| next <= end) else {
            return call.end(0);
        };
        if head & USED != 0 {
            call.set(T0, next);
            continue;
        }
        if next < end {
            let behind = call.word(next);
            if behind & USED == 0 {
                // Looked at again, as one.
                call.put_word(at, room.wrapping_add(WORD).wrapping_add(behind));
                continue;
            }
        }
        if room < size {
            call.set(T0, next);
            continue;
        }
        // What is left becomes a block if there is room for its word.
        let taken = if room - size >= WORD {
            call.put_word(at + WORD + size, room - size - WORD);
            size
        } else {
            room
        };
        call.put_word(at, taken | USED);
        return call.end(at + WORD);
    }
}

/// Gives back the block at `A0`. Nothing is checked (PSF-1603), but that nothing is
/// done for 0.
pub(super) fn release(call: &mut Call) {
    call.cycles = LOOK;
    if let Some(at) = call.get(A0).checked_sub(WORD) {
        let head = call.word(at);
        call.put_word(at, head & !USED);
    }
}
