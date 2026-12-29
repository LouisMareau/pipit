//! Where the BIOS keeps its data in RAM. All of it is below the programs
//! (PSF-1017), and all of it is Pipit's own arrangement except what a comment
//! gives a fact number. Addresses are written as offsets from `80000000h`.

/// The upper half of every address here.
pub(super) const UPPER: u16 = 0x8000;

/// The lower half, as loads and stores take it.
pub(super) const fn lower(at: u32) -> i16 {
    assert!(at < 0x8000);
    at as i16
}

/// The whole address.
pub(super) const fn address(at: u32) -> u32 {
    (UPPER as u32) << 16 | at
}

/// The size of main memory in megabytes (PSF-1016).
pub(super) const MEGABYTES: u32 = 0x60;
/// Where the processor goes for an exception (IDT).
pub(super) const EXCEPTION: u32 = 0x80;
/// The addresses services are asked through (PSF-1101).
pub(super) const ASK_A: u32 = 0xA0;
pub(super) const ASK_B: u32 = 0xB0;
pub(super) const ASK_C: u32 = 0xC0;

/// Gives a run of data its places, each behind the one before.
macro_rules! places {
    ($from:expr => $end:ident; $($(#[$note:meta])* $name:ident: $words:expr;)*) => {
        places!(@ $from; $end; $($(#[$note])* $name: $words;)*);
    };
    (@ $at:expr; $end:ident; $(#[$note:meta])* $name:ident: $words:expr; $($rest:tt)*) => {
        $(#[$note])*
        pub(super) const $name: u32 = $at;
        places!(@ $name + 4 * $words; $end; $($rest)*);
    };
    (@ $at:expr; $end:ident;) => {
        const $end: u32 = $at;
    };
}

places! { 0x1000 => END;
    /// The tables of services, which a program can change (PSF-1105).
    TABLE_A: super::services::A_COUNT;
    TABLE_B: super::services::B_COUNT;
    TABLE_C: super::services::C_COUNT;

    /// The current thread's block.
    CURRENT: 1;
    /// The blocks of all threads and their number (PSF-1004).
    THREADS: 1;
    THREAD_COUNT: 1;
    /// All events and their number (PSF-1005).
    EVENTS: 1;
    EVENT_COUNT: 1;
    /// The stack top of the settings (PSF-1006).
    STACK_TOP: 1;

    /// The first element of each of the four chains (PSF-2101).
    CHAINS: 4;
    /// The BIOS's own elements, in the layout of PSF-2103.
    OF_SYSTEM_CALLS: 4;
    OF_TIMERS: 4 * 4;
    OF_THE_REST: 4;
    OF_THE_CARDS: 4;
    OF_THE_PADS: 4;
    /// Where the structure is that says what runs after the chains (PSF-2107).
    AFTER_CHAINS: 1;
    /// The BIOS's own such structure (PSF-2108).
    PLAIN_EXIT: 12;
    /// A bit for each interrupt the last handler acknowledges (PSF-2111).
    ACKNOWLEDGED: 1;
    /// For the three timers and the vertical blank, whether handling it ends the
    /// exception (PSF-2506).
    ENDS_AT_ONCE: 4;
    /// What ChangeClearPAD was given last: whether the controllers' handler
    /// acknowledges the vertical blank (PSF-2507).
    PADS_ACKNOWLEDGE: 1;

    /// Beginning and end of the program's heap and of the BIOS's own pool.
    HEAP: 2;
    POOL: 2;

    /// The number behind rand (PSF-1501).
    RANDOM: 1;
    /// Where strtok goes on, and its copy of the string (PSF-1312).
    TOKEN: 1;
    TOKENS: TOKEN_WORDS;

    /// How far putchar has come in its line, for tabs (PSF-1701).
    COLUMN: 1;
    /// The error of the last file call that failed (PSF-1816).
    ERROR: 1;
    /// The installed devices, 0 for a free place.
    DEVICES: DEVICE_COUNT;
    /// The open files. See `card_ram::file`.
    HANDLES: super::card_ram::file::SIZE / 4 * HANDLE_COUNT;
    /// While a device is at work, where the registers are to go on with if it gives
    /// up, as setjmp keeps them; otherwise 0 (PSF-1507).
    GIVES_UP_TO: 1;

    /// Header fields of the program that was started (PSF-1851).
    HEADER: 15;
}

/// 256 bytes (PSF-1312).
pub(super) const TOKEN_WORDS: u32 = 0x100 / 4;
/// Places for installed devices. No fact gives their number; it has been asked of
/// the describer. Until it is known: 8, more than the three devices that
/// InstallDevices puts in (PSF-1966), so that a full list does not come up there.
pub(super) const DEVICE_COUNT: u32 = 8;
/// PSF-1801.
pub(super) const HANDLE_COUNT: u32 = 16;

/// The stack of the handlers, `1000h` bytes (PSF-2109), and its top.
pub(super) const HANDLER_STACK: u32 = 0x2000;
pub(super) const HANDLER_STACK_SIZE: u32 = 0x1000;
pub(super) const HANDLER_STACK_TOP: u32 = HANDLER_STACK + HANDLER_STACK_SIZE;
const _: () = assert!(END <= HANDLER_STACK);
/// The stack pointer a handler starts with: below the top by the room a caller
/// leaves for four arguments, `10h` bytes (PSF-1102), since handlers call services.
pub(super) const HANDLER_STACK_START: u32 = HANDLER_STACK_TOP - 0x10;

/// The pool behind B 00h, from which the events and threads come too.
/// Own choice: PSF-1607 leaves its size unknown; 24 KB.
pub(super) const POOL_START: u32 = HANDLER_STACK_TOP;
pub(super) const POOL_SIZE: u32 = 0x6000;

/// Where programs begin (PSF-1017). Between the pool and here is what
/// `card_ram.rs` places.
pub(super) const PROGRAMS: u32 = 0x1_0000;
const _: () = assert!(POOL_START + POOL_SIZE <= PROGRAMS);

/// The status register the first program is started with: interrupts on, the
/// controller's line let through, coprocessor 2 on.
/// Own choice: PSF-1014 leaves unknown whether interrupts are on; on, as LoadExec
/// has them (PSF-1854). Coprocessor 2 as in Pipit's `exe.rs`.
pub(super) const START_STATUS: u32 = 0x4000_0401;
/// The same inside an exception, two bits up (IDT), as thread blocks hold it.
pub(super) const START_STATUS_KEPT: u32 = 0x4000_0404;
