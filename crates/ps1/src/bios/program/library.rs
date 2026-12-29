//! Memory, strings, numbers, sorting, random numbers and saved jumps. Most of it
//! is done in Rust (`parts/`), where the fact numbers are; here is what calls back
//! into the program, and what is a few instructions.

use super::super::asm::{reg::*, Assembler};
use super::super::parts;
use super::exceptions::JUMP_REGISTERS;
use super::ram::{self, *};

/// rand's multiplier and what it adds (PSF-1501).
const TIMES: u32 = 0x41C6_4E6D;
const PLUS: u16 = 0x3039;

pub(super) fn write(a: &mut Assembler) {
    for (name, part) in [
        ("memcpy", parts::COPY),
        ("bcopy", parts::COPY_SWAPPED),
        ("memset", parts::FILL),
        ("memmove", parts::MOVE),
        ("memcmp", parts::COMPARE),
        ("memchr", parts::FIND),
        ("swap", parts::SWAP),
        ("strlen", parts::LENGTH),
        ("strcat", parts::APPEND),
        ("strncat", parts::APPEND_LIMITED),
        ("strcmp", parts::COMPARE_TEXT),
        ("strncmp", parts::COMPARE_LIMITED),
        ("strcpy", parts::COPY_TEXT),
        ("strncpy", parts::COPY_LIMITED),
        ("strchr", parts::FIND_FIRST),
        ("strrchr", parts::FIND_LAST),
        ("strpbrk", parts::FIND_LISTED),
        ("strspn", parts::UNTIL_LISTED),
        ("strcspn", parts::WHILE_LISTED),
        ("next token", parts::NEXT_TOKEN),
        ("strstr", parts::FIND_PART),
        ("todigit", parts::DIGIT),
        ("toupper", parts::UPPER_CASE),
        ("tolower", parts::LOWER_CASE),
        ("read a number", parts::READ_NUMBER),
    ] {
        a.service(name, part);
    }

    // A 28h (PSF-1207).
    a.label("bzero");
    a.mov(A2, A1);
    a.j("memset");
    a.li(A1, 0);

    // A 23h (PSF-1312).
    a.label("strtok");
    a.li(A2, ram::address(TOKEN));
    a.go("next token");

    // A 0Dh, 0Ch, 10h, 11h and 12h (PSF-1403 to PSF-1407).
    a.label("strtol");
    a.j("read a number");
    a.li(A3, parts::STRTOL);
    a.label("strtoul");
    a.j("read a number");
    a.li(A3, parts::STRTOUL);
    a.label("atoi");
    a.li(A1, 0);
    a.li(A2, 10);
    a.j("read a number");
    a.li(A3, parts::ATOI);
    a.label("atob");
    a.li(A2, 10);
    a.j("read a number");
    a.li(A3, parts::ATOB);

    // A 0Eh and 0Fh. Own choice: PSF-1409 leaves the most negative number unknown;
    // it comes back as it is.
    a.label("abs");
    a.bgez(A0, "is positive");
    a.mov(V0, A0);
    a.subu(V0, ZERO, A0);
    a.label("is positive");
    a.ret();

    random(a);
    searching(a);
    sorting(a);
    jumps(a);
}

/// A 30h and 2Fh (PSF-1501). Own choice: the number before any srand is unknown; 0.
/// So is srand's result (PSF-1508); 0.
fn random(a: &mut Assembler) {
    a.label("srand");
    a.set_var(A0, RANDOM);
    a.ret_with(0);
    a.label("rand");
    a.var(T0, RANDOM);
    a.li(T1, TIMES);
    a.multu(T0, T1);
    a.mflo(T0);
    a.li(T1, u32::from(PLUS));
    a.addu(T0, T0, T1);
    a.set_var(T0, RANDOM);
    a.srl(V0, T0, 16);
    a.jr(RA);
    a.andi(V0, V0, 0x7FFF);
}

/// A 35h and 36h. Own choice: PSF-1504 leaves unknown which address the routine
/// gets first; that of the key.
fn searching(a: &mut Assembler) {
    // `S0` is the key, `S1` the element or first element, `S2` how many are left,
    // `S3` the size and `S4` the routine, which is the fifth argument.
    let saved = [S0, S1, S2, S3, S4, S5, S6];
    let begin = |a: &mut Assembler, name: &str| {
        let frame = a.enter(name, &saved, 0);
        for (kept, argument) in [(S0, A0), (S1, A1), (S2, A2), (S3, A3)] {
            a.mov(kept, argument);
        }
        a.get(S4, frame.size() + 0x10, SP);
        frame
    };

    // PSF-1503.
    let frame = begin(a, "lsearch");
    a.label("next to compare");
    a.blez(S2, "not found");
    a.mov(A0, S0);
    a.jalr(RA, S4);
    a.mov(A1, S1);
    a.if_zero(V0, "found");
    a.addiu(S2, S2, -1);
    a.j("next to compare");
    a.addu(S1, S1, S3);
    a.label("not found");
    a.mov(S1, ZERO);
    a.label("found");
    a.mov(V0, S1);
    a.leave(&frame);

    // PSF-1504. `S5` is half of what is left, `S6` the element there.
    let frame = begin(a, "bsearch");
    a.label("next half");
    a.blez(S2, "not in any half");
    a.srl(S5, S2, 1);
    a.multu(S5, S3);
    a.mflo(S6);
    a.addu(S6, S6, S1);
    a.mov(A0, S0);
    a.jalr(RA, S4);
    a.mov(A1, S6);
    a.if_zero(V0, "in this half");
    // The lower half has `S5` elements, the upper one those behind this one.
    a.bltz(V0, "in the lower half");
    a.subu(T0, S2, S5);
    a.addu(S1, S6, S3);
    a.j("next half");
    a.addiu(S2, T0, -1);
    a.label("in the lower half");
    a.j("next half");
    a.mov(S2, S5);
    a.label("not in any half");
    a.mov(S6, ZERO);
    a.label("in this half");
    a.mov(V0, S6);
    a.leave(&frame);
}

/// A 31h (PSF-1502), by way of a heap of the elements: each is at least as large as
/// the two below it, and so the largest is always first. It needs no memory.
fn sorting(a: &mut Assembler) {
    // `S0` is the array, `S1` how many are in the heap, `S2` the size, `S3` the
    // routine, `S4` how many still have to go into the heap, `S5` the one that
    // goes down and `S6` the one below it.
    let frame = a.enter("qsort", &[S0, S1, S2, S3, S4, S5, S6], 0);
    for (kept, argument) in [(S0, A0), (S1, A1), (S2, A2), (S3, A3)] {
        a.mov(kept, argument);
    }
    a.slti(T0, S1, 2);
    a.unless_zero(T0, "sorted");
    a.srl(S4, S1, 1);

    a.label("next to sort");
    a.if_zero(S4, "take the largest");
    a.addiu(S4, S4, -1);
    a.j("goes down");
    a.mov(S5, S4);
    a.label("take the largest");
    a.addiu(S1, S1, -1);
    a.if_zero(S1, "sorted");
    a.mov(A0, ZERO);
    a.mov(A1, S1);
    a.call("swap elements");
    a.mov(S5, ZERO);

    a.label("goes down");
    a.sll(S6, S5, 1);
    a.addiu(S6, S6, 1);
    a.sltu(T0, S6, S1);
    a.if_zero(T0, "next to sort");
    a.addiu(A1, S6, 1);
    a.sltu(T0, A1, S1);
    a.if_zero(T0, "larger one chosen");
    a.mov(A0, S6);
    a.call("compare elements");
    a.bgez(V0, "larger one chosen");
    a.nop();
    a.addiu(S6, S6, 1);
    a.label("larger one chosen");
    a.mov(A0, S5);
    a.mov(A1, S6);
    a.call("compare elements");
    a.bgez(V0, "next to sort");
    a.mov(A0, S5);
    a.mov(A1, S6);
    a.call("swap elements");
    a.j("goes down");
    a.mov(S5, S6);
    a.label("sorted");
    a.leave(&frame);

    // From the numbers of two elements in `A0` and `A1` to their addresses, and on
    // to the program's routine or to the swap.
    for (name, compares) in [("compare elements", true), ("swap elements", false)] {
        a.label(name);
        a.multu(A0, S2);
        a.mflo(A0);
        a.addu(A0, A0, S0);
        a.nop();
        a.multu(A1, S2);
        a.mflo(A1);
        a.addu(A1, A1, S0);
        if compares {
            a.jr(S3);
            a.nop();
        } else {
            a.j("swap");
            a.mov(A2, S2);
        }
    }
}

fn jumps(a: &mut Assembler) {
    // A 13h (PSF-1505).
    a.label("setjmp");
    for (i, register) in JUMP_REGISTERS.into_iter().enumerate() {
        a.sw(register, 4 * i as i16, A0);
    }
    a.ret_with(0);
    // A 14h (PSF-1506).
    a.label("longjmp");
    for (i, register) in JUMP_REGISTERS.into_iter().enumerate() {
        a.lw(register, 4 * i as i16, A0);
    }
    a.nop();
    a.jr(RA);
    a.mov(V0, A1);
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;

    fn a_table(number: u32, arguments: &[u32]) -> u32 {
        results(&[ask(0xA0, number, arguments)]).0[0]
    }

    /// The result of a service, and `count` bytes at `at` after it.
    fn with_bytes(number: u32, arguments: &[u32], at: u32, count: u32) -> (u32, Vec<u8>) {
        let (results, console) = results(&[ask(0xA0, number, arguments)]);
        (results[0], bytes(&console, at, count))
    }

    /// PSF-1201, with more than one piece.
    #[test]
    fn memcpy() {
        let data: Vec<u8> = (0..100).collect();
        let (to, from) = (put(&[0; 104]), put(&data));
        let (result, copied) = with_bytes(0x2A, &[to, from + 1, 99], to, 100);
        assert_eq!((result, &copied[..99], copied[99]), (to, &data[1..], 0));
        let (to, from) = (put(&[1; 4]), put(&[2; 4]));
        assert_eq!(with_bytes(0x2A, &[to, from, 0x8000_0000], to, 4), (to, vec![1; 4]));
        assert_eq!(a_table(0x2A, &[0, from, 4]), 0);
    }

    /// PSF-1202, PSF-1207.
    #[test]
    fn memset_and_bzero() {
        let to = put(&[1; 64]);
        let (result, filled) = with_bytes(0x2B, &[to, 0x1FE, 60], to, 61);
        assert_eq!((result, &filled[..60], filled[60]), (to, &[0xFE; 60][..], 1));
        assert_eq!(with_bytes(0x2B, &[to, 5, 0], to, 1), (0, vec![1]));
        assert_eq!(with_bytes(0x2B, &[to, 5, 0x8000_0000], to, 1), (0, vec![1]));
        assert_eq!(a_table(0x2B, &[0, 5, 4]), 0);
        assert_eq!(with_bytes(0x28, &[to, 3], to, 4), (to, vec![0, 0, 0, 1]));
        assert_eq!(a_table(0x28, &[to, 0]), 0);
    }

    /// PSF-1203: one byte too many when the areas are apart and the source below.
    #[test]
    fn memmove() {
        let at = put(b"abcdefghijkl");
        assert_eq!(with_bytes(0x2C, &[at + 4, at, 3], at, 12).1, b"abcdabcdijkl");
        assert_eq!(with_bytes(0x2C, &[at, at + 4, 3], at, 12).1, b"efgdefghijkl");
        assert_eq!(with_bytes(0x2C, &[at + 4, at, 3], at, 0).0, at + 4);
        // Overlapping, it goes forwards like memcpy and so repeats itself.
        assert_eq!(with_bytes(0x2C, &[at + 1, at, 3], at, 5).1, b"aaaae");
    }

    /// PSF-1204, PSF-1208.
    #[test]
    fn memcmp_and_bcmp() {
        let (first, second) = (put(b"abcdz\0"), put(b"abXbz\0"));
        for number in [0x2D, 0x29] {
            assert_eq!(a_table(number, &[first, second, 2]), 0);
            assert_eq!(a_table(number, &[first, second, 3]), 2, "of the byte behind");
            assert_eq!(a_table(number, &[first + 3, second + 3, 2]), 0, "one differs");
            assert_eq!(a_table(number, &[0, second, 3]), 0);
        }
    }

    /// PSF-1205.
    #[test]
    fn memchr() {
        let at = put(b"abcb");
        assert_eq!(a_table(0x2E, &[at, u32::from(b'b'), 4]), at + 1);
        assert_eq!(a_table(0x2E, &[at, u32::from(b'c'), 2]), 0);
        assert_eq!(a_table(0x2E, &[at, u32::from(b'a'), 0x8000_0000]), 0);
        assert_eq!(a_table(0x2E, &[0, 0, 4]), 0);
    }

    /// PSF-1206.
    #[test]
    fn bcopy() {
        let (from, to) = (put(b"abcd"), put(b"...."));
        assert_eq!(with_bytes(0x27, &[from, to, 3], to, 4), (from, b"abc.".to_vec()));
        assert_eq!(with_bytes(0x27, &[0, to, 3], to, 4), (0, b"....".to_vec()));
    }

    /// PSF-1301, PSF-1302. Which part of a longer source strncat copies is a choice.
    #[test]
    fn strcat_and_strncat() {
        let (to, from) = (put(b"ab\0......"), put(b"cde\0"));
        assert_eq!(with_bytes(0x15, &[to, from], to, 7), (to, b"abcde\0.".to_vec()));
        assert_eq!(with_bytes(0x15, &[to, 0], to, 3), (0, b"ab\0".to_vec()));
        assert_eq!(a_table(0x15, &[0, from]), 0);
        assert_eq!(with_bytes(0x16, &[to, from, 6], to, 9).1, b"abcde\0...");
        assert_eq!(with_bytes(0x16, &[to, from, 3], to, 7).1, b"abcd\0..");
    }

    /// PSF-1303, PSF-1304.
    #[test]
    fn strcmp_and_strncmp() {
        let (first, second) = (put(b"abc\0"), put(b"abe\0"));
        assert_eq!(a_table(0x17, &[first, first]), 0);
        assert_eq!(a_table(0x17, &[first, second]), -2i32 as u32);
        assert_eq!(a_table(0x17, &[second, first]), 2);
        assert_eq!(a_table(0x17, &[0, second]), u32::MAX);
        assert_eq!(a_table(0x17, &[first, 0]), 1);
        assert_eq!(a_table(0x17, &[0, 0]), 0);
        assert_eq!(a_table(0x18, &[first, second, 2]), 0);
        assert_eq!(a_table(0x18, &[first, second, 3]), -2i32 as u32);
    }

    /// PSF-1305, PSF-1306.
    #[test]
    fn strcpy_and_strncpy() {
        let (to, from) = (put(b"......"), put(b"abc\0"));
        assert_eq!(with_bytes(0x19, &[to, from], to, 5), (to, b"abc\0.".to_vec()));
        assert_eq!(a_table(0x19, &[to, 0]), 0);
        assert_eq!(with_bytes(0x1A, &[to, from, 3], to, 4).1, b"abc.");
        assert_eq!(with_bytes(0x1A, &[to, from, 5], to, 6).1, b"abc\0\0.");
    }

    /// PSF-1307, PSF-1308, PSF-1309.
    #[test]
    fn lengths_and_places() {
        let at = put(b"abcabc\0");
        let long = put(&[&[b'x'; 500][..], b"\0"].concat());
        assert_eq!(a_table(0x1B, &[at]), 6);
        assert_eq!(a_table(0x1B, &[long]), 500);
        assert_eq!(a_table(0x1B, &[0]), 0);
        for number in [0x1C, 0x1E] {
            assert_eq!(a_table(number, &[at, u32::from(b'b')]), at + 1);
            assert_eq!(a_table(number, &[at, 0]), at + 6);
            assert_eq!(a_table(number, &[at, u32::from(b'x')]), 0);
        }
        for number in [0x1D, 0x1F] {
            assert_eq!(a_table(number, &[at, u32::from(b'b')]), at + 4);
            assert_eq!(a_table(number, &[at, 0]), at + 6);
            assert_eq!(a_table(number, &[at, u32::from(b'x')]), 0);
        }
    }

    /// PSF-1310. PSF-1311: which way round the two are is a choice.
    #[test]
    fn lists_of_characters() {
        let (at, list, other) = (put(b"abcd\0"), put(b"dc\0"), put(b"xyz\0"));
        let (empty, start) = (put(b"\0"), put(b"ab\0"));
        assert_eq!(a_table(0x20, &[at, list]), at + 2);
        assert_eq!(a_table(0x20, &[at, other]), at, "no match");
        assert_eq!(a_table(0x20, &[empty, list]), 0);
        assert_eq!(a_table(0x21, &[at, list]), 2);
        assert_eq!(a_table(0x21, &[at, other]), 4, "to the end");
        assert_eq!(a_table(0x22, &[at, start]), 2);
        assert_eq!(a_table(0x22, &[at, other]), 0);
    }

    /// PSF-1312, PSF-1313, with the fact's own examples.
    #[test]
    fn strtok() {
        let string = put(b",,TEXT,,,END\0");
        for (list, pieces) in
            [(&b",\0"[..], &["", "TEXT", "END"][..]), (b",.\0", &["", "", "TEXT", "", "", "END"])]
        {
            let list = put(list);
            let mut asks = vec![ask(0xA0, 0x23, &[string, list])];
            asks.resize(pieces.len() + 2, ask(0xA0, 0x23, &[0, list]));
            let (results, console) = results(&asks);
            for (&at, piece) in results.iter().zip(pieces) {
                assert!(at < ram::address(PROGRAMS), "in the BIOS's copy");
                let there = bytes(&console, at, piece.len() as u32 + 1);
                assert_eq!(there, [piece.as_bytes(), b"\0"].concat());
            }
            assert_eq!(results[pieces.len()..], [0, 0]);
            assert_eq!(bytes(&console, string, 2), b",,", "the string stays");
        }
        // Cutting a longer string off is a choice, not a fact.
        let long = put(&[&[b'x'; 600][..], b"\0"].concat());
        let (results, console) = results(&[ask(0xA0, 0x23, &[long, put(b",\0")])]);
        assert_eq!(bytes(&console, results[0], 256)[254..], [b'x', 0]);
    }

    /// PSF-1314.
    #[test]
    fn strstr() {
        let at = put(b"aaab\0");
        assert_eq!(a_table(0x24, &[at, put(b"aab\0")]), 0, "found only by going back");
        // The character that did not fit is looked at again, which is no going back.
        assert_eq!(a_table(0x24, &[at, put(b"ab\0")]), at + 2);
        assert_eq!(a_table(0x24, &[at, put(b"aaab\0")]), at);
        assert_eq!(a_table(0x24, &[at, put(b"b\0")]), at + 3);
        assert_eq!(a_table(0x24, &[at, put(b"c\0")]), 0);
        assert_eq!(a_table(0x24, &[0, at]), 0);
    }

    /// PSF-1401, PSF-1402. From 80h on it is a choice.
    #[test]
    fn digits_and_letters() {
        let digits = [b'0', b'9', b'a', b'Z', b'/', 0x80].map(u32::from);
        let expected = [0, 9, 10, 35, 0x98_967F, 0x98_967F];
        assert_eq!(digits.map(|byte| a_table(0x0A, &[0x100 | byte])), expected);
        let letters = [b'a', b'Z', b'[', 0xE1].map(u32::from);
        assert_eq!(letters.map(|byte| a_table(0x25, &[byte])), [0x41, 0x5A, 0x5B, 0xE1]);
        assert_eq!(letters.map(|byte| a_table(0x26, &[byte])), [0x61, 0x7A, 0x5B, 0xE1]);
    }

    /// PSF-1403, PSF-1404, PSF-1405, PSF-1406, PSF-1407.
    #[test]
    fn numbers_from_text() {
        let end = put_words(&[0]);
        // The service, the text, the base, the number and how far it was read.
        for (service, text, base, number, length) in [
            (0x0D, "\t\r -12z", 10, -12, 6),
            (0x0D, "+12", 10, 0, 0),
            (0x0D, "zZ!", 36, 35 * 36 + 35, 2),
            (0x0D, "129", 8, 10, 2),
            (0x0D, "99", 0, 99, 2),
            (0x0D, "19", 1, 19, 2),
            (0x0D, "0b112", 10, 3, 4),
            (0x0D, "0b11", 16, 3, 4),
            (0x0D, "0xfG", 10, 15, 3),
            (0x0D, "o17", 10, 15, 3),
            (0x0D, "010", 10, 10, 3),
            (0x0D, "4294967297", 10, 1, 10),
            (0x0C, "-1", 10, 0, 0),
            (0x0C, " 0x10", 10, 16, 5),
        ] {
            let at = put(&[text.as_bytes(), b"\0"].concat());
            let (results, console) = results(&[ask(0xA0, service, &[at, end, base])]);
            assert_eq!((results[0], word(&console, end)), (number as u32, at + length), "{text}");
        }
        assert_eq!(with_bytes(0x0D, &[0, end, 10], end, 4), (0, vec![0; 4]));
        for service in [0x10, 0x11] {
            for (text, number) in [("-017", -15), ("17", 17), ("0x1F", 31), ("0b10", 2), ("o7", 0)]
            {
                let at = put(&[text.as_bytes(), b"\0"].concat());
                assert_eq!(a_table(service, &[at]), number as u32, "{text}");
            }
        }
        let at = put(b" 42,\0");
        let (stopped, console) = results(&[ask(0xA0, 0x12, &[at, end])]);
        assert_eq!((stopped[0], word(&console, end)), (at + 3, 42));
    }

    /// PSF-1409. The most negative number is a choice.
    #[test]
    fn abs_and_labs() {
        for number in [0x0E, 0x0F] {
            let values = [5, -5i32 as u32, 0x8000_0000];
            assert_eq!(values.map(|value| a_table(number, &[value])), [5, 5, 0x8000_0000]);
        }
    }

    /// PSF-1501. That it begins with 0 is a choice.
    #[test]
    fn random_numbers() {
        let rand = ask(0xA0, 0x2F, &[]);
        let (results, _) = results(&[rand.clone(), ask(0xA0, 0x30, &[1]), rand.clone(), rand]);
        let next = |number: u32| number.wrapping_mul(0x41C6_4E6D).wrapping_add(0x3039);
        let expected = [next(0), next(1), next(next(1))].map(|number| number >> 16 & 0x7FFF);
        assert_eq!([results[0], results[2], results[3]], expected);
    }

    /// PSF-1502.
    #[test]
    fn qsort() {
        for count in [0, 1, 2, 3, 40] {
            let words: Vec<u32> = (0..count).map(|i| i * 7919 % 41 / 2).collect();
            let at = put_words(&words);
            let (_, console) = results(&[ask(0xA0, 0x31, &[at, count, 4, COMPARE])]);
            let mut sorted = words;
            sorted.sort();
            let there: Vec<_> = (0..count).map(|i| word(&console, at + 4 * i)).collect();
            assert_eq!(there, sorted);
        }
    }

    /// PSF-1503, PSF-1504.
    #[test]
    fn lsearch_and_bsearch() {
        let words = [1, 3, 5, 7, 9, 11, 13];
        let at = put_words(&words);
        for number in [0x35, 0x36] {
            for (i, key) in (0..15).enumerate() {
                let key_at = put_words(&[key]);
                let found = a_table(number, &[key_at, at, 7, 4, COMPARE]);
                let expected = if key % 2 == 1 { at + 4 * (i as u32 / 2) } else { 0 };
                assert_eq!(found, expected, "{number:X}h: {key}");
            }
            assert_eq!(a_table(number, &[at, at, 0, 4, COMPARE]), 0);
        }
    }

    /// PSF-1505, PSF-1506.
    #[test]
    fn saved_jumps() {
        for value in [7, 0] {
            let console = run(|a| {
                a.li(S3, 0x33);
                call(a, &ask(0xA0, 0x13, &[KEPT + 0x100]));
                a.lui(T0, (KEPT >> 16) as u16);
                a.get(T1, 0, T0);
                a.addiu(T1, T1, 1);
                a.sw(T1, 0, T0);
                a.sll(T2, T1, 2);
                a.addu(T0, T0, T2);
                a.sw(V0, 0, T0);
                a.li(T2, 2);
                a.beq(T1, T2, "jumped");
                a.nop();
                keep(a, SP, 4);
                a.li(S3, 0);
                call(a, &ask(0xA0, 0x14, &[KEPT + 0x100, value]));
                a.label("jumped");
                keep(a, S3, 3);
            });
            let kept: Vec<_> = (0..5).map(|i| word(&console, KEPT + 4 * i)).collect();
            assert_eq!(kept[..4], [2, 0, value, 0x33]);
            assert_eq!(word(&console, KEPT + 0x104), kept[4], "the stack pointer is second");
            assert_eq!(word(&console, KEPT + 0x100 + 0x18), 0x33, "R19 is the seventh");
        }
    }
}
