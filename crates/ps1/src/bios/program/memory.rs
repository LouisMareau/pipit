//! The program's heap, the BIOS's own pool, and the settings for events, threads,
//! stack and memory size. The blocks of a heap are looked after in Rust
//! (`parts/heap.rs`).

use super::super::asm::{reg::*, Assembler};
use super::super::parts;
use super::ram::{self, *};
use super::threads::block;
use super::{events, STATUS};

/// The settings without a start-up file (PSF-1004, PSF-1005, PSF-1018).
pub(super) const DEFAULT_EVENTS: u32 = 0x10;
pub(super) const DEFAULT_THREADS: u32 = 4;
pub(super) const DEFAULT_STACK: u32 = 0x801F_FF00;

/// More events or threads than this do not fit into the pool in any case. With
/// fewer the sum below cannot overflow.
const TOO_MANY_EVENTS: u32 = 0x800;
const TOO_MANY_THREADS: u32 = 0x100;

pub(super) fn write(a: &mut Assembler) {
    heaps(a);
    settings(a);
}

fn heaps(a: &mut Assembler) {
    a.service("allocate", parts::ALLOCATE);

    // A 33h (PSF-1602).
    a.label("malloc");
    a.mov(A1, A0);
    a.li(A0, ram::address(HEAP));
    a.go("allocate");

    // B 00h. Own choice: PSF-1607 leaves its failure unknown; 0, like malloc.
    a.label("alloc_kernel_memory");
    a.mov(A1, A0);
    a.li(A0, ram::address(POOL));
    a.go("allocate");

    // A 34h and B 01h (PSF-1603, PSF-1607).
    a.label("free_kernel_memory");
    a.service("free", parts::RELEASE);

    // A 37h (PSF-1604).
    let frame = a.enter("calloc", &[S0, S1], 0);
    a.multu(A0, A1);
    a.mflo(S0);
    a.mov(A0, S0);
    a.call("malloc");
    a.if_zero(V0, "nothing to clear");
    a.mov(S1, V0);
    a.mov(A0, V0);
    a.mov(A1, S0);
    a.call("bzero");
    a.mov(V0, S1);
    a.label("nothing to clear");
    a.leave(&frame);

    // A 38h (PSF-1605, PSF-1606: the new size is copied, whatever the old was).
    let frame = a.enter("realloc", &[S0, S1, S2], 0);
    a.mov(S0, A0);
    a.mov(S1, A1);
    a.if_zero(A0, "only a new block");
    a.if_zero(A1, "only free the block");
    a.mov(A0, A1);
    a.call("malloc");
    a.if_zero(V0, "reallocated");
    a.mov(S2, V0);
    a.mov(A0, V0);
    a.mov(A1, S0);
    a.mov(A2, S1);
    a.call("memcpy");
    a.mov(A0, S0);
    a.call("free");
    a.mov(V0, S2);
    a.label("reallocated");
    a.leave(&frame);
    a.label("only a new block");
    a.mov(A0, A1);
    a.call("malloc");
    a.leave(&frame);
    a.label("only free the block");
    a.call("free");
    a.mov(V0, ZERO);
    a.leave(&frame);

    // C 08h (PSF-1964). Own choice: the result is unknown; 0. The threads and events
    // stay where they are.
    a.label("SysInitMemory");
    a.mov(A2, A1);
    a.mov(A1, A0);
    a.li(A0, ram::address(POOL));
    a.go("new heap");

    // A 39h (PSF-1601). Own choice: PSF-1612 leaves the result unknown; 0.
    a.label("InitHeap");
    a.mov(A2, A1);
    a.mov(A1, A0);
    a.li(A0, ram::address(HEAP));
    // Makes the `A2` bytes at `A1` the heap whose words are at `A0`: one free
    // block, or none if there is no room for a block's word.
    a.label("new heap");
    a.addu(T1, A1, A2);
    a.addiu(T0, A1, 3);
    a.li(T2, !3);
    a.and(T0, T0, T2);
    a.and(T1, T1, T2);
    a.sltu(T2, T0, T1);
    a.unless_zero(T2, "room for a heap");
    a.mov(T0, ZERO);
    a.mov(T1, ZERO);
    a.label("room for a heap");
    a.sw(T0, 0, A0);
    a.sw(T1, 4, A0);
    a.if_zero(T0, "heap made");
    a.subu(T1, T1, T0);
    a.addiu(T1, T1, -4);
    a.sw(T1, 0, T0);
    a.label("heap made");
    a.ret_with(0);
}

fn settings(a: &mut Assembler) {
    // A 9Ch (PSF-1608). Own choice: PSF-1611 leaves unknown what happens with
    // numbers there is no room for; nothing changes, and the request goes to the log.
    a.label("SetConf");
    a.sltiu(T0, A0, TOO_MANY_EVENTS as i16);
    a.if_zero(T0, "no such settings");
    a.addiu(T0, A1, -1);
    a.sltiu(T0, T0, TOO_MANY_THREADS as i16 - 1);
    a.if_zero(T0, "no such settings");
    a.li(T0, events::SIZE);
    a.multu(A0, T0);
    a.mflo(T2);
    // Two instructions between reading a product and the next (IDT, "MFLO").
    a.li(T0, block::SIZE);
    a.nop();
    a.multu(A1, T0);
    a.mflo(T3);
    // Each block has a word in front of it.
    a.addu(T2, T2, T3);
    a.li(T0, POOL_SIZE - 2 * 4 + 1);
    a.sltu(T0, T2, T0);
    a.if_zero(T0, "no such settings");

    // The numbers of events and threads and the stack top are in `A0` to `A2`.
    let frame = a.enter("set up", &[S0, S1, S2], 0);
    // No interrupt may find it half done.
    a.mfc0(S2, STATUS);
    a.nop();
    a.srl(T0, S2, 1);
    a.sll(T0, T0, 1);
    a.mtc0(T0, STATUS);
    a.mov(S0, A0);
    a.mov(S1, A1);
    a.set_var(A0, EVENT_COUNT);
    a.set_var(A1, THREAD_COUNT);
    a.set_var(A2, STACK_TOP);

    a.li(A0, ram::address(POOL));
    a.li(A1, ram::address(POOL_START));
    a.li(A2, POOL_SIZE);
    a.call("new heap");
    for (count, size, place) in [(S0, events::SIZE, EVENTS), (S1, block::SIZE, THREADS)] {
        a.li(T0, size);
        a.multu(count, T0);
        a.mflo(count);
        a.mov(A0, count);
        a.call("alloc_kernel_memory");
        a.set_var(V0, place);
        a.mov(A0, V0);
        a.addu(A1, V0, count);
        a.call("clear words");
    }

    // The thread that runs is the first of the new ones, and the others are free.
    // Own choice: PSF-2402 leaves unknown what status register a place has that was
    // never used; the first program's.
    a.var(T0, THREADS);
    a.addu(T1, T0, S1);
    a.li(T2, 1);
    a.sw(T2, block::USED, T0);
    a.set_var(T0, CURRENT);
    a.li(T2, START_STATUS_KEPT);
    a.label("next new thread");
    a.sw(T2, block::STATUS, T0);
    a.addiu(T0, T0, block::SIZE as i16);
    a.bne(T0, T1, "next new thread");
    a.nop();

    // Nobody's handlers but the BIOS's own (PSF-2102).
    // Own choice: the facts leave the order inside one chain unknown, beyond that a
    // game's element goes in front (PSF-2103); in chain 1 the card's handler is put
    // in last, so it is ahead of the timers and the blank.
    a.li(A0, ram::address(CHAINS));
    a.li(A1, ram::address(CHAINS) + 4 * 4);
    a.call("clear words");
    for (chain, name) in [
        (0, "EnqueueSyscallHandler"),
        (1, "EnqueueTimerAndVblankIrqs"),
        (1, "enqueue the card"),
        (2, "enqueue the controllers"),
        (3, "InitDefInt"),
    ] {
        a.li(A0, chain);
        a.call(name);
    }
    a.call("open the disc's events");
    a.mtc0(S2, STATUS);
    a.leave(&frame);

    a.label("no such settings");
    a.go("not built, A");

    // A 9Dh (PSF-1609).
    a.label("GetConf");
    for (register, place) in [(A0, EVENT_COUNT), (A1, THREAD_COUNT), (A2, STACK_TOP)] {
        a.var(T0, place);
        a.sw(T0, 0, register);
    }
    a.ret();

    // A 9Fh (PSF-1610). PSF-1610 names only the sizes 2 and 8; what another size
    // does is not in the facts and has been asked of the describer. Until it is
    // known: another size changes nothing, the plainest harmless thing.
    a.label("SetMem");
    a.li(T0, 2);
    a.beq(A0, T0, "a size there is");
    a.li(T0, 8);
    a.bne(A0, T0, "size set");
    a.nop();
    a.label("a size there is");
    a.set_var(A0, MEGABYTES);
    a.label("size set");
    a.ret();
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;

    const HEAP_AT: u32 = 0x8010_0000;

    /// PSF-1601, PSF-1602, PSF-1603.
    #[test]
    fn blocks_come_from_the_heap_and_go_back() {
        let init = |at, size| ask(0xA0, 0x39, &[at, size]);
        let malloc = |size| ask(0xA0, 0x33, &[size]);
        let free = |block| ask(0xA0, 0x34, &[block]);
        let first = HEAP_AT + 4;
        let (results, _) = results(&[
            malloc(4),
            init(HEAP_AT, 0x100),
            malloc(5),
            malloc(8),
            malloc(0x100),
            free(first),
            malloc(8),
            // The two become one again.
            free(first),
            free(first + 12),
            malloc(0xF8),
            malloc(4),
            // Everything is free again, now in another mirror.
            init(HEAP_AT & 0x1FFF_FFFF, 0x100),
            malloc(1),
            malloc(u32::MAX),
        ]);
        let blocks = [0, 2, 3, 4, 6, 9, 10, 12, 13].map(|i| results[i]);
        let expected = [0, first, first + 12, 0, first, first, 0, first & 0x1FFF_FFFF, 0];
        assert_eq!(blocks, expected);
    }

    /// PSF-1604, PSF-1605, PSF-1606.
    #[test]
    fn cleared_and_moved_blocks() {
        let first = HEAP_AT + 4;
        let (results, console) = results(&[
            ask(0xA0, 0x39, &[HEAP_AT, 0x1000]),
            ask(0xA0, 0x33, &[16]),
            ask(0xA0, 0x2B, &[first, 0x5A, 16]),
            ask(0xA0, 0x34, &[first]),
            ask(0xA0, 0x37, &[2, 3]),
            ask(0xA0, 0x2B, &[first, 0x77, 6]),
            ask(0xA0, 0x38, &[first, 12]),
            ask(0xA0, 0x38, &[0, 4]),
            ask(0xA0, 0x38, &[first + 12, 0]),
            ask(0xA0, 0x38, &[first, 0x2000]),
            ask(0xA0, 0x37, &[0x1000, 0x10]),
        ]);
        assert_eq!([4, 6, 9, 10].map(|i| results[i]), [first, first + 12, 0, 0]);
        assert_eq!(results[7], first, "the freed one");
        // Six bytes were asked for and cleared, not the two behind them.
        let moved = bytes(&console, first + 12, 8);
        assert_eq!(moved, [0x77, 0x77, 0x77, 0x77, 0x77, 0x77, 0x5A, 0x5A]);
    }

    /// PSF-1964, PSF-1607: another pool. That it and InitHeap (PSF-1612) give 0 is a
    /// choice.
    #[test]
    fn the_pool_can_be_put_elsewhere() {
        let (results, _) = results(&[
            ask(0xC0, 0x08, &[KEPT + 0x1000, 0x100]),
            ask(0xB0, 0x00, &[0x20]),
            ask(0xB0, 0x00, &[0x200]),
            ask(0xA0, 0x39, &[KEPT + 0x2000, 0x100]),
            // Events are still where they were.
            ask(0xB0, 0x08, &[1, 2, 0x2000, 0]),
        ]);
        assert!((KEPT + 0x1000..KEPT + 0x1100).contains(&results[1]), "{results:X?}");
        assert_eq!([results[0], results[2], results[3], results[4]], [0, 0, 0, 0xF100_0005]);
    }

    /// PSF-1607. That it gives 0 when it fails is a choice.
    #[test]
    fn the_pool_is_ready() {
        let (results, _) = results(&[
            ask(0xB0, 0x00, &[0x20]),
            ask(0xB0, 0x00, &[0x20]),
            ask(0xB0, 0x00, &[0x10_0000]),
        ]);
        assert!(results[0] > 0x8000_0000 && results[0] < ram::address(PROGRAMS));
        assert_eq!(results[1], results[0] + 0x24);
        assert_eq!(results[2], 0);
        let (freed, _) = super::super::testing::results(&[
            ask(0xB0, 0x00, &[0x20]),
            ask(0xB0, 0x01, &[results[0]]),
            ask(0xB0, 0x00, &[0x20]),
        ]);
        assert_eq!(freed[2], results[0]);
    }

    /// PSF-1004 to PSF-1006, PSF-1018, PSF-1608, PSF-1609.
    #[test]
    fn settings_are_given_and_changed() {
        let get = ask(0xA0, 0x9D, &[KEPT + 0x100, KEPT + 0x104, KEPT + 0x108]);
        let at = |console: &_| [0, 4, 8].map(|i| word(console, KEPT + 0x100 + i));
        let (_, console) = results(std::slice::from_ref(&get));
        assert_eq!(at(&console), [0x10, 4, DEFAULT_STACK]);

        let open = ask(0xB0, 0x08, &[1, 2, 0x2000, 0]);
        let thread = ask(0xB0, 0x0E, &[LOAD, KEPT, 0]);
        let element = put_words(&[0; 4]);
        let (results, console) = results(&[
            open.clone(),
            thread.clone(),
            ask(0xB0, 0x00, &[0x20]),
            ask(0xC0, 0x02, &[2, element]),
            ask(0xA0, 0x9C, &[7, 2, 0x801F_0000]),
            get,
            // Five of the seven are the disc's.
            open.clone(),
            open.clone(),
            open,
            thread.clone(),
            thread,
        ]);
        assert_eq!(at(&console), [7, 2, 0x801F_0000]);
        let opened = [0xF100_0005, 0xF100_0006, u32::MAX, 0xFF00_0001, u32::MAX];
        assert_eq!(results[6..], opened);
        let first = word(&console, ram::address(CHAINS + 8));
        assert_eq!(first, ram::address(OF_THE_PADS), "the program's handler is gone");
    }

    /// PSF-1608, PSF-1611. PSF-1611 leaves unknown what SetConf does with numbers
    /// there is no room for, so this checks a choice, not a fact.
    #[test]
    fn settings_there_is_no_room_for() {
        let (_, console) = results(&[
            ask(0xA0, 0x9C, &[0x10, 0, 0]),
            ask(0xA0, 0x9C, &[0x7FF, 4, 0]),
            ask(0xA0, 0x9C, &[u32::MAX, 4, 0]),
            ask(0xA0, 0x9D, &[KEPT + 0x100, KEPT + 0x104, KEPT + 0x108]),
        ]);
        assert_eq!(word(&console, KEPT + 0x100), 0x10);
        assert_eq!(console.unknown_requests().list()[0].times, 3);
    }

    /// PSF-1016, PSF-1610, PSF-1940.
    #[test]
    fn the_memory_size() {
        for (asked_for, megabytes) in [(8, 8), (2, 2), (4, 2)] {
            let (results, console) =
                results(&[ask(0xA0, 0x9F, &[asked_for]), ask(0xA0, 0xB4, &[5])]);
            assert_eq!(word(&console, 0x60), megabytes);
            assert_eq!(results[1], megabytes * 1024);
        }
    }
}
