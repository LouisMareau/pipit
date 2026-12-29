//! Device names (PSF-1712).

use super::super::asm::reg::*;
use super::super::program::DEVICE_PLACES;
use super::Call;

/// More than any device name with its port has.
const LONGEST: u32 = 16;

/// Whether the name at `name`, one of the BIOS's own, is `text`.
fn is(call: &mut Call, name: u32, text: &[u8]) -> bool {
    let end = std::iter::once(&0);
    text.iter().chain(end).zip(0..).all(|(&byte, i)| call.byte(name + i) == byte)
}

/// The text at `A0` up to a zero or, if there is one, a colon, and whether there was.
fn text(call: &mut Call) -> (Vec<u8>, bool) {
    let mut text = Vec::new();
    let from = call.get(A0);
    if from != 0 {
        for i in 0..LONGEST {
            match call.byte(from.wrapping_add(i)) {
                0 => return (text, false),
                b':' => return (text, true),
                byte => text.push(byte),
            }
        }
    }
    (text, false)
}

/// The installed device with this name, and its place. `A1` is the list, and a
/// device begins with the address of its name.
fn installed(call: &mut Call, name: &[u8]) -> Option<(u32, u32)> {
    (0..DEVICE_PLACES).find_map(|i| {
        let place = call.get(A1) + 4 * i;
        let device = call.word(place);
        let found = device != 0 && !name.is_empty() && {
            let its_name = call.word(device);
            is(call, its_name, name)
        };
        found.then_some((device, place))
    })
}

/// Finds the device a file name at `A0` begins with. The result is the device, or 0;
/// `V1` is the port and `A0` what follows the colon.
pub(super) fn find(call: &mut Call) {
    let (text, colon) = text(call);
    // No device name ends in a hexadecimal digit, so the digits are the port.
    let digits = text.iter().rev().take_while(|byte| byte.is_ascii_hexdigit()).count();
    let (name, port) = text.split_at(text.len() - digits);
    let port = port.iter().fold(0u32, |port, &digit| {
        port.wrapping_mul(16) + (digit as char).to_digit(16).unwrap_or(0)
    });
    let device = if colon { installed(call, name) } else { None };
    if device.is_some() {
        call.set(A0, call.get(A0).wrapping_add(text.len() as u32 + 1));
        call.set(V1, port);
    }
    call.end(device.map_or(0, |(device, _)| device));
}

/// Finds the device whose name is all of the text at `A0`. The result is its place
/// in the list, or 0.
pub(super) fn named(call: &mut Call) {
    let (text, _) = text(call);
    let device = installed(call, &text);
    call.end(device.map_or(0, |(_, place)| place));
}
