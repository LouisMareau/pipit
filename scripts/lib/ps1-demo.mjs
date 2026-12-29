// Pipit's own PlayStation program, for the web check and for screenshots: no
// compiler, and nothing binary in the project. `ps1Demo()` returns the bytes of
// a program file (`PS-X EXE`).
//
// It draws a shaded triangle, flat blocks, a repeated 16 x 16 pattern it uploads
// itself, and a white square that moves one pixel to the right in every frame
// (back to the left edge after 256), so the pace can be read off the picture.
// It needs nothing of a BIOS and has no interrupt handler. Registers and commands are psx-spx's.

import { Assembler, programFile, REG } from "./ps1-asm.mjs";

/** The row the moving square starts at, and its size; nothing else is drawn on its rows. */
export const SQUARE = { y: 200, size: 16, wrap: 256 };
/** The block that tells the two rates apart: where a pixel of it is, and its colours (red, green, blue). */
export const RATE_BLOCK = { x: 280, y: 40, colors: { 60: [48, 200, 96], 50: [240, 144, 32] } };

const { ZERO, T0, T2, T3, T4, S0: IO, S1: LIST, S2: X, S3: FRAMES } = REG;

const color = ([red, green, blue]) => red | (green << 8) | (blue << 16);
const at = (x, y) => (x | (y << 16)) >>> 0;
const block = (rgb, x, y, width, height) => [(0x60000000 | color(rgb)) >>> 0, at(x, y), at(width, height)];

/** The 16 x 16 pattern, 15 bits a pixel, two pixels a word: rings in two colours. */
function pattern() {
  const pixel = (x, y) => {
    const ring = Math.max(Math.abs(x - 7.5), Math.abs(y - 7.5)) | 0;
    return ring % 4 < 2 ? 10 | (22 << 5) | (31 << 10) : 4 | (8 << 5) | (18 << 10);
  };
  return Array.from({ length: 128 }, (_, i) => {
    const [x, y] = [(i * 2) % 16, i >> 3];
    return (pixel(x, y) | (pixel(x + 1, y) << 16)) >>> 0;
  });
}

/**
 * The program, drawing 60 (NTSC) or 50 (PAL) frames per second. With `stopAfter`
 * it asks, after that many frames, for a BIOS function that is none (fact PSF-1961).
 */
export function ps1Demo({ hz = 60, stopAfter = 0 } = {}) {
  const pal = hz === 50;
  const rows = pal ? 288 : 240;
  const firstRow = pal ? 0x13 : 0x10;

  // Sent to the graphics chip once. Control: reset, mode, shown area, screen on.
  const control = [
    0x00000000,
    0x08000001 | (pal ? 8 : 0), // 320 columns
    0x05000000,
    0x06000000 | 0x260 | ((0x260 + 320 * 8) << 12),
    0x07000000 | firstRow | ((firstRow + rows) << 10),
    0x03000000,
  ];
  const setup = [
    [0xa0000000, at(640, 0), at(16, 16), ...pattern()],
    [0xe1000000 | (640 / 64) | (2 << 7) | (1 << 9) | (1 << 10)], // the pattern's page, 15 bits; dithering
    [0xe2000000 | 0x1e | (0x1e << 5)], // repeat every 16 pixels
    [0xe3000000],
    [0xe4000000 | 319 | ((rows - 1) << 10)],
    [0xe5000000],
    [0xe6000000],
  ];
  // Every frame, before the square.
  const scene = [
    [0x02000000 | color([24, 24, 56]), at(0, 0), at(320, rows)],
    [0x30000000 | color([255, 32, 32]), at(100, 24), color([32, 255, 32]), at(24, 168), color([32, 32, 255]), at(176, 168)],
    block([224, 64, 80], 200, 32, 48, 40),
    block(RATE_BLOCK.colors[hz], RATE_BLOCK.x - 24, RATE_BLOCK.y - 8, 48, 40),
    [0x65000000, at(208, 96), at(0, 0), at(80, 64)],
  ];

  const a = new Assembler();
  a.li(IO, 0x1f801000);
  a.la(LIST, "control list");
  a.label("control");
  a.lw(T0, 0, LIST);
  a.addiu(LIST, LIST, 4);
  a.sw(T0, 0x814, IO);
  a.li(T2, 0x03000000);
  a.bne(T0, T2, "control");
  a.or(X, ZERO, ZERO);
  a.or(FRAMES, ZERO, ZERO);
  // A list is packets, each after its number of words; 0 ends it. The one for
  // the setup runs on into the scene's.
  a.label("packet");
  a.lw(T3, 0, LIST);
  a.addiu(LIST, LIST, 4);
  a.beq(T3, ZERO, "square");
  a.label("ready");
  a.lw(T0, 0x814, IO);
  a.li(T2, 1 << 26); // ready for a command
  a.and(T0, T0, T2);
  a.beq(T0, ZERO, "ready");
  a.label("word");
  a.lw(T0, 0, LIST);
  a.addiu(LIST, LIST, 4);
  a.sw(T0, 0x810, IO);
  a.addiu(T3, T3, -1);
  a.bne(T3, ZERO, "word");
  a.beq(ZERO, ZERO, "packet");

  a.label("square");
  a.lw(T0, 0x814, IO);
  a.li(T2, 1 << 26);
  a.and(T0, T0, T2);
  a.beq(T0, ZERO, "square");
  a.li(T0, 0x60ffffff);
  a.sw(T0, 0x810, IO);
  a.li(T0, SQUARE.y << 16);
  a.or(T0, T0, X);
  a.sw(T0, 0x810, IO);
  a.li(T0, at(SQUARE.size, SQUARE.size));
  a.sw(T0, 0x810, IO);
  a.addiu(X, X, 1);
  a.andi(X, X, SQUARE.wrap - 1);

  // The next vertical blank: its bit in the interrupt status, then cleared.
  a.label("wait");
  a.lw(T0, 0x070, IO);
  a.andi(T0, T0, 1);
  a.beq(T0, ZERO, "wait");
  a.addiu(T0, ZERO, -2);
  a.sw(T0, 0x070, IO);
  a.la(LIST, "scene list");
  a.addiu(FRAMES, FRAMES, 1);
  a.li(T4, stopAfter || 0xffffffff);
  a.bne(FRAMES, T4, "packet");
  a.bios(0xb0, 0x5e);

  const packets = (list) => list.flatMap((words) => [words.length, ...words]);
  a.data("control list", control);
  a.data("setup list", packets(setup));
  a.data("scene list", [...packets(scene), 0]);
  return programFile(a.finish());
}
