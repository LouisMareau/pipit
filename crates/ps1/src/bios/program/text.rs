//! Text for the terminal and from it. What comes out goes to file handle 1.

use super::super::asm::{reg::*, Assembler};
use super::super::{host, parts};
use super::files::device;
use super::ram::{self, *};

const TAB: i16 = 9;
const LINE_FEED: i16 = 10;
const RETURN: i16 = 13;
const BACKSPACE: i16 = 8;
const BELL: u32 = 7;
/// Takes the next byte as it is (PSF-1704).
const AS_IT_IS: i16 = 0x16;
const DELETE: i16 = 0x7F;

/// Characters gets has room for (PSF-1704).
const LINE: i16 = 125;

pub(super) fn write(a: &mut Assembler) {
    putting(a);
    getting(a);
    terminal(a);

    a.label("standard terminal");
    a.bytes(b"tty00:\0");
    a.label("no string");
    a.bytes(b"<NULL>\0");
    a.label("device line");
    a.bytes(b"%s: %s\n\0");
}

/// Own choice: PSF-1716 leaves the results of putchar, puts and printf unknown; 0.
fn putting(a: &mut Assembler) {
    // A 3Ch and B 3Dh (PSF-1701).
    let frame = a.enter("putchar", &[S0], 0);
    a.andi(A0, A0, 0xFF);
    a.addiu(T0, A0, -TAB);
    a.if_zero(T0, "put a tab");
    a.addiu(T0, A0, -LINE_FEED);
    a.unless_zero(T0, "put it as it is");
    a.li(A0, RETURN as u32);
    a.call("put on the terminal");
    a.li(A0, LINE_FEED as u32);
    a.label("put it as it is");
    a.call("put on the terminal");
    a.mov(V0, ZERO);
    a.leave(&frame);
    a.label("put a tab");
    a.var(S0, COLUMN);
    a.andi(S0, S0, 7);
    a.label("next space");
    a.li(A0, u32::from(b' '));
    a.call("put on the terminal");
    a.addiu(S0, S0, 1);
    a.slti(T0, S0, 8);
    a.unless_zero(T0, "next space");
    a.mov(V0, ZERO);
    a.leave(&frame);

    // Writes the byte in `A0` and keeps count of the column.
    a.label("put on the terminal");
    a.var(T1, COLUMN);
    a.sltiu(T0, A0, 0x20);
    a.if_zero(T0, "one column on");
    a.addiu(T0, A0, -LINE_FEED);
    a.if_zero(T0, "first column");
    a.addiu(T0, A0, -RETURN);
    a.if_zero(T0, "first column");
    a.addiu(T0, A0, -BACKSPACE);
    a.unless_zero(T0, "column known");
    a.if_zero(T1, "column known");
    a.j("column known");
    a.addiu(T1, T1, -1);
    a.label("first column");
    a.j("column known");
    a.mov(T1, ZERO);
    a.label("one column on");
    a.addiu(T1, T1, 1);
    a.label("column known");
    a.set_var(T1, COLUMN);
    a.j("putc");
    a.li(A1, 1);

    // A 3Eh and B 3Fh (PSF-1702). Own choice: whether a line end follows is
    // unknown; none does.
    let frame = a.enter("puts", &[S0], 0);
    a.mov(S0, A0);
    a.unless_zero(A0, "next to put");
    a.la(S0, "no string");
    a.label("next to put");
    a.lbu(A0, 0, S0);
    a.addiu(S0, S0, 1);
    a.if_zero(A0, "all put");
    a.call("putchar");
    a.go("next to put");
    a.label("all put");
    a.mov(V0, ZERO);
    a.leave(&frame);

    // A 3Fh (PSF-1705). The three values in registers go into the room the caller
    // left for them, and so all are in a row.
    let frame = a.enter("printf", &[S0, S1, S2, S3], 0);
    for (i, register) in [A1, A2, A3].into_iter().enumerate() {
        a.sw(register, frame.size() + 4 * (i as i16 + 1), SP);
    }
    a.mov(S0, A0);
    a.addiu(S1, SP, frame.size() + 4);
    a.mov(S2, ZERO);
    a.mov(S3, ZERO);
    a.label("next to print");
    a.call("next character");
    a.li(T0, parts::NO_MORE);
    a.beq(V0, T0, "printed");
    a.mov(A0, V0);
    a.call("putchar");
    a.j("next to print");
    a.addiu(S3, S3, 1);
    a.label("printed");
    a.mov(V0, ZERO);
    a.leave(&frame);
    a.service("next character", parts::NEXT_CHARACTER);

    // C 19h (PSF-1507).
    let frame = a.enter("_ioabort", &[S0], 0);
    a.mov(S0, A1);
    a.call("puts");
    a.mov(A0, S0);
    a.call("puts");
    a.li(A0, 1);
    a.call("_ioabort_raw");
    a.leave(&frame);
}

/// Own choice: PSF-1718 leaves unknown what the two give while no terminal is
/// connected. Reading fails, so that getchar gives the low 7 bits of -1, as getc and
/// PSF-1703 have it, and gets an empty line.
fn getting(a: &mut Assembler) {
    // A 3Bh and B 3Ch (PSF-1703).
    let frame = a.enter("getchar", &[], 0);
    a.li(A0, 0);
    a.call("getc");
    a.andi(V0, V0, 0x7F);
    a.leave(&frame);

    // A 3Dh and B 3Eh (PSF-1704). `S0` is the buffer, `S1` where the next one goes,
    // `S2` whether it is taken as it is. If nothing can be read the line ends, as
    // there would be no other end to it.
    let frame = a.enter("gets", &[S0, S1, S2], 0);
    a.mov(S0, A0);
    a.mov(S1, A0);
    a.mov(S2, ZERO);
    a.label("next to get");
    a.li(A0, 0);
    a.call("getc");
    a.addiu(T0, V0, 1);
    a.if_zero(T0, "nothing to get");
    a.andi(A0, V0, 0x7F);
    a.unless_zero(S2, "into the line");
    for (byte, there) in [
        (LINE_FEED, "line got"),
        (RETURN, "line got"),
        (BACKSPACE, "take one back"),
        (DELETE, "take one back"),
        (AS_IT_IS, "next as it is"),
    ] {
        a.addiu(T0, A0, -byte);
        a.if_zero(T0, there);
    }
    a.addiu(T0, A0, -TAB);
    a.unless_zero(T0, "not a tab");
    a.li(A0, u32::from(b' '));
    a.label("not a tab");
    a.sltiu(T0, A0, 0x20);
    a.unless_zero(T0, "ring");
    a.label("into the line");
    a.mov(S2, ZERO);
    a.subu(T0, S1, S0);
    a.slti(T0, T0, LINE);
    a.if_zero(T0, "ring");
    a.sb(A0, 0, S1);
    a.addiu(S1, S1, 1);
    a.label("echo it");
    a.call("putchar");
    a.go("next to get");
    a.label("ring");
    a.j("echo it");
    a.li(A0, BELL);
    a.label("next as it is");
    a.j("next to get");
    a.li(S2, 1);
    a.label("take one back");
    a.beq(S0, S1, "next to get");
    a.nop();
    a.addiu(S1, S1, -1);
    for byte in [BACKSPACE as u32, u32::from(b' ')] {
        a.li(A0, byte);
        a.call("putchar");
    }
    a.j("echo it");
    a.li(A0, BACKSPACE as u32);
    a.label("line got");
    a.li(A0, LINE_FEED as u32);
    a.call("putchar");
    a.label("nothing to get");
    a.sb(ZERO, 0, S1);
    a.mov(V0, S0);
    a.leave(&frame);
}

fn terminal(a: &mut Assembler) {
    // C 13h (PSF-1709).
    let frame = a.enter("FlushStdInOutPut", &[], 0);
    for handle in [0, 1] {
        a.li(A0, handle);
        a.call("close");
    }
    // To read, and to write.
    for mode in [1, 2] {
        a.la(A0, "standard terminal");
        a.li(A1, mode);
        a.call("open");
    }
    a.leave(&frame);

    // C 1Bh (PSF-1710). There is no serial terminal, and what would hang there ends
    // the run here, which says why.
    let frame = a.enter("KernelRedirect", &[S0], 0);
    a.li(T0, 1);
    a.li(T1, 0x1B);
    a.beq(A0, T0, "stop, C");
    a.mov(S0, A0);
    a.la(A0, "terminal's name");
    a.call("DelDrv");
    a.unless_zero(S0, "no terminal");
    a.la(A0, "terminal without a line");
    a.call("add device");
    a.label("no terminal");
    a.call("FlushStdInOutPut");
    a.leave(&frame);

    // A 99h (PSF-1963) and C 12h (PSF-1966), which adds the card too. Own choice:
    // results, the flag's meaning and adding a device twice are unknown; 0, the flag
    // is not looked at, and a device is there once. There is no disc drive to add.
    let frame = a.enter("InstallDevices", &[], 0);
    a.call("add the memory card");
    a.call("add the terminal without a line");
    a.leave(&frame);
    let frame = a.enter("add the terminal without a line", &[], 0);
    a.la(A0, "terminal's name");
    a.call("DelDrv");
    a.la(A0, "terminal without a line");
    a.call("add device");
    a.leave(&frame);

    // B 49h (PSF-1711).
    let frame = a.enter("PrintInstalledDevices", &[S0], 0);
    a.li(S0, ram::address(DEVICES));
    a.label("next device");
    a.get(T0, 0, S0);
    a.if_zero(T0, "no device here");
    a.lw(A1, device::LONG_NAME, T0);
    a.lw(A2, device::NAME, T0);
    a.la(A0, "device line");
    a.call("printf");
    a.label("no device here");
    a.addiu(S0, S0, 4);
    a.li(T0, ram::address(DEVICES) + 4 * DEVICE_COUNT);
    a.bne(S0, T0, "next device");
    a.nop();
    a.leave(&frame);

    // The one device there is at the start (PSF-1012, PSF-1710): it throws away
    // what it is given and never has anything to read. What it is given is also
    // shown to whoever runs the console, which no program can see.
    a.label("terminal without a line");
    for field in [
        "terminal's name",
        "terminal's long name",
        "open the terminal",
        "nothing",
        "write to the terminal",
        "no such command",
        // Closing has nothing to do, and it has no files.
        "nothing",
        "no files there",
        "no files there",
        "no files there",
        "no files there",
        "no files there",
        "no files there",
    ] {
        a.address_of(field);
    }
    a.label("terminal's name");
    a.bytes(b"tty\0");
    a.label("terminal's long name");
    a.bytes(b"text, not connected\0");

    // Its only port is 0 (PSF-1712, PSF-1817). Own choice: PSF-1818 leaves unknown
    // what open does on a device that has no files, such as this one; opening port 0
    // works, whatever name follows, and the file takes its handle.
    a.label("open the terminal");
    a.get(T0, super::files::PORT, A0);
    a.if_zero(T0, "nothing");
    a.j("file error");
    a.li(A0, super::files::BAD_PORT);

    a.label("write to the terminal");
    a.mov(T0, A2);
    a.label("next to show");
    a.blez(T0, "all shown");
    a.lbu(A0, 0, A1);
    a.addiu(A1, A1, 1);
    a.seam(host::TEXT);
    a.j("next to show");
    a.addiu(T0, T0, -1);
    a.label("all shown");
    a.jr(RA);
    a.mov(V0, A2);

    // PSF-1815: which commands there are is unknown.
    a.label("no such command");
    a.j("file error");
    a.li(A0, super::files::BAD_USE);
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::Stop;

    fn printed(asks: &[Ask]) -> String {
        let (_, mut console) = results(asks);
        String::from_utf8(console.take_text()).unwrap()
    }

    /// PSF-1701.
    #[test]
    fn putchar() {
        let text = "ab\tc\n\t\x08d\x07\te";
        for (through, number) in [(0xA0, 0x3C), (0xB0, 0x3D)] {
            let asks: Vec<_> =
                text.bytes().map(|byte| ask(through, number, &[u32::from(byte)])).collect();
            assert_eq!(printed(&asks), "ab      c\r\n        \x08d\x07        e");
        }
    }

    /// PSF-1716, PSF-1508, PSF-2310, PSF-1718: results that no fact knows, all choices.
    #[test]
    fn results_that_are_choices() {
        let text = put(b"ab\0");
        let (results, console) = results(&[
            ask(0xA0, 0x3C, &[u32::from(b'x')]),
            ask(0xA0, 0x3C, &[9]),
            ask(0xA0, 0x3E, &[text]),
            ask(0xA0, 0x3F, &[text]),
            ask(0xA0, 0x30, &[5]),
            ask(0xB0, 0x07, &[1, 2]),
            ask(0xA0, 0x3B, &[]),
            ask(0xA0, 0x3D, &[KEPT + 0x100]),
        ]);
        assert_eq!(results, [0, 0, 0, 0, 0, 0, 0x7F, KEPT + 0x100]);
        assert_eq!(word(&console, KEPT + 0x100), 0);
    }

    /// PSF-1702. That no line end follows is a choice.
    #[test]
    fn puts() {
        for (through, number) in [(0xA0, 0x3E), (0xB0, 0x3F)] {
            let strings = [put(b"50%d\n\0"), put(b"\0"), 0];
            let asks = strings.map(|string| ask(through, number, &[string]));
            assert_eq!(printed(&asks), "50%d\r\n<NULL>");
        }
    }

    fn print(format: &str, values: &[u32]) -> String {
        let format = put(&[format.as_bytes(), b"\0"].concat());
        printed(&[ask(0xA0, 0x3F, &[&[format], values].concat())])
    }

    /// PSF-1705, PSF-1706.
    #[test]
    fn printf_conversions() {
        let string = put(b"text\0");
        let minus = -12i32 as u32;
        assert_eq!(
            print("%c %s %d %i %D|%u %U\n", &[65, string, minus, 7, 8, minus, 9]),
            "A text -12 7 8|4294967284 9\r\n"
        );
        assert_eq!(print("%o %O %x %p %X", &[8, 9, 0xAB, 0xCD, 0xEF]), "10 11 ab cd EF");
        assert_eq!(print("%d%x", &[0x8000_0000, 0]), "-21474836480");
        assert_eq!(print("[%s]", &[0]), "[]", "a choice, not a fact");
        let (_, console) = results(&[ask(0xA0, 0x3F, &[put(b"12%s%n34\0"), string, KEPT + 0x100])]);
        assert_eq!(word(&console, KEPT + 0x100), 6);
    }

    /// PSF-1707, PSF-1708.
    #[test]
    fn printf_modifiers() {
        let minus = -5i32 as u32;
        let string = put(b"text\0");
        for (format, value, expected) in [
            ("%+d", 5, "+5"),
            ("% d", 5, " 5"),
            ("%+d", minus, "-5"),
            ("%5d|", minus, "   -5|"),
            ("%-5d|", minus, "-5   |"),
            ("%05d|", minus, "-0005|"),
            ("%#x", 0x1F, "0x1f"),
            ("%#X", 0x1F, "0X1F"),
            ("%#o", 8, "010"),
            ("%#06x", 0x1F, "0x001f"),
            ("%12x", 0x1F, "          1f"),
            ("%hd", 0x1_FFFE, "-2"),
            ("%hu", 0x8000, "4294934528"),
            ("%ld", 5, "5"),
            ("%Ld", 5, "5"),
            ("%3c|", 65, "  A|"),
            ("%.2s|", string, "te|"),
            ("%6.2s|", string, "    te|"),
            ("%-6s|", string, "text  |"),
            ("%2s|", string, "text|"),
        ] {
            assert_eq!(print(format, &[value]), expected, "{format}");
        }
        assert_eq!(print("%*d|%*d|", &[4, 1, -4i32 as u32, 2]), "   1|2   |");
        assert_eq!(print("%.*s|", &[3, string]), "tex|");
    }

    /// PSF-1012, PSF-1709, PSF-1710: the handles come back, and without a terminal
    /// nothing is written.
    #[test]
    fn where_text_goes() {
        let put_one = ask(0xA0, 0x3E, &[put(b"x\0")]);
        let flush = ask(0xC0, 0x13, &[]);
        let isatty = ask(0xA0, 0x07, &[1]);
        let (results, mut console) = results(&[
            put_one.clone(),
            flush,
            put_one.clone(),
            isatty,
            ask(0xC0, 0x1B, &[2]),
            put_one.clone(),
            ask(0xA0, 0x04, &[1]),
            ask(0xC0, 0x1B, &[0]),
            put_one,
        ]);
        assert_eq!(console.take_text(), b"xxx");
        assert_eq!((results[3], results[6]), (0, u32::MAX));
        let (stop, _) = stopped(|a| call(a, &ask(0xC0, 0x1B, &[1])));
        assert_eq!(stop, Stop::UnknownCall { vector: 0xC0, function: 0x1B });
    }

    /// PSF-1711. The names are Pipit's own.
    #[test]
    fn the_devices_are_printed() {
        assert_eq!(printed(&[ask(0xB0, 0x49, &[])]), "text, not connected: tty\r\n");
    }

    /// PSF-1703, PSF-1704, PSF-1718. Handle 0 gets a device of the test's own, which
    /// reads from a text.
    #[test]
    fn typed_text() {
        for (typed, got, echo) in [
            (&b"\xE1b\r"[..], &b"ab\0"[..], &b"ab\r\n"[..]),
            (b"a\tb\n", b"a b\0", b"a b\r\n"),
            (b"\x08ab\x7F\x08c\r", b"c\0", b"ab\x08 \x08\x08 \x08c\r\n"),
            (b"a\x01\x16\x01\r", b"a\x01\0", b"a\x07\x01\r\n"),
        ] {
            let mut console = run(|a| {
                let typed = put(typed);
                let device = put_words(&[0; 6]);
                a.la(T0, "read a byte");
                a.li(T1, device);
                a.sw(T0, device::READ, T1);
                a.lui(T0, ram::UPPER);
                a.sw(T1, ram::lower(HANDLES) + super::super::files::DEVICE, T0);
                a.li(T0, typed);
                keep(a, T0, 0);
                call(a, &ask(0xB0, 0x3E, &[KEPT + 0x100]));
                keep(a, V0, 1);
                a.beq(ZERO, ZERO, "over");
                a.nop();
                a.label("read a byte");
                a.lui(T0, (KEPT >> 16) as u16);
                a.get(T1, 0, T0);
                a.lbu(T2, 0, T1);
                a.addiu(T1, T1, 1);
                a.sw(T1, 0, T0);
                a.sb(T2, 0, A1);
                a.ret_with(1);
                a.label("over");
            });
            assert_eq!(bytes(&console, KEPT + 0x100, got.len() as u32), got);
            assert_eq!(word(&console, KEPT + 4), KEPT + 0x100);
            assert_eq!(console.take_text(), echo);
        }
        // PSF-1718 leaves unknown whether getchar and gets return with no terminal
        // connected; this checks a choice, not a fact: both come back.
        let (results, console) = results(&[ask(0xA0, 0x3B, &[]), ask(0xA0, 0x3D, &[put(b"xx")])]);
        assert_eq!(results[0], 0x7F, "-1 without its upper bits");
        assert_eq!(bytes(&console, results[1], 2), b"\0x");
    }
}
