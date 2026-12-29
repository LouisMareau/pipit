//! Helpers for the graphics chip, and the addresses of character pictures. The
//! chip's ports, commands and status bits are as in Pipit's own `gpu/` and
//! `dma.rs`.

use super::super::asm::{reg::*, Assembler};
use super::exceptions::DEVICES_AT;

/// The data port and the control port, which reads as the status.
const DATA: i16 = 0x1810;
const CONTROL: i16 = 0x1814;
const IDLE: u32 = 1 << 26;
/// The two bits for the direction of transfers, 0 for off.
const DIRECTION: u32 = 29;

/// Commands for the control port (PSF-1906, PSF-1907).
const TRANSFERS_OFF: u32 = 0x0400_0000;
const TRANSFERS_TO_THE_CHIP: u32 = 0x0400_0002;
const ACKNOWLEDGE: u32 = 0x0200_0000;
const EMPTY_THE_QUEUE: u32 = 0x0100_0000;
/// The command for the data port that takes a picture.
const UPLOAD: u32 = 0xA000_0000;

/// The DMA channel of the graphics chip and the register that switches it on.
const ADDRESS: i16 = 0x10A0;
const COUNT: i16 = 0x10A4;
const CHANNEL: i16 = 0x10A8;
const ENABLE: i16 = 0x10F0;
const CHANNEL_ON: u16 = 1 << 11;
const RUNNING: u32 = 1 << 24;
/// From memory, started, in blocks or as a list.
const SEND_BLOCKS: u32 = 0x0100_0201;
const SEND_LIST: u32 = 0x0100_0401;
/// Words in a DMA block: PSF-1902 sends the picture in pieces of 32 pixels, and
/// two pixels go in a word, so a piece is 16 words.
const BLOCK: u32 = 16;

/// Turns of a waiting loop before it gives up.
/// Own choice: PSF-1907 calls the time limit only long, so its length is unknown;
/// 2^20 turns. With Pipit's costs a turn of either loop below takes about 14
/// cycles, the read of a device register included, so the wait is
/// about 15 million cycles, a little under half a second at the processor's clock.
const PATIENCE: u32 = 1 << 20;

pub(super) fn write(a: &mut Assembler) {
    sync(a);
    words(a);
    transfers(a);
    characters(a);
}

/// A 4Eh (PSF-1907).
fn sync(a: &mut Assembler) {
    a.label("gpu_sync");
    a.lui(T0, DEVICES_AT);
    a.li(T3, PATIENCE);
    a.get(T1, CONTROL, T0);
    a.srl(T1, T1, DIRECTION);
    a.unless_zero(T1, "wait for the transfer");

    a.label("wait for the chip");
    a.lw(T1, CONTROL, T0);
    a.lui(T2, (IDLE >> 16) as u16);
    a.and(T1, T1, T2);
    a.unless_zero(T1, "nothing");
    a.addiu(T3, T3, -1);
    a.unless_zero(T3, "wait for the chip");
    a.label("waited too long");
    a.ret_with(0xFFFF_FFFF);

    a.label("wait for the transfer");
    a.lw(T1, CHANNEL, T0);
    a.lui(T2, (RUNNING >> 16) as u16);
    a.and(T1, T1, T2);
    a.if_zero(T1, "transfer over");
    a.addiu(T3, T3, -1);
    a.unless_zero(T3, "wait for the transfer");
    a.go("waited too long");
    a.label("transfer over");
    a.lw(T1, CONTROL, T0);
    a.lui(T2, (IDLE >> 16) as u16);
    a.and(T1, T1, T2);
    a.if_zero(T1, "transfer over");
    a.li(T1, TRANSFERS_OFF);
    a.sw(T1, CONTROL, T0);
    a.ret_with(0);
}

/// Services that write words themselves.
fn words(a: &mut Assembler) {
    // A 48h (PSF-1903). `V0` stays.
    a.label("SendGP1Command");
    a.lui(T0, DEVICES_AT);
    a.jr(RA);
    a.sw(A0, CONTROL, T0);

    // A 4Dh (PSF-1906).
    a.label("GetGPUStatus");
    a.lui(T0, DEVICES_AT);
    a.lw(V0, CONTROL, T0);
    a.ret();

    // A 49h (PSF-1904).
    let frame = a.enter("GPU_cw", &[], 0);
    a.call("gpu_sync");
    a.lui(T0, DEVICES_AT);
    a.sw(A0, DATA, T0);
    a.leave(&frame);

    // A 4Ah (PSF-1904).
    let frame = a.enter("GPU_cwp", &[], 0);
    a.call("gpu_sync");
    a.label("next word");
    a.blez(A1, "words written");
    a.lui(T0, DEVICES_AT);
    a.lw(T1, 0, A0);
    a.addiu(A0, A0, 4);
    a.sw(T1, DATA, T0);
    a.j("next word");
    a.addiu(A1, A1, -1);
    a.label("words written");
    a.mov(V0, ZERO);
    a.leave(&frame);

    // Tells the chip that a picture comes: place in `A0` and `A1`, size in `A2` and
    // `A3`. `T0` is the devices' address then and `T1` the number of pixels.
    a.label("announce a picture");
    a.lui(T0, DEVICES_AT);
    a.lui(T1, (UPLOAD >> 16) as u16);
    a.sw(T1, DATA, T0);
    for (low, high) in [(A0, A1), (A2, A3)] {
        a.sll(T1, high, 16);
        a.andi(T2, low, 0xFFFF);
        a.or(T1, T1, T2);
        a.sw(T1, DATA, T0);
    }
    a.multu(A2, A3);
    a.jr(RA);
    a.mflo(T1);

    // A 46h (PSF-1901). Own choice: the result is unknown; 0.
    let frame = a.enter("GPU_dw", &[], 0);
    a.lui(T0, DEVICES_AT);
    a.label("wait until it can receive");
    a.lw(T1, CONTROL, T0);
    a.lui(T2, (IDLE >> 16) as u16);
    a.and(T1, T1, T2);
    a.if_zero(T1, "wait until it can receive");
    a.call("announce a picture");
    a.srl(A1, T1, 1);
    a.j("next word");
    a.lw(A0, frame.size() + 0x10, SP);
}

/// Services that use DMA.
fn transfers(a: &mut Assembler) {
    // A 47h (PSF-1902).
    let frame = a.enter("gpu_send_dma", &[], 0);
    a.call("gpu_sync");
    a.call("announce a picture");
    // Half the pixels are the words, and whole blocks of those are sent.
    a.srl(T1, T1, 1 + BLOCK.ilog2());
    a.if_zero(T1, "no whole block");
    a.sll(T1, T1, 16);
    a.ori(A1, T1, BLOCK as u16);
    a.lw(A0, frame.size() + 0x10, SP);
    a.li(A2, SEND_BLOCKS);
    a.call("start a transfer");
    a.label("no whole block");
    a.li(V0, 0x1F80_0000 + DATA as u32);
    a.leave(&frame);

    // A 4Bh (PSF-1905). What it prints is not known, and so it prints nothing.
    let frame = a.enter("send_gpu_linked_list", &[], 0);
    a.call("gpu_sync");
    a.li(A1, 0);
    a.li(A2, SEND_LIST);
    a.call("start a transfer");
    a.leave(&frame);

    // Address, count and control are in `A0` to `A2`.
    a.label("start a transfer");
    a.lui(T0, DEVICES_AT);
    a.li(T1, TRANSFERS_TO_THE_CHIP);
    a.sw(T1, CONTROL, T0);
    a.get(T1, ENABLE, T0);
    a.ori(T1, T1, CHANNEL_ON);
    a.sw(T1, ENABLE, T0);
    a.sw(A0, ADDRESS, T0);
    a.sw(A1, COUNT, T0);
    a.jr(RA);
    a.sw(A2, CHANNEL, T0);

    // A 4Ch (PSF-1906).
    a.label("gpu_abort_dma");
    a.lui(T0, DEVICES_AT);
    a.sw(ZERO, CHANNEL, T0);
    for command in [TRANSFERS_OFF, ACKNOWLEDGE, EMPTY_THE_QUEUE] {
        a.li(T1, command);
        a.sw(T1, CONTROL, T0);
    }
    a.ret_with(0x1F80_0000 + CONTROL as u32);
}

/// Character pictures. Pipit has none yet: every character is the same empty
/// picture of 16 by 15 pixels.
fn characters(a: &mut Assembler) {
    // B 51h (PSF-1920). Own choice: PSF-1921 leaves unknown how the bytes are laid
    // out; all are 0, which is an empty picture in any layout.
    a.label("Krom2RawAdd");
    for (first, last) in [(0x8140, 0x84BE), (0x889F, 0x9872)] {
        a.li(T0, first);
        a.subu(T0, A0, T0);
        a.sltiu(T0, T0, (last - first + 1) as i16);
        a.unless_zero(T0, "a character");
    }
    a.ret_with(0xFFFF_FFFF);
    a.label("a character");
    a.la(V0, "empty picture");
    a.ret();
    a.label("empty picture");
    // At four bits for each pixel, more than any layout needs.
    a.bytes(&[0; 16 * 15 / 2]);

    // B 53h. Own choice: PSF-1922 leaves its unit and its result for an error
    // unknown; 0.
    a.label("Krom2Offset");
    a.ret_with(0);
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::Ps1;

    const STATUS_AT: u32 = 0x1F80_1814;

    fn register(console: &mut Ps1, at: u32) -> u32 {
        use pipit_mips::Bus as _;
        let mut clock = console.machine.cpu.clock;
        console.machine.bus.read(&mut clock, at, 4).unwrap()
    }

    fn drawn<const N: usize>(console: &mut Ps1, at: [(u32, u32); N]) -> [u16; N] {
        at.map(|(x, y)| console.vram().get(x, y))
    }

    /// PSF-1901: the last pixel of an odd number is missing.
    #[test]
    fn a_picture_word_by_word() {
        let pixels = put_words(&[2 << 16 | 1, 4 << 16 | 3, 9]);
        let (results, mut console) = results(&[ask(0xA0, 0x46, &[10, 20, 2, 2, pixels])]);
        assert_eq!(results, [0], "a choice, not a fact");
        assert_eq!(drawn(&mut console, [(10, 20), (11, 20), (10, 21), (11, 21)]), [1, 2, 3, 4]);
        let (_, mut console) =
            super::super::testing::results(&[ask(0xA0, 0x46, &[10, 20, 3, 1, pixels])]);
        assert_eq!(register(&mut console, STATUS_AT) & IDLE, 0, "it waits for the rest");
    }

    /// PSF-1902, PSF-1907.
    #[test]
    fn a_picture_by_dma() {
        let pixels: Vec<u32> = (0..16).map(|i| (2 * i + 2) << 16 | (2 * i + 1)).collect();
        let pixels = put_words(&pixels);
        let (results, mut console) =
            results(&[ask(0xA0, 0x47, &[0, 1, 8, 4, pixels]), ask(0xA0, 0x4E, &[])]);
        assert_eq!(results, [0x1F80_1810, 0]);
        assert_eq!(drawn(&mut console, [(0, 1), (7, 1), (0, 2), (7, 4)]), [1, 8, 9, 32]);
        assert_eq!(register(&mut console, STATUS_AT) >> DIRECTION, 0, "switched off");
    }

    /// PSF-1903, PSF-1904, PSF-1906.
    #[test]
    fn single_words() {
        // The area that can be drawn in, and a dot.
        let mut console = run(|a| {
            let words = put_words(&[0xE300_0000, 0xE407_FFFF, 0x6800_00FF, 3 << 16 | 2]);
            a.li(V0, 0x77);
            call(a, &ask(0xA0, 0x48, &[0x0300_0000]));
            keep(a, V0, 0);
            call(a, &ask(0xA0, 0x4A, &[words, 4]));
            keep(a, V0, 1);
            call(a, &ask(0xA0, 0x49, &[0xE100_0005]));
            keep(a, V0, 2);
            call(a, &ask(0xA0, 0x4D, &[]));
            keep(a, V0, 3);
        });
        assert_eq!([0, 1, 2].map(|i| word(&console, KEPT + 4 * i)), [0x77, 0, 0]);
        let status = word(&console, KEPT + 12);
        assert_eq!((status & 0xF, status >> 23 & 1), (5, 0), "GP0(E1h) and GP1(03h)");
        assert_eq!(drawn(&mut console, [(2, 3), (3, 3)]), [0x1F, 0]);
    }

    /// PSF-1905, PSF-1906.
    #[test]
    fn a_list_and_stopping_it() {
        let last = put_words(&[0x02FF_FFFF, 0x6800_00FF, 0]);
        let first = put_words(&[0x0200_0000 | last & 0xFF_FFFF, 0xE300_0000, 0xE407_FFFF]);
        let list = ask(0xA0, 0x4B, &[first]);
        let (_, mut console) = results(&[list.clone(), ask(0xA0, 0x4E, &[])]);
        assert_eq!(drawn(&mut console, [(0, 0)]), [0x1F]);

        // A list that leads to itself never ends, and waiting for it gives up.
        let console = run(|a| {
            let node = put_words(&[0]);
            a.li(T0, node);
            a.li(T1, node & 0xFF_FFFF);
            a.sw(T1, 0, T0);
            for (i, request) in [
                ask(0xA0, 0x4B, &[node]),
                ask(0xA0, 0x4E, &[]),
                ask(0xA0, 0x4C, &[]),
                ask(0xA0, 0x4E, &[]),
            ]
            .iter()
            .enumerate()
            {
                call(a, request);
                keep(a, V0, i as u32);
            }
        });
        let kept = [1, 2, 3].map(|i| word(&console, KEPT + 4 * i));
        assert_eq!(kept, [0xFFFF_FFFF, STATUS_AT, 0], "waited, stopped, waited again");
    }

    /// PSF-1920. That the pictures are empty, and PSF-1922, are choices.
    #[test]
    fn character_pictures() {
        let codes = [0x8140, 0x84BE, 0x889F, 0x9872, 0x813F, 0x84BF, 0x889E, 0x9873, 0x41];
        let (results, console) = results(&codes.map(|code| ask(0xB0, 0x51, &[code])));
        for &picture in &results[..4] {
            assert!((0x9FC0_0000..0x9FC8_0000).contains(&picture), "in the ROM");
            assert_eq!(bytes(&console, picture, 30), [0; 30]);
        }
        assert!(results[4..].iter().all(|&result| result == u32::MAX));
        assert_eq!(super::super::testing::results(&[ask(0xB0, 0x53, &[0x8140])]).0, [0]);
    }
}
