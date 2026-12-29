//! What the BIOS remembers of the two memory card slots, for the program and for
//! its parts in Rust. The arrangement is Pipit's own; what is on a card is not.

/// The upper half of all these addresses.
const UPPER: u32 = 0x8000_0000;

/// Gives fields their places, 4 bytes for each word.
macro_rules! fields {
    ($at:expr => $end:ident;) => {
        pub(in crate::bios) const $end: u32 = $at;
    };
    ($at:expr => $end:ident; $(#[$note:meta])* $name:ident: $words:expr; $($rest:tt)*) => {
        $(#[$note])*
        pub(in crate::bios) const $name: u32 = $at;
        fields!($name + 4 * $words => $end; $($rest)*);
    };
}

/// Fields of a slot, from its start on.
pub(in crate::bios) mod slot {
    fields! { 0 => SIZE;
        /// As _card_status gives it (PSF-4212).
        STATUS: 1;
        /// How far the sector is: see `phase`.
        PHASE: 1;
        /// The first byte to send (PSF-3008, PSF-4219).
        ADDRESS: 1;
        COMMAND: 1;
        SECTOR: 1;
        /// Where in memory its 128 bytes are or go.
        BUFFER: 1;
        /// Whether a card whose flag says "changed" is accepted (PSF-4214).
        LENIENT: 1;
        /// The byte of the exchange that is on its way, and the same at the last
        /// vertical blank.
        NUMBER: 1;
        SEEN: 1;
        /// The exclusive OR so far (PSF-4004).
        SUM: 1;
        /// The flag byte (PSF-4006).
        FLAG: 1;
        OUTCOME: 1;
        /// Which classes hear of the end of the sector.
        TELLS: 1;

        /// Work of several sectors: which, how far, and how the last one ended, as
        /// an error number (PSF-1817).
        JOB: 1;
        STEP: 1;
        RESULT: 1;
        /// Whether the events for a whole operation come at its end.
        JOB_TELLS: 1;
        /// For a file's transfer: the open file, where in memory it goes on, the
        /// position in the file, what is left and what it was in all.
        FILE: 1;
        MEMORY: 1;
        AT: 1;
        LEFT: 1;
        TOTAL: 1;
        /// A bit for each directory frame that has still to be written.
        CHANGED: 1;

        /// Whether the directory below is that of the card, and the card's port.
        KNOWN: 1;
        PORT: 1;
        /// Counts how often another card may have come, for files opened before.
        CARDS_SEEN: 1;
        /// The broken sectors (PSF-4106).
        BROKEN: 20;
        SCRATCH: 128 / 4;
        /// Frames 0 to 15 of block 0 (PSF-4104).
        DIRECTORY: 16 * 128 / 4;
    }
}

/// How far a sector is.
pub(in crate::bios) mod phase {
    pub(in crate::bios) const NONE: u32 = 0;
    /// It waits for its picture frame (PSF-4205).
    pub(in crate::bios) const WAITS: u32 = 1;
    pub(in crate::bios) const ON_ITS_WAY: u32 = 2;
}

fields! { UPPER + super::ram::POOL_START + super::ram::POOL_SIZE => END;
    /// The controllers' buffers, and whether they are read (PSF-3201, PSF-3203).
    PAD_BUFFERS: 2;
    PADS_ON: 1;
    /// Where each read also stores PAD_dr's value, or [`NOWHERE`] (PSF-3208).
    PAD_VALUE_TO: 1;
    /// The buffers of the BIOS's own, `22h` bytes each (PSF-3205).
    OWN_BUFFERS: 2 * 9;

    /// Whether the card service runs, and InitCARD2's flag (PSF-4202).
    CARDS_ON: 1;
    CARDS_WITH_PADS: 1;
    /// The slot whose turn is next, 0 or 1 (PSF-4205).
    TURN: 1;
    /// The address of the slot with a sector on its way, or 0.
    ON_THE_LINE: 1;
    /// Whether _new_card was called (PSF-4214), _card_auto's flag (PSF-4216) and
    /// set_card_find_mode's (PSF-4217).
    NEW_CARD: 1;
    AUTO_FORMAT: 1;
    FIND_MODE: 1;
    /// The slot of the operation that ended last, 0 or 1 (PSF-4223).
    LAST_SLOT: 1;
    /// Events still to deliver: class and spec, up to a class of 0.
    NEWS: 2 * MOST_NEWS + 1;

    /// The search of firstfile2: its device, port, the next frame and the pattern.
    SEARCH_DEVICE: 1;
    SEARCH_PORT: 1;
    SEARCH_NEXT: 1;
    SEARCH_PATTERN: SEARCH_ROOM / 4;

    SLOTS: 2 * slot::SIZE / 4;
}

/// The most events the end of one exchange leaves in [`NEWS`]. A sector a program
/// asked for gives at most three: one for the lower class, a second for an earlier
/// write that failed (PSF-4210), and one for the higher class. A sector of a job
/// tells no class itself (`begin` clears its bits), and the end of a job gives at
/// most two: the file's handle and the higher class (PSF-4207). One slot has one
/// exchange at a time, and the list is emptied before each end.
pub(in crate::bios) const MOST_NEWS: u32 = 3;

/// Bytes kept of a name or a pattern a program gives for a card file. A name on a
/// card has at most 20 characters (PSF-4104); with room for one more, a longer name
/// is still seen to be too long. That one and the ending zero make 22 bytes, and
/// two more fill the last word.
pub(in crate::bios) const SEARCH_ROOM: u32 = 24;
pub(in crate::bios) const NOWHERE: u32 = u32::MAX;
const _: () = assert!(END <= UPPER + super::ram::PROGRAMS);

/// An open file: the fields every device has (`files.rs`), then a card's.
pub(in crate::bios) mod file {
    fields! { 0 => SIZE;
        MODE: 1;
        DEVICE: 1;
        PORT: 1;
        POSITION: 1;
        LAST_ERROR: 1;
        /// The first directory frame, the size in bytes, and `CARDS_SEEN` then.
        FRAME: 1;
        LENGTH: 1;
        CARDS_SEEN: 1;
    }
}

/// What `parts::CARD_SERVICE` is asked for.
pub(in crate::bios) mod action {
    pub(in crate::bios) const OPEN: u32 = 0;
    pub(in crate::bios) const READ: u32 = 1;
    pub(in crate::bios) const WRITE: u32 = 2;
    pub(in crate::bios) const CLOSE: u32 = 3;
    pub(in crate::bios) const FORMAT: u32 = 4;
    pub(in crate::bios) const ERASE: u32 = 5;
    pub(in crate::bios) const UNDELETE: u32 = 6;
    pub(in crate::bios) const RENAME: u32 = 7;
    pub(in crate::bios) const FIRST: u32 = 8;
    pub(in crate::bios) const NEXT: u32 = 9;
    /// Reads the directory without waiting for it.
    pub(in crate::bios) const LOAD: u32 = 10;
}

/// What a sector's exchange is for. Reading and writing are the card's own numbers
/// (PSF-4001, PSF-4003).
pub(in crate::bios) mod command {
    pub(in crate::bios) const READ: u32 = 0x52;
    pub(in crate::bios) const WRITE: u32 = 0x57;
    /// Only the flag byte (PSF-4213).
    pub(in crate::bios) const ASK: u32 = 0;
    /// Writes the test frame, whatever the flag says (PSF-4214).
    pub(in crate::bios) const TEST: u32 = 1;
}

/// The classes that hear of a sector's end, as bits (PSF-4207, PSF-4208).
pub(in crate::bios) mod tells {
    pub(in crate::bios) const LOWER: u32 = 1;
    pub(in crate::bios) const HIGHER: u32 = 2;
}
/// The lower class, and what is taken back before a new operation (PSF-4208).
pub(in crate::bios) const LOWER_CLASS: u32 = 0xF000_0011;
pub(in crate::bios) const TAKEN_BACK: [u32; 4] = [0x0004, 0x0100, 0x2000, 0x8000];

/// The highest sector number _card_read and _card_write accept (PSF-4210).
pub(in crate::bios) const LAST_SECTOR: u32 = 0x400;

/// What `parts::CARD_BYTE` adds to the byte to send: that no `/ACK` follows it, or
/// that there is none to send because the exchange is over.
pub(in crate::bios) const LAST_BYTE: u32 = 1 << 8;
pub(in crate::bios) const NO_BYTE: u32 = 1 << 9;
