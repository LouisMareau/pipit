//! File services on any device. There are two so far, the terminal without a line
//! (`text.rs`) and the memory card (`cards.rs`); the disc brings its own. A name
//! without an installed device fails as PSF-1817 says.

use super::super::asm::{reg::*, Assembler};
use super::super::parts;
use super::card_ram::{file, SEARCH_DEVICE};
use super::exceptions::JUMP_REGISTERS;
use super::ram::{self, *};

/// An open file, or a free place if its mode is 0, with which no file can be opened
/// (PSF-1802).
const MODE: i16 = file::MODE as i16;
pub(super) const DEVICE: i16 = file::DEVICE as i16;
pub(super) const PORT: i16 = file::PORT as i16;
const POSITION: i16 = file::POSITION as i16;
const LAST_ERROR: i16 = file::LAST_ERROR as i16;
const SIZE: u32 = file::SIZE;

/// A device: the addresses of its names and of its routines. Each routine gets the
/// open file in `A0`. `OPEN` gets the rest of the name in `A1` and the mode in
/// `A2`, the others what the program gave behind the handle. From `FORMAT` on they
/// get the port in `A0` instead and the rest of the name in `A1`, `RENAME` also the
/// rest of the new name in `A2`, and `FIRST` and `NEXT` the entry buffer there. The
/// result is -1 for a failure, after a jump to "file error".
pub(super) mod device {
    pub const NAME: i16 = 0;
    pub const LONG_NAME: i16 = 4;
    pub const OPEN: i16 = 8;
    pub const READ: i16 = 0xC;
    pub const WRITE: i16 = 0x10;
    pub const COMMAND: i16 = 0x14;
    pub const CLOSE: i16 = 0x18;
    pub const FORMAT: i16 = 0x1C;
    pub const ERASE: i16 = 0x20;
    pub const UNDELETE: i16 = 0x24;
    pub const RENAME: i16 = 0x28;
    pub const FIRST: i16 = 0x2C;
    pub const NEXT: i16 = 0x30;
}

/// Error numbers (PSF-1817).
pub(super) const BAD_PORT: u32 = 0x06;
const BAD_HANDLE: u32 = 0x09;
const GENERAL: u32 = 0x10;
const TWO_DEVICES: u32 = 0x12;
const NO_DEVICE: u32 = 0x13;
pub(super) const BAD_USE: u32 = 0x16;
const NO_HANDLE: u32 = 0x18;

const FAILED: u32 = 0xFFFF_FFFF;

pub(super) fn write(a: &mut Assembler) {
    a.service("find device", parts::FIND_DEVICE);
    a.service("find device by name", parts::NAME_DEVICE);
    helpers(a);
    with_handles(a);
    by_name(a);
    devices(a);
}

fn helpers(a: &mut Assembler) {
    // Notes the error in `A0` and gives back -1.
    a.label("file error");
    a.set_var(A0, ERROR);
    a.ret_with(FAILED);

    // The file of the handle in `A0`: its place in `V1`, and its mode in `V0` or 0.
    a.label("file of a handle");
    a.sltiu(V0, A0, HANDLE_COUNT as i16);
    a.if_zero(V0, "no such file");
    const _: () = assert!(SIZE == 1 << 5);
    a.sll(V1, A0, 5);
    a.li(T0, ram::address(HANDLES));
    a.addu(V1, V1, T0);
    a.lw(V0, MODE, V1);
    a.label("no such file");
    a.ret();

    // The first free handle in `V0`, or -1, and its place in `V1` (PSF-1801).
    a.label("free handle");
    a.li(V0, 0);
    a.li(V1, ram::address(HANDLES));
    a.label("look for a free handle");
    a.get(T0, MODE, V1);
    a.if_zero(T0, "free handle found");
    a.addiu(V0, V0, 1);
    a.slti(T0, V0, HANDLE_COUNT as i16);
    a.bne(T0, ZERO, "look for a free handle");
    a.addiu(V1, V1, SIZE as i16);
    a.li(V0, FAILED);
    a.label("free handle found");
    a.ret();

    // Calls the device's routine in `T0`. If the device gives up (PSF-1507) the
    // call fails with the general error. The place to go on at is on the stack, as
    // a device may write text, for which another device works meanwhile.
    const PLACE: i16 = 0x10;
    const PLACE_BEFORE: i16 = PLACE + 4 * JUMP_REGISTERS.len() as i16;
    let frame = a.enter("let the device work", &[], PLACE_BEFORE + 4 - PLACE);
    a.la(T1, "device gave up");
    a.sw(T1, PLACE, SP);
    for (i, register) in JUMP_REGISTERS.into_iter().enumerate().skip(1) {
        a.sw(register, PLACE + 4 * i as i16, SP);
    }
    a.var(T1, GIVES_UP_TO);
    a.sw(T1, PLACE_BEFORE, SP);
    a.addiu(T1, SP, PLACE);
    a.set_var(T1, GIVES_UP_TO);
    a.jalr(RA, T0);
    a.nop();
    a.label("device is done");
    a.get(T0, PLACE_BEFORE, SP);
    a.set_var(T0, GIVES_UP_TO);
    a.leave(&frame);
    a.label("device gave up");
    a.li(A0, GENERAL);
    a.call("file error");
    a.go("device is done");

    // A B2h (PSF-1507). Own choice: PSF-1509 leaves unknown what it does while no
    // device is at work; nothing. Above, a service cut short fails, which is unknown
    // as well.
    a.label("_ioabort_raw");
    a.var(T0, GIVES_UP_TO);
    a.if_zero(T0, "nothing");
    a.mov(A1, A0);
    a.j("longjmp");
    a.mov(A0, T0);
}

fn with_handles(a: &mut Assembler) {
    // A 02h, 03h and 05h, and the same in table B (PSF-1804, PSF-1805, PSF-1815).
    for (name, routine) in
        [("read", device::READ), ("write", device::WRITE), ("ioctl", device::COMMAND)]
    {
        let done = format!("{name}, done");
        let frame = a.enter(name, &[S0], 0);
        a.call("file of a handle");
        a.if_zero(V0, &format!("{name}, no file"));
        a.mov(S0, V1);
        a.mov(A0, V1);
        a.get(T0, DEVICE, V1);
        a.get(T0, routine, T0);
        a.call("let the device work");
        a.bgez(V0, &done);
        a.nop();
        a.var(T0, ERROR);
        a.sw(T0, LAST_ERROR, S0);
        a.label(&done);
        a.leave(&frame);
        a.label(&format!("{name}, no file"));
        a.li(A0, BAD_HANDLE);
        a.call("file error");
        a.leave(&frame);
    }

    // A 04h, B 36h (PSF-1806). The device may still be busy with the file.
    let frame = a.enter("close", &[S0, S1], 0);
    a.call("file of a handle");
    a.if_zero(V0, "nothing to close");
    a.mov(S0, A0);
    a.mov(S1, V1);
    a.mov(A0, V1);
    a.get(T0, DEVICE, V1);
    a.get(T0, device::CLOSE, T0);
    a.call("let the device work");
    a.sw(ZERO, MODE, S1);
    a.mov(V0, S0);
    a.leave(&frame);
    a.label("nothing to close");
    a.li(A0, BAD_HANDLE);
    a.call("file error");
    a.leave(&frame);

    // A 01h, B 33h. Own choice: PSF-1803 leaves the result unknown and says that
    // counting from the end is wrong, but not how; 0, and the position stays.
    let frame = a.enter("lseek", &[], 0);
    a.call("file of a handle");
    a.if_zero(V0, "nothing to move in");
    a.sltiu(T0, A2, 3);
    a.if_zero(T0, "no such kind");
    a.li(T0, 2);
    a.beq(A2, T0, "moved");
    a.get(T0, POSITION, V1);
    a.if_zero(A2, "from the start");
    a.addu(A1, A1, T0);
    a.label("from the start");
    a.sw(A1, POSITION, V1);
    a.label("moved");
    a.mov(V0, ZERO);
    a.leave(&frame);
    a.label("no such kind");
    a.li(T0, BAD_USE);
    a.sw(T0, LAST_ERROR, V1);
    a.mov(A0, T0);
    a.call("file error");
    a.leave(&frame);
    a.label("nothing to move in");
    a.li(A0, BAD_HANDLE);
    a.call("file error");
    a.leave(&frame);

    // A 08h, B 3Ah (PSF-1807). The byte is on the stack meanwhile.
    let frame = a.enter("getc", &[], 8);
    a.addiu(A1, SP, 0x10);
    a.li(A2, 1);
    a.call("read");
    a.li(T0, 1);
    a.bne(V0, T0, "no byte read");
    a.nop();
    a.lb(V0, 0x10, SP);
    a.leave(&frame);
    a.label("no byte read");
    a.li(V0, FAILED);
    a.leave(&frame);

    // A 09h, B 3Bh (PSF-1808).
    let frame = a.enter("putc", &[], 8);
    a.sb(A0, 0x10, SP);
    a.mov(A0, A1);
    a.addiu(A1, SP, 0x10);
    a.li(A2, 1);
    a.call("write");
    a.leave(&frame);

    // A 07h, B 39h (PSF-1815): there is no serial terminal.
    a.label("isatty");
    a.ret_with(0);

    // B 54h and 55h (PSF-1816).
    a.label("_get_errno");
    a.var(V0, ERROR);
    a.ret();
    let frame = a.enter("_get_error", &[], 0);
    a.call("file of a handle");
    a.if_zero(V0, "no file to ask about");
    a.lw(V0, LAST_ERROR, V1);
    a.leave(&frame);
    a.label("no file to ask about");
    a.li(V0, FAILED);
    a.leave(&frame);
}

fn by_name(a: &mut Assembler) {
    // A 00h, B 32h (PSF-1712, PSF-1801, PSF-1802). `S0` is the mode, `S1` the
    // device, `S2` the port, `S3` the rest of the name and `S4` the handle.
    let frame = a.enter("open", &[S0, S1, S2, S3, S4], 0);
    a.mov(S0, A1);
    a.li(A1, ram::address(DEVICES));
    a.call("find device");
    a.if_zero(V0, "open, no device");
    a.mov(S1, V0);
    a.mov(S2, V1);
    a.mov(S3, A0);
    a.if_zero(S0, "open, no mode");
    a.call("free handle");
    a.bltz(V0, "open, no handle");
    a.mov(S4, V0);
    a.mov(A0, V1);
    a.sw(S1, DEVICE, A0);
    a.sw(S2, PORT, A0);
    a.sw(ZERO, POSITION, A0);
    a.sw(ZERO, LAST_ERROR, A0);
    a.mov(S2, A0);
    a.mov(A1, S3);
    a.mov(A2, S0);
    a.get(T0, device::OPEN, S1);
    a.call("let the device work");
    a.bltz(V0, "opened or not");
    a.nop();
    a.sw(S0, MODE, S2);
    a.mov(V0, S4);
    a.label("opened or not");
    a.leave(&frame);
    // Own choice: PSF-1802 says only that a mode of 0 does not work; it fails with
    // `10h`, the general error of PSF-1817, and nothing is opened.
    for (label, error) in
        [("open, no device", NO_DEVICE), ("open, no mode", GENERAL), ("open, no handle", NO_HANDLE)]
    {
        a.label(label);
        a.li(A0, error);
        a.call("file error");
        a.leave(&frame);
    }

    // B 40h (PSF-1809). With no device that has directories there is none to keep.
    let frame = a.enter("cd", &[], 0);
    a.li(A1, ram::address(DEVICES));
    a.call("find device");
    a.if_zero(V0, "not by this name");
    a.li(V0, 1);
    a.leave(&frame);

    // B 41h, 45h and 46h (PSF-1801, PSF-1814).
    for (name, routine) in
        [("format", device::FORMAT), ("erase", device::ERASE), ("undelete", device::UNDELETE)]
    {
        a.label(name);
        a.j("change a file by name");
        a.li(T0, routine as u32);
    }
    // The device's routine is at `T0` in its list. `S0` is the device, `S1` the
    // port, `S2` the rest of the name and `S3` that place.
    let frame = a.enter("change a file by name", &[S0, S1, S2, S3], 0);
    a.mov(S3, T0);
    a.li(A1, ram::address(DEVICES));
    a.call("find device");
    a.if_zero(V0, "change, no device");
    a.mov(S0, V0);
    a.mov(S1, V1);
    a.mov(S2, A0);
    a.call("free handle");
    a.bltz(V0, "change, no handle");
    a.nop();
    a.mov(A0, S1);
    a.mov(A1, S2);
    a.addu(T0, S0, S3);
    a.get(T0, 0, T0);
    a.call("let the device work");
    a.label("changed or not");
    // 1 or -1 becomes 1 or 0.
    a.slt(V0, ZERO, V0);
    a.leave(&frame);
    for (label, error) in [("change, no device", NO_DEVICE), ("change, no handle", NO_HANDLE)] {
        a.label(label);
        a.li(A0, error);
        a.call("file error");
        a.go("changed or not");
    }

    // B 44h (PSF-1801, PSF-1814, PSF-1817): both names on the same device and port.
    // `S0` is the first device, `S1` its port, `S2` the rest of the old name and
    // `S3` the new one.
    let frame = a.enter("rename", &[S0, S1, S2, S3], 0);
    a.mov(S3, A1);
    a.li(A1, ram::address(DEVICES));
    a.call("find device");
    a.if_zero(V0, "rename, no device");
    a.mov(S0, V0);
    a.mov(S1, V1);
    a.mov(S2, A0);
    a.mov(A0, S3);
    a.li(A1, ram::address(DEVICES));
    a.call("find device");
    a.if_zero(V0, "rename, no device");
    a.bne(V0, S0, "rename, two devices");
    a.nop();
    a.bne(V1, S1, "rename, two devices");
    a.mov(S3, A0);
    a.call("free handle");
    a.bltz(V0, "rename, no handle");
    a.nop();
    a.mov(A0, S1);
    a.mov(A1, S2);
    a.mov(A2, S3);
    a.get(T0, device::RENAME, S0);
    a.call("let the device work");
    a.label("renamed or not");
    a.slt(V0, ZERO, V0);
    a.leave(&frame);
    for (label, error) in [
        ("rename, no device", NO_DEVICE),
        ("rename, two devices", TWO_DEVICES),
        ("rename, no handle", NO_HANDLE),
    ] {
        a.label(label);
        a.li(A0, error);
        a.call("file error");
        a.go("renamed or not");
    }

    // B 59h. Own choice: PSF-1815 leaves the result unknown; 0.
    let frame = a.enter("testdevice", &[], 0);
    a.li(A1, ram::address(DEVICES));
    a.call("find device");
    a.if_zero(V0, "not by this name");
    a.mov(V0, ZERO);
    a.leave(&frame);

    // Both have nothing on the stack but the way back.
    a.label("not by this name");
    a.li(A0, NO_DEVICE);
    a.call("file error");
    a.mov(V0, ZERO);
    a.leave(&frame);

    // B 42h and 43h (PSF-1801, PSF-1810, PSF-1812, PSF-1816). They note no error, so
    // the last one is put back. `S0` keeps it, `S1` is the entry buffer.
    let frame = a.enter("firstfile2", &[S0, S1, S2, S3], 0);
    a.var(S0, ERROR);
    a.mov(S1, A1);
    a.li(T0, SEARCH_DEVICE);
    a.sw(ZERO, 0, T0);
    a.li(A1, ram::address(DEVICES));
    a.call("find device");
    a.if_zero(V0, "no file found");
    a.mov(S2, V0);
    a.mov(S3, V1);
    a.mov(A1, A0);
    a.call("free handle");
    a.bltz(V0, "no file found");
    a.li(T0, SEARCH_DEVICE);
    a.sw(S2, 0, T0);
    a.mov(A0, S3);
    a.mov(A2, S1);
    a.get(T0, device::FIRST, S2);
    a.call("let the device work");
    a.bne(V0, S1, "no file found");
    a.nop();
    a.set_var(S0, ERROR);
    a.leave(&frame);
    a.label("no file found");
    a.set_var(S0, ERROR);
    a.mov(V0, ZERO);
    a.leave(&frame);

    let frame = a.enter("nextfile", &[S0, S1], 0);
    a.var(S0, ERROR);
    a.mov(S1, A0);
    a.li(T0, SEARCH_DEVICE);
    a.get(T0, 0, T0);
    a.mov(V0, ZERO);
    a.if_zero(T0, "next file or not");
    a.li(A0, super::card_ram::SEARCH_PORT);
    a.get(A0, 0, A0);
    a.mov(A2, S1);
    a.get(T0, device::NEXT, T0);
    a.call("let the device work");
    a.beq(V0, S1, "next file or not");
    a.nop();
    a.mov(V0, ZERO);
    a.label("next file or not");
    a.set_var(S0, ERROR);
    a.leave(&frame);

    // For a device that has no files. Own choice: PSF-1818 leaves unknown what
    // format, erase, undelete and rename do there; they fail with `10h`, the general
    // error of PSF-1817. Open has its own routine per device (the terminal's is in
    // `text.rs`). Firstfile2 and nextfile come here too, but put the last error back
    // and give 0 (PSF-1816).
    a.label("no files there");
    a.j("file error");
    a.li(A0, GENERAL);
}

fn devices(a: &mut Assembler) {
    // Installs the device in `A0`. The list has `DEVICE_COUNT` places (PSF-1968).
    // Own choice: PSF-1968 leaves unknown what adding one to a full list does; the
    // device is not added, with no error.
    a.label("add device");
    a.li(T0, ram::address(DEVICES));
    a.li(T1, ram::address(DEVICES) + 4 * DEVICE_COUNT);
    a.label("look for a place");
    a.beq(T0, T1, "nothing");
    a.nop();
    a.get(T2, 0, T0);
    a.if_zero(T2, "place found");
    a.j("look for a place");
    a.addiu(T0, T0, 4);
    a.label("place found");
    a.sw(A0, 0, T0);
    a.ret_with(0);

    // B 48h. Own choice: PSF-1713 leaves the result unknown; 0.
    let frame = a.enter("DelDrv", &[], 0);
    a.li(A1, ram::address(DEVICES));
    a.call("find device by name");
    a.if_zero(V0, "device removed");
    a.sw(ZERO, 0, V0);
    a.label("device removed");
    a.mov(V0, ZERO);
    a.leave(&frame);
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;

    const NONE: u32 = u32::MAX;

    fn open(name: &[u8], mode: u32) -> Ask {
        ask(0xB0, 0x32, &[put(name), mode])
    }

    fn error() -> Ask {
        ask(0xB0, 0x54, &[])
    }

    /// PSF-1712, PSF-1802, PSF-1816, PSF-1817, PSF-1818. That a mode of 0 fails is a
    /// fact; that its error is `10h` is a choice. That the terminal, a device with no
    /// files, can be opened at all is a choice too (PSF-1818).
    #[test]
    fn names_that_can_be_opened_and_names_that_cannot() {
        for (name, mode, handle, number) in [
            (&b"tty00:\0"[..], 1, 2, 0),
            (b"tty0:x\0", 3, 2, 0),
            (b"tty:\0", 1, 2, 0),
            (b"tty1A:\0", 1, NONE, 0x06),
            (b"TTY00:\0", 1, NONE, 0x13),
            (b"sim:x\0", 1, NONE, 0x13),
            (b"cdrom:\\A.B;1\0", 1, NONE, 0x13),
            (b"tty\0", 1, NONE, 0x13),
            (b":\0", 1, NONE, 0x13),
            (b"tty00:\0", 0, NONE, 0x10),
        ] {
            let (results, _) = results(&[open(name, mode), error()]);
            assert_eq!(results, [handle, number], "{name:?}");
        }
        assert_eq!(results(&[ask(0xA0, 0, &[0, 1])]).0, [NONE]);
    }

    /// PSF-1801, PSF-1806, PSF-1814, PSF-1818: 16 handles, two of them taken. That
    /// erase on the terminal, a device with no files, gives 0 and `10h` once a handle
    /// is free is a choice (PSF-1818).
    #[test]
    fn handles_run_out() {
        let name = put(b"tty00:\0");
        let mut asks = vec![ask(0xA0, 0x00, &[name, 1]); 15];
        asks.extend([
            error(),
            ask(0xB0, 0x45, &[name]),
            error(),
            ask(0xA0, 0x04, &[9]),
            ask(0xB0, 0x36, &[9]),
            error(),
            ask(0xB0, 0x45, &[name]),
            error(),
            ask(0xA0, 0x00, &[name, 1]),
        ]);
        let (results, _) = results(&asks);
        assert_eq!(results[..14], (2..16).collect::<Vec<_>>());
        assert_eq!(results[14..], [NONE, 0x18, 0, 0x18, 9, NONE, 9, 0, 0x10, 9]);
    }

    /// PSF-1804, PSF-1805, PSF-1807, PSF-1808, PSF-1815.
    #[test]
    fn the_terminal_as_a_file() {
        let text = put(b"a\nb");
        let (results, mut console) = results(&[
            ask(0xA0, 0x03, &[1, text, 3]),
            ask(0xA0, 0x09, &[u32::from(b'c'), 1]),
            ask(0xA0, 0x02, &[0, text, 3]),
            ask(0xA0, 0x08, &[0]),
            ask(0xA0, 0x05, &[1, 5, 5]),
            ask(0xB0, 0x55, &[1]),
            ask(0xA0, 0x07, &[1]),
        ]);
        assert_eq!(results, [3, 1, 0, NONE, NONE, 0x16, 0]);
        assert_eq!(console.take_text(), b"a\nbc", "as it is, unlike with putchar");
    }

    /// PSF-1816, PSF-1817: handles that are none, and the last error stays.
    #[test]
    fn a_handle_that_is_not_open() {
        for (number, arguments) in
            [(0x01, &[5, 0, 0][..]), (0x02, &[5, 0, 1]), (0x03, &[16, 0, 1]), (0x04, &[NONE])]
        {
            let (results, _) = results(&[
                ask(0xA0, number, arguments),
                ask(0xA0, 0x07, &[1]),
                error(),
                ask(0xB0, 0x55, &[arguments[0]]),
                ask(0xB0, 0x55, &[1]),
            ]);
            assert_eq!(results, [NONE, 0, 9, NONE, 0], "{number:X}h");
        }
    }

    /// PSF-1803. The result, and that kind 2 moves nothing, are choices.
    #[test]
    fn moving_in_a_file() {
        let seek = |offset, kind| ask(0xA0, 0x01, &[1, offset, kind]);
        let position = ram::address(HANDLES) + SIZE + POSITION as u32;
        for (moves, at) in [
            (vec![seek(100, 0)], 100),
            (vec![seek(100, 0), seek(-30i32 as u32, 1)], 70),
            (vec![seek(100, 0), seek(5, 2)], 100),
        ] {
            let (results, console) = results(&moves);
            assert!(results.iter().all(|&result| result == 0));
            assert_eq!(word(&console, position), at);
        }
        assert_eq!(results(&[seek(0, 3), error()]).0, [NONE, 0x16]);
    }

    /// PSF-1809, PSF-1810, PSF-1814 to PSF-1816, PSF-1818, with a device that has no
    /// files and one that is not there. The result of testdevice is a choice, and so
    /// is what the device that has no files does with format and undelete: 0 and
    /// `10h` (PSF-1818). That firstfile2 there gives 0 and notes no error is PSF-1816.
    #[test]
    fn services_that_take_a_name() {
        let (there, not) = (put(b"tty00:x\0"), put(b"cdrom:\\X\0"));
        for (number, name, result, number_of_error) in [
            (0x40, there, 1, 0),
            (0x40, not, 0, 0x13),
            (0x41, not, 0, 0x13),
            (0x41, there, 0, 0x10),
            (0x42, there, 0, 0),
            (0x46, not, 0, 0x13),
            (0x46, there, 0, 0x10),
            (0x42, not, 0, 0),
            (0x43, not, 0, 0),
            (0x59, there, 0, 0),
            (0x59, not, 0, 0x13),
        ] {
            let (results, _) = results(&[ask(0xB0, number, &[name, KEPT]), error()]);
            assert_eq!(results, [result, number_of_error], "{number:X}h");
        }
    }

    /// PSF-1814, PSF-1817, PSF-1818: rename needs both names on one device. That
    /// rename on the terminal, a device with no files, gives 0 and `10h` is a choice
    /// (PSF-1818).
    #[test]
    fn renaming_across_devices() {
        let (there, not) = (put(b"tty00:x\0"), put(b"cdrom:\\X\0"));
        let card = put(b"bu00:X\0");
        for (old, new, number) in
            [(there, there, 0x10), (there, not, 0x13), (not, there, 0x13), (there, card, 0x12)]
        {
            let asks = [ask(0xA0, 0x70, &[]), ask(0xB0, 0x44, &[old, new]), error()];
            assert_eq!(results(&asks).0, [0, 0, number]);
        }
    }

    /// PSF-1713. The result is a choice.
    #[test]
    fn a_device_can_be_removed() {
        let (results, _) =
            results(&[ask(0xB0, 0x48, &[put(b"tty\0")]), open(b"tty00:\0", 1), error()]);
        assert_eq!(results, [0, NONE, 0x13]);
    }

    /// PSF-1507: a device gives up in the middle, from a routine of its own, and
    /// the file service fails. While none is at work nothing happens.
    #[test]
    fn a_device_that_gives_up() {
        let mut console = run(|a| {
            let device = put_words(&[0; 13]);
            a.la(T0, "gives up");
            a.li(T1, device);
            a.sw(T0, device::READ, T1);
            a.lui(T0, ram::UPPER);
            a.sw(T1, ram::lower(HANDLES) + DEVICE, T0);
            a.li(S0, 0x1234);
            call(a, &ask(0xA0, 0x02, &[0, KEPT, 1]));
            keep(a, V0, 0);
            keep(a, S0, 1);
            call(a, &error());
            keep(a, V0, 2);
            call(a, &ask(0xA0, 0xB2, &[1]));
            a.beq(ZERO, ZERO, "over");
            a.nop();
            a.label("gives up");
            a.li(S0, 0);
            a.addiu(SP, SP, -0x40);
            call(a, &ask(0xC0, 0x19, &[put(b"read \0"), put(b"failed\0")]));
            a.label("over");
        });
        assert_eq!([0, 1, 2].map(|i| word(&console, KEPT + 4 * i)), [NONE, 0x1234, 0x10]);
        assert_eq!(console.take_text(), b"read failed");
    }

    /// PSF-1968, PSF-1963, PSF-1711: there is room for 10 devices. With one place
    /// left the card is added as the tenth; with none it is not added, and nothing
    /// fails. That it is not added, with result 0, is a choice (PSF-1968).
    #[test]
    fn room_for_ten_devices() {
        for room_left in [true, false] {
            let mut console = run(|a| {
                let name = put(b"xx\0");
                let mut fields = [0; 13];
                fields[0] = name;
                fields[1] = put(b"other\0");
                let other = put_words(&fields);
                a.li(T1, other);
                a.lui(T0, ram::UPPER);
                for i in 0..DEVICE_COUNT {
                    let place = ram::lower(DEVICES + 4 * i);
                    let taken = format!("place {i} taken");
                    a.get(T2, place, T0);
                    a.unless_zero(T2, &taken);
                    a.sw(T1, place, T0);
                    a.label(&taken);
                }
                if room_left {
                    call(a, &ask(0xB0, 0x48, &[name]));
                }
                call(a, &ask(0xA0, 0x97, &[]));
                keep(a, V0, 0);
                call(a, &ask(0xB0, 0x49, &[]));
            });
            assert_eq!(word(&console, KEPT), 0);
            let text = String::from_utf8(console.take_text()).unwrap();
            assert_eq!(text.lines().count(), DEVICE_COUNT as usize, "{text}");
            assert_eq!(text.contains("bu"), room_left, "{text}");
            assert!(console.unknown_requests().list().is_empty());
        }
    }
}
