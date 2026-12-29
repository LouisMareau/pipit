// Pipit's own PlayStation program for the controller and the memory card, for the
// web check and for anyone who wants to try them (scripts/make-ps1-programs.mjs
// writes it out). `ps1SaveDemo()` returns the bytes of a program file (`PS-X EXE`).
//
// The direction buttons move a white square. Cross saves its place on the memory
// card in the first slot and leaves a mark there; the next start finds the save and
// puts the square back on it. Below, every button of the controller lights up while
// it is held. Controller and card go through BIOS services, as in a game, written from
// the numbered facts in docs/ps1-bios. The graphics registers, commands and pixel
// formats are psx-spx's (docs/sources.md). The letters, the button pictures, colours
// and places on the screen are Pipit's own.

import { Assembler, programFile, REG } from "./ps1-asm.mjs";

const { ZERO, V0, A0, A1, A2, A3, T0, T1, T2, T3, S0, S1, S2, S3, S4, S5, S6, S7, SP, RA } = REG;
const [IO, LIST, X, Y, SAVED_X, SAVED_Y, STATUS, HELD] = [S0, S1, S2, S3, S4, S5, S6, S7];

/** The file on the card: Europe, a made-up game code, and a name (PSF-4112). */
export const SAVE_NAME = "BEPIPI-00001DEMO";
/** Where the square can be: its left and top edge. The white part is `inset` further in. */
export const FIELD = { left: 8, top: 24, right: 296, bottom: 128, step: 2, size: 16, inset: 2 };
/** Where the square is without a save. */
export const START = { x: 152, y: 80 };
/** The colour of the mark where the save is (red, green, blue). */
export const MARK = [248, 168, 40];
/** The block that says how the card did: a pixel of it, and its colour for each case. */
export const CARD_BLOCK = { x: 12, y: 152, colors: { none: [96, 96, 112], found: [48, 200, 96], saved: [64, 128, 248], failed: [232, 56, 56] } };
/** A button that is held, and one that is not. */
export const LIT = [248, 168, 40];
const DARK = [48, 48, 80];

/**
 * The buttons, by their bit in the pad's answer (PSF-3104): where each is on the
 * screen and how wide. The point at its upper left corner has its colour.
 */
export const BUTTONS = {
  select: { bit: 0, x: 118, y: 200, width: 40 },
  start: { bit: 3, x: 162, y: 200, width: 40 },
  up: { bit: 4, x: 60, y: 182, width: 16 },
  right: { bit: 5, x: 78, y: 200, width: 16 },
  down: { bit: 6, x: 60, y: 218, width: 16 },
  left: { bit: 7, x: 42, y: 200, width: 16 },
  l2: { bit: 8, x: 16, y: 164, width: 16 },
  r2: { bit: 9, x: 288, y: 164, width: 16 },
  l1: { bit: 10, x: 34, y: 164, width: 16 },
  r1: { bit: 11, x: 270, y: 164, width: 16 },
  triangle: { bit: 12, x: 244, y: 182, width: 16 },
  circle: { bit: 13, x: 262, y: 200, width: 16 },
  cross: { bit: 14, x: 244, y: 218, width: 16 },
  square: { bit: 15, x: 226, y: 200, width: 16 },
};

/** The letters the texts below and the button names use, 5 by 7 points: a row each, the leftmost point first. */
const LETTERS = {
  A: "01110 10001 10001 11111 10001 10001 10001",
  B: "11110 10001 10001 11110 10001 10001 11110",
  C: "01111 10000 10000 10000 10000 10000 01111",
  D: "11110 10001 10001 10001 10001 10001 11110",
  E: "11111 10000 10000 11110 10000 10000 11111",
  F: "11111 10000 10000 11110 10000 10000 10000",
  H: "10001 10001 10001 11111 10001 10001 10001",
  I: "01110 00100 00100 00100 00100 00100 01110",
  L: "10000 10000 10000 10000 10000 10000 11111",
  M: "10001 11011 10101 10101 10001 10001 10001",
  N: "10001 11001 10101 10011 10001 10001 10001",
  O: "01110 10001 10001 10001 10001 10001 01110",
  P: "11110 10001 10001 11110 10000 10000 10000",
  Q: "01110 10001 10001 10001 10101 10010 01101",
  R: "11110 10001 10001 11110 10100 10010 10001",
  S: "01111 10000 10000 01110 00001 00001 11110",
  T: "11111 00100 00100 00100 00100 00100 00100",
  U: "10001 10001 10001 10001 10001 10001 01110",
  V: "10001 10001 10001 10001 10001 01010 00100",
  W: "10001 10001 10001 10101 10101 11011 10001",
  Y: "10001 10001 01010 00100 00100 00100 00100",
  1: "00100 01100 00100 00100 00100 00100 01110",
  2: "01110 10001 00001 00110 01000 10000 11111",
  ",": "00000 00000 00000 00000 00110 00110 01100",
};

/** The lines of text; the last four are what the card did, in the order of the status. */
const TEXTS = ["PIPIT CONTROLLER AND CARD TEST", "MOVE THE SQUARE, THEN PRESS    TO SAVE", "NO SAVE ON THE CARD YET", "A SAVE WAS FOUND ON THE CARD", "SAVED ON THE CARD", "THE CARD COULD NOT BE USED"];
/** The middle of the gap in the second line, in letters: the picture of the cross goes there. */
const GAP_FOR_CROSS = 29;
const [NONE, FOUND, SAVED, FAILED] = [0, 1, 2, 3];

/** The sheet of texts and button pictures in video memory: white on nothing. */
const SHEET = { x: 640, width: 256, height: 96, buttons: 64 };

// Commands of the graphics chip (psx-spx, "GPU Render Rectangle Commands"): 60h is a
// rectangle of any size in one colour, 65h one with a texture in its own colours.
const color = ([red, green, blue]) => red | (green << 8) | (blue << 16);
const at = (x, y) => (x | (y << 16)) >>> 0;
const block = (rgb, x, y, width, height) => [(0x60000000 | color(rgb)) >>> 0, at(x, y), at(width, height)];
/** A piece of the sheet, in its own white. */
const piece = (x, y, u, v, width, height) => [0x65000000, at(x, y), u | (v << 8), at(width, height)];

/** Where a button's picture is in the sheet. */
function pictureOf(name) {
  const wide = ["select", "start"].indexOf(name);
  if (wide >= 0) return { u: wide * 40, v: SHEET.buttons + 16 };
  const narrow = Object.keys(BUTTONS).filter((other) => BUTTONS[other].width === 16);
  return { u: narrow.indexOf(name) * 16, v: SHEET.buttons };
}

function sheet() {
  const points = Array.from({ length: SHEET.height }, () => new Uint8Array(SHEET.width));
  const write = (text, left, top) => {
    Array.from(text).forEach((letter, n) => {
      if (letter === " ") return;
      if (!LETTERS[letter]) throw new Error(`no picture for the letter ${letter}`);
      LETTERS[letter].split(" ").forEach((row, y) => Array.from(row).forEach((point, x) => (points[top + y][left + n * 6 + x] = Number(point))));
    });
  };
  TEXTS.forEach((text, line) => write(text, 0, line * 8));
  // Each shape says which points of its 16 by 16 it covers.
  const shapes = {
    up: (x, y) => y >= 5 && y <= 10 && Math.abs(x - 7.5) <= y - 4,
    down: (x, y) => shapes.up(x, 15 - y),
    left: (x, y) => shapes.up(y, x),
    right: (x, y) => shapes.up(y, 15 - x),
    cross: (x, y) => x >= 3 && x <= 12 && (Math.abs(x - y) <= 0.5 || Math.abs(x + y - 15) <= 0.5),
    circle: (x, y) => Math.abs(Math.hypot(x - 7.5, y - 7.5) - 4.7) <= 0.6,
    square: (x, y) => Math.max(Math.abs(x - 7.5), Math.abs(y - 7.5)) === 4.5,
    triangle: (x, y) => (y === 12 && x >= 2 && x <= 13) || (y >= 3 && y < 12 && Math.abs(Math.abs(x - 7.5) - (y - 2) * 0.52) <= 0.5),
  };
  for (const [name, { width }] of Object.entries(BUTTONS)) {
    const { u, v } = pictureOf(name);
    const shape = shapes[name];
    if (!shape) write(name.toUpperCase(), u + ((width - name.length * 6 + 1) >> 1), v + 4);
    else for (let y = 0; y < 16; y++) for (let x = 0; x < 16; x++) if (shape(x, y)) points[v + y][u + x] = 1;
  }
  const words = [];
  for (const row of points) for (let x = 0; x < SHEET.width; x += 2) words.push(((row[x] && 0x7fff) | ((row[x + 1] && 0x7fff) << 16)) >>> 0);
  return words;
}

/**
 * What goes into the file: the title frame with its palette (PSF-4110), one icon
 * (PSF-4111), and a frame with a mark of our own and the place, which the program
 * fills in. Palette and icon are in the graphics chip's formats (psx-spx, "Texture
 * Palettes" and "Texture Bitmaps"): 5 bits a colour with red lowest, and the left one
 * of two pixels in the low half of a byte.
 */
function saveFile() {
  const bytes = new Uint8Array(384);
  const view = new DataView(bytes.buffer);
  const text = (offset, content) => bytes.set(new TextEncoder().encode(content), offset);
  text(0, "SC");
  bytes[2] = 0x11; // one icon
  // A choice: what this block number means is unsure (PSF-4110); the file has one block.
  bytes[3] = 1;
  text(4, "Pipit demo"); // single-byte letters are shown too (PSF-4113)
  view.setUint16(0x60 + 2, 0x7fff, true);
  view.setUint16(0x60 + 4, (MARK[0] >> 3) | ((MARK[1] >> 3) << 5) | ((MARK[2] >> 3) << 10), true);
  for (let y = 0; y < 16; y++) {
    for (let x = 0; x < 16; x++) {
      const ring = Math.max(Math.abs(x - 7.5), Math.abs(y - 7.5));
      bytes[0x80 + y * 8 + (x >> 1)] |= (ring < 4 ? 1 : ring < 6 ? 2 : 0) << (4 * (x & 1));
    }
  }
  text(0x100, "PIPT");
  return bytes;
}
/** Where the place is in the file. */
const PLACE = 0x104;

export function ps1SaveDemo() {
  const a = new Assembler();
  // Stack: 16 bytes the services may use for their four arguments (PSF-1102), then, at
  // 16, one value the program keeps over a call; 32 in all, as a round number.
  a.addiu(SP, SP, -32);
  a.li(IO, 0x1f801000); // the registers: graphics commands at 810h, control and status at 814h (psx-spx)

  a.la(LIST, "control");
  a.label("send control");
  a.lw(T0, 0, LIST);
  a.addiu(LIST, LIST, 4);
  a.sw(T0, 0x814, IO);
  a.li(T1, 0x03000000);
  a.bne(T0, T1, "send control");

  // Controllers and cards, with interrupts off meanwhile (PSF-2202, PSF-2203,
  // PSF-3201, PSF-3203, PSF-4201).
  a.addiu(A0, ZERO, 1);
  a.syscall();
  a.la(A0, "pad 1");
  a.addiu(A1, ZERO, 0x22);
  a.la(A2, "pad 2");
  a.addiu(A3, ZERO, 0x22);
  a.bios(0xb0, 0x12); // InitPAD2
  a.bios(0xb0, 0x13); // StartPAD2
  a.addiu(A0, ZERO, 1); // read the controllers along with the cards (PSF-4202)
  a.bios(0xb0, 0x4a); // InitCARD2
  a.bios(0xb0, 0x4b); // StartCARD2
  a.addiu(A0, ZERO, 2);
  a.syscall();
  a.bios(0xa0, 0x70); // _bu_init

  a.la(LIST, "setup");
  a.call("draw");

  // The save, if there is one.
  a.li(X, START.x);
  a.li(Y, START.y);
  a.addiu(SAVED_X, ZERO, -1);
  a.move(SAVED_Y, ZERO);
  a.move(STATUS, ZERO);
  a.move(HELD, ZERO);
  a.la(A0, "name");
  a.addiu(A1, ZERO, 1);
  a.bios(0xb0, 0x32); // open, to read (PSF-1802)
  a.addiu(T0, ZERO, -1);
  a.beq(V0, T0, "frame");
  a.move(LIST, V0);
  a.move(A0, V0);
  a.la(A1, "read here");
  a.addiu(A2, ZERO, 384);
  a.bios(0xb0, 0x34); // read (PSF-1804)
  a.sw(V0, 16, SP);
  a.move(A0, LIST);
  a.bios(0xb0, 0x36); // close (PSF-1806)
  a.addiu(STATUS, ZERO, FAILED);
  a.lw(T0, 16, SP);
  a.addiu(T1, ZERO, 384);
  a.bne(T0, T1, "frame");
  a.la(T2, "read here");
  a.lw(T0, 0x100, T2);
  a.li(T1, 0x54504950); // PIPT
  a.bne(T0, T1, "frame");
  a.lw(X, PLACE, T2);
  a.lw(Y, PLACE + 4, T2);
  a.move(SAVED_X, X);
  a.move(SAVED_Y, Y);
  a.addiu(STATUS, ZERO, FOUND);

  // Once a frame: when the BIOS has read the controllers again (PSF-2508).
  a.label("frame");
  a.la(T0, "pad 1");
  a.addiu(T1, ZERO, 0x55);
  a.sb(T1, 0, T0);
  a.label("wait");
  a.lbu(T2, 0, T0);
  a.beq(T2, T1, "wait");
  // The buttons held, 1 for held; none without a controller of 16 buttons. The buffer
  // has the status in byte 0, the identity in byte 1 and the buttons from byte 2
  // (PSF-3202); 41h is the digital pad (PSF-3103).
  a.move(T3, HELD);
  a.move(HELD, ZERO);
  a.bne(T2, ZERO, "buttons known");
  a.lbu(T1, 1, T0);
  a.addiu(T2, ZERO, 0x41);
  a.bne(T1, T2, "buttons known");
  a.lhu(HELD, 2, T0);
  a.xori(HELD, HELD, 0xffff);
  a.label("buttons known");
  // Cross, when it was not held before.
  a.xori(T3, T3, 0xffff);
  a.and(T3, T3, HELD);
  a.andi(T3, T3, 1 << BUTTONS.cross.bit);
  a.sw(T3, 16, SP);

  const move = (button, position, by, limit) => {
    a.andi(T0, HELD, 1 << BUTTONS[button].bit);
    a.beq(T0, ZERO, `not ${button}`);
    a.addiu(position, position, by);
    a.sltiu(T0, position, by > 0 ? limit + 1 : limit);
    a[by > 0 ? "bne" : "beq"](T0, ZERO, `not ${button}`);
    a.addiu(position, ZERO, limit);
    a.label(`not ${button}`);
  };
  move("left", X, -FIELD.step, FIELD.left);
  move("right", X, FIELD.step, FIELD.right);
  move("up", Y, -FIELD.step, FIELD.top);
  move("down", Y, FIELD.step, FIELD.bottom);

  a.la(LIST, "scene");
  a.call("draw");
  // The mark, then the square on top of it.
  a.sltiu(T0, SAVED_X, 320);
  a.beq(T0, ZERO, "no mark");
  a.li(A0, 0x60000000 | color(MARK));
  a.sll(A1, SAVED_Y, 16);
  a.or(A1, A1, SAVED_X);
  a.li(A2, at(FIELD.size, FIELD.size));
  a.call("draw a block");
  a.label("no mark");
  a.li(A0, 0x60ffffff);
  a.sll(A1, Y, 16);
  a.or(A1, A1, X);
  a.li(T0, at(FIELD.inset, FIELD.inset));
  a.addu(A1, A1, T0);
  a.li(A2, at(FIELD.size - 2 * FIELD.inset, FIELD.size - 2 * FIELD.inset));
  a.call("draw a block");

  // What the card did: the block and the line of the status.
  a.la(T0, "status colors");
  a.sll(T1, STATUS, 2);
  a.addu(T0, T0, T1);
  a.lw(A0, 0, T0);
  a.li(A1, at(CARD_BLOCK.x - 4, CARD_BLOCK.y - 4));
  a.li(A2, at(8, 8));
  a.call("draw a block");
  a.call("wait for the chip");
  a.li(T0, 0x65000000);
  a.sw(T0, 0x810, IO);
  a.li(T0, at(22, CARD_BLOCK.y - 4));
  a.sw(T0, 0x810, IO);
  a.sll(T0, STATUS, 11); // 8 rows further down in the sheet
  a.li(T1, (TEXTS.length - 4) * 8 * 256);
  a.addu(T0, T0, T1);
  a.sw(T0, 0x810, IO);
  a.li(T0, at(240, 8));
  a.sw(T0, 0x810, IO);

  // The buttons: a block, lit when held, and the picture on it.
  a.la(LIST, "buttons");
  a.label("next button");
  a.lw(T0, 0, LIST);
  a.beq(T0, ZERO, "buttons drawn");
  a.and(T0, T0, HELD);
  a.li(A0, 0x60000000 | color(DARK));
  a.beq(T0, ZERO, "button colour known");
  a.li(A0, 0x60000000 | color(LIT));
  a.label("button colour known");
  a.lw(A1, 4, LIST);
  a.lw(A2, 8, LIST);
  a.call("draw a block");
  a.li(T0, 0x65000000);
  a.sw(T0, 0x810, IO);
  a.lw(T0, 4, LIST);
  a.sw(T0, 0x810, IO);
  a.lw(T0, 12, LIST);
  a.sw(T0, 0x810, IO);
  a.lw(T0, 8, LIST);
  a.sw(T0, 0x810, IO);
  a.addiu(LIST, LIST, 16);
  a.go("next button");
  a.label("buttons drawn");

  a.lw(T0, 16, SP);
  a.beq(T0, ZERO, "frame");

  // Save: the file is made the first time, and written over after that (PSF-4203,
  // PSF-4227). The calls come back when the card has it (PSF-4206).
  a.la(T0, "save");
  a.sw(X, PLACE, T0);
  a.sw(Y, PLACE + 4, T0);
  a.addiu(STATUS, ZERO, FAILED);
  a.la(A0, "name");
  a.addiu(A1, ZERO, 2);
  a.bios(0xb0, 0x32); // open, to write
  a.addiu(T0, ZERO, -1);
  a.bne(V0, T0, "opened");
  a.la(A0, "name");
  a.li(A1, (1 << 16) | 0x202);
  a.bios(0xb0, 0x32); // open, a new file of one block
  a.addiu(T0, ZERO, -1);
  a.beq(V0, T0, "frame");
  a.label("opened");
  a.move(LIST, V0);
  a.move(A0, V0);
  a.la(A1, "save");
  a.addiu(A2, ZERO, 384);
  a.bios(0xb0, 0x35); // write (PSF-1805)
  a.sw(V0, 16, SP);
  a.move(A0, LIST);
  a.bios(0xb0, 0x36); // close (PSF-1806)
  a.lw(T0, 16, SP);
  a.addiu(T1, ZERO, 384);
  a.bne(T0, T1, "frame");
  a.addiu(STATUS, ZERO, SAVED);
  a.move(SAVED_X, X);
  a.move(SAVED_Y, Y);
  a.go("frame");

  // Waits until the graphics chip takes a command: bit 26 of its status (psx-spx, "GPU
  // status register").
  a.label("wait for the chip");
  a.lw(T0, 0x814, IO);
  a.li(T1, 1 << 26);
  a.and(T0, T0, T1);
  a.beq(T0, ZERO, "wait for the chip");
  a.jr(RA);
  // The three words in A0 to A2.
  a.label("draw a block");
  a.lw(T0, 0x814, IO);
  a.li(T1, 1 << 26);
  a.and(T0, T0, T1);
  a.beq(T0, ZERO, "draw a block");
  a.sw(A0, 0x810, IO);
  a.sw(A1, 0x810, IO);
  a.sw(A2, 0x810, IO);
  a.jr(RA);
  // Packets, each after its number of words; 0 ends the list.
  a.label("draw");
  a.lw(T3, 0, LIST);
  a.addiu(LIST, LIST, 4);
  a.beq(T3, ZERO, "drawn");
  a.label("ready");
  a.lw(T0, 0x814, IO);
  a.li(T1, 1 << 26);
  a.and(T0, T0, T1);
  a.beq(T0, ZERO, "ready");
  a.label("word");
  a.lw(T0, 0, LIST);
  a.addiu(LIST, LIST, 4);
  a.sw(T0, 0x810, IO);
  a.addiu(T3, T3, -1);
  a.bne(T3, ZERO, "word");
  a.go("draw");
  a.label("drawn");
  a.jr(RA);

  const packets = (list) => [...list.flatMap((words) => [words.length, ...words]), 0];
  // Reset, 320 by 240 at 60 frames a second, the shown area, screen on. The area is
  // psx-spx's for a full NTSC picture ("GP1(06h)", "GP1(07h)"): from 260h, 8 clocks a
  // pixel, and 240 lines from 10h, which is 88h - 240 / 2.
  a.data("control", [0x00000000, 0x08000001, 0x05000000, 0x06000000 | 0x260 | ((0x260 + 320 * 8) << 12), 0x07000000 | 0x10 | ((0x10 + 240) << 10), 0x03000000]);
  // The sheet into video memory (A0h), then the drawing settings (E1h to E6h).
  a.data("setup", packets([
    [0xa0000000, at(SHEET.x, 0), at(SHEET.width, SHEET.height), ...sheet()],
    [0xe1000000 | (SHEET.x / 64) | (2 << 7) | (1 << 10)], // the sheet's page, 15 bits a point (2 at bit 7); drawing on the shown picture allowed
    [0xe2000000],
    [0xe3000000],
    [0xe4000000 | 319 | (239 << 10)],
    [0xe5000000],
    [0xe6000000],
  ]));
  const cross = pictureOf("cross");
  a.data("scene", packets([
    [0x02000000 | color([24, 24, 56]), at(0, 0), at(320, 240)],
    block([8, 8, 24], FIELD.left, FIELD.top, FIELD.right + FIELD.size - FIELD.left, FIELD.bottom + FIELD.size - FIELD.top),
    piece(8, 4, 0, 0, 240, 8),
    piece(8, 14, 0, 8, 240, 8),
    // 13 of its 16 rows: the shape ends in the last of them, and the field starts just below.
    piece(8 + GAP_FOR_CROSS * 6 - 8, 10, cross.u, cross.v, 16, 13),
  ]));
  const card = CARD_BLOCK.colors;
  a.data("status colors", [card.none, card.found, card.saved, card.failed].map((rgb) => 0x60000000 | color(rgb)));
  a.data("buttons", [
    ...Object.entries(BUTTONS).flatMap(([name, { bit, x, y, width }]) => {
      const { u, v } = pictureOf(name);
      return [1 << bit, at(x, y), at(width, 16), u | (v << 8)];
    }),
    0,
  ]);
  // The card in the first slot (PSF-1712).
  a.bytes("name", `bu00:${SAVE_NAME}`);
  a.bytes("save", saveFile());
  // 22h bytes each, as InitPAD2 asks (PSF-3201), filled up to whole words.
  a.bytes("pad 1", new Uint8Array(0x24));
  a.bytes("pad 2", new Uint8Array(0x24));
  a.bytes("read here", new Uint8Array(384));
  return programFile(a.finish());
}
