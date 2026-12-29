//! printf's text, one character for each call.

use super::super::asm::reg::*;
use super::Call;

/// Cycles for a character. **A choice.**
const CHARACTER: u64 = 100;
/// The result when there is no more.
pub(in super::super) const NO_MORE: u32 = u32::MAX;

/// A conversion as it stands in the format (PSF-1706, PSF-1707).
#[derive(Default)]
struct Conversion {
    /// `+` or a space, which a positive number gets in front.
    plus: Option<u8>,
    left: bool,
    marked: bool,
    zeros: bool,
    width: u32,
    most: Option<u32>,
    short: bool,
    kind: u8,
    /// Where the format goes on, and the values behind those for the width.
    format: u32,
    values: u32,
}

/// The conversion behind the `%` at `format`.
fn read(call: &mut Call, format: u32, values: u32) -> Conversion {
    let mut it = Conversion { format: format.wrapping_add(1), values, ..Default::default() };
    let next = |call: &mut Call, it: &mut Conversion| {
        it.kind = call.peek(it.format);
        it.format = it.format.wrapping_add(1);
    };
    let value = |call: &mut Call, it: &mut Conversion| {
        let value = call.word(it.values);
        it.values = it.values.wrapping_add(4);
        value as i32
    };
    next(call, &mut it);
    loop {
        match it.kind {
            b'+' => it.plus = Some(b'+'),
            b' ' => it.plus = it.plus.or(Some(b' ')),
            b'-' => it.left = true,
            b'#' => it.marked = true,
            b'0' => it.zeros = true,
            _ => break,
        }
        next(call, &mut it);
    }
    let number = |call: &mut Call, it: &mut Conversion| {
        if it.kind == b'*' {
            next(call, it);
            return value(call, it);
        }
        let mut number = 0i32;
        while it.kind.is_ascii_digit() {
            number = number.saturating_mul(10).saturating_add(i32::from(it.kind - b'0'));
            next(call, it);
        }
        number
    };
    let width = number(call, &mut it);
    it.left |= width < 0;
    it.width = width.unsigned_abs();
    if it.kind == b'.' {
        next(call, &mut it);
        // One below 0 clips nothing.
        it.most = u32::try_from(number(call, &mut it)).ok();
    }
    while matches!(it.kind, b'h' | b'l' | b'L') {
        it.short |= it.kind == b'h';
        next(call, &mut it);
    }
    it
}

/// A number's digits, with sign or mark in front.
struct Digits {
    text: [u8; 16],
    front: u32,
    length: u32,
}

impl Conversion {
    fn digits(&self, value: u32) -> Digits {
        // An unsigned number of 16 bits is extended with its sign as well, which is
        // a fault (PSF-1708).
        let value = if self.short { value as i16 as u32 } else { value };
        let (base, small) = match self.kind {
            b'o' | b'O' => (8, true),
            b'x' | b'p' => (16, true),
            b'X' => (16, false),
            _ => (10, true),
        };
        let signed = matches!(self.kind, b'd' | b'i' | b'D');
        let negative = signed && (value as i32) < 0;
        let front: &[u8] = match self.kind {
            _ if negative => b"-",
            _ if signed => self.plus.as_ref().map_or(b"", std::slice::from_ref),
            b'x' | b'p' if self.marked => b"0x",
            b'X' if self.marked => b"0X",
            b'o' | b'O' if self.marked => b"0",
            _ => b"",
        };
        let mut text = [0; 16];
        text[..front.len()].copy_from_slice(front);
        let mut rest = if negative { value.wrapping_neg() } else { value };
        let mut count = 1;
        while rest / base != 0 {
            rest /= base;
            count += 1;
        }
        let mut rest = if negative { value.wrapping_neg() } else { value };
        for place in (front.len()..front.len() + count).rev() {
            let digit = char::from_digit(rest % base, base).map_or(0, |digit| digit as u8);
            text[place] = if small { digit } else { digit.to_ascii_uppercase() };
            rest /= base;
        }
        Digits { text, front: front.len() as u32, length: (front.len() + count) as u32 }
    }

    /// The character at `position` of `front` characters that stay in front of
    /// zeros, and `length` in all, filled up to the width.
    fn place(&self, position: u32, front: u32, length: u32) -> Place {
        let fill = self.width.saturating_sub(length);
        if self.left {
            return match position {
                _ if position < length => Place::Text(position),
                _ if position - length < fill => Place::Filling(b' '),
                _ => Place::Behind,
            };
        }
        let (front, filling) = if self.zeros { (front, b'0') } else { (0, b' ') };
        match position {
            _ if position < front => Place::Text(position),
            _ if position - front < fill => Place::Filling(filling),
            _ if position - fill < length => Place::Text(position - fill),
            _ => Place::Behind,
        }
    }
}

enum Place {
    Text(u32),
    Filling(u8),
    Behind,
}

/// The next character of a text: the format at `S0`, its values at `S1`, in `S2`
/// how many characters of the conversion there have been and in `S3` how many in
/// all. The result is the character or [`NO_MORE`] (PSF-1705 to PSF-1708).
///
/// Own choice: PSF-1717 leaves unknown what `+` and space do beside signed decimal,
/// what `%%` and an unknown conversion write, and what a precision does to a number;
/// nothing, the character itself, and nothing.
pub(super) fn next_character(call: &mut Call) {
    while call.goes_on() {
        call.cycles += CHARACTER;
        let format = call.get(S0);
        let byte = call.peek(format);
        if byte == 0 {
            return call.end(NO_MORE);
        }
        if byte != b'%' {
            call.step(S0);
            return call.end(u32::from(byte));
        }
        let it = read(call, format, call.get(S1));
        if it.kind == 0 {
            return call.end(NO_MORE);
        }
        let position = call.get(S2);
        let value = call.word(it.values);
        let mut takes_value = true;
        let character = match it.kind {
            b'd' | b'i' | b'D' | b'u' | b'U' | b'o' | b'O' | b'x' | b'p' | b'X' => {
                let digits = it.digits(value);
                match it.place(position, digits.front, digits.length) {
                    Place::Text(at) => Some(digits.text[at as usize]),
                    Place::Filling(byte) => Some(byte),
                    Place::Behind => None,
                }
            }
            b'c' => match it.place(position, 0, 1) {
                Place::Text(_) => Some(value as u8),
                Place::Filling(byte) => Some(byte),
                Place::Behind => None,
            },
            b's' => string(call, &it, value, position),
            b'n' => {
                call.put_word(value, call.get(S3));
                None
            }
            // No conversion: the character stands for itself.
            _ => {
                takes_value = false;
                (position == 0).then_some(it.kind)
            }
        };
        if let Some(character) = character {
            call.set(S2, position + 1);
            return call.end(u32::from(character));
        }
        call.set(S0, it.format);
        call.set(S1, it.values.wrapping_add(if takes_value { 4 } else { 0 }));
        call.set(S2, 0);
    }
}

/// A character of `%s`. Own choice: PSF-1706 leaves address 0 unknown; an empty
/// string.
fn string(call: &mut Call, it: &Conversion, value: u32, position: u32) -> Option<u8> {
    let most = if value == 0 { 0 } else { it.most.unwrap_or(u32::MAX) };
    // No more of the string is read than it takes to know: up to the width, or up
    // to this character, whose predecessors were not the end.
    let mut length = 0;
    while length < most.min(it.width) && call.byte(value.wrapping_add(length)) != 0 {
        length += 1;
    }
    let fill = it.width - length.min(it.width);
    if fill == 0 {
        // At least as long as the width, so nothing is filled up.
        let more = position < most;
        return Some(if more { call.byte(value.wrapping_add(position)) } else { 0 })
            .filter(|&byte| byte != 0);
    }
    match it.place(position, 0, length) {
        Place::Text(at) => Some(call.byte(value.wrapping_add(at))),
        Place::Filling(byte) => Some(byte),
        Place::Behind => None,
    }
}
