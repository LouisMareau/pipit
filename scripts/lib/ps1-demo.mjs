// Pipit's own PlayStation program, for the web check and for screenshots: no
// compiler, and nothing binary in the project. `ps1Demo()` returns the bytes of
// a program file (`PS-X EXE`).
//
// It draws a shaded triangle, flat blocks, a repeated 16 x 16 pattern it uploads
// itself, and a white square that moves one pixel to the right in every frame
// (back to the left edge after 256), so the pace can be read off the picture.
// It uses no BIOS and no interrupt handler. Registers and commands are psx-spx's.

const LOAD = 0x80010000;
/** The row the moving square starts at, and its size; nothing else is drawn on its rows. */
export const SQUARE = { y: 200, size: 16, wrap: 256 };
/** The block that tells the two rates apart: where a pixel of it is, and its colours (red, green, blue). */
export const RATE_BLOCK = { x: 280, y: 40, colors: { 60: [48, 200, 96], 50: [240, 144, 32] } };

// Processor registers.
const [ZERO, T0, T1, T2, T3, T4] = [0, 8, 9, 10, 11, 12];
const [IO, LIST, X, FRAMES] = [16, 17, 18, 19]; // s0 to s3

/** Encodes instructions one after another, with labels to jump to. */
class Assembler {
  words = [];
  #labels = new Map();
  #fixes = [];

  label(name) {
    this.#labels.set(name, this.words.length);
  }
  #immediate(op, rs, rt, value) {
    this.words.push(((op << 26) | (rs << 21) | (rt << 16) | (value & 0xffff)) >>> 0);
  }
  nop() {
    this.words.push(0);
  }
  /** Puts a 32-bit number in a register. */
  li(rt, value) {
    this.#immediate(0x0f, 0, rt, value >>> 16); // lui
    this.#immediate(0x0d, rt, rt, value); // ori
  }
  addiu(rt, rs, value) {
    this.#immediate(0x09, rs, rt, value);
  }
  andi(rt, rs, value) {
    this.#immediate(0x0c, rs, rt, value);
  }
  and(rd, rs, rt) {
    this.words.push(((rs << 21) | (rt << 16) | (rd << 11) | 0x24) >>> 0);
  }
  or(rd, rs, rt) {
    this.words.push(((rs << 21) | (rt << 16) | (rd << 11) | 0x25) >>> 0);
  }
  /** Loads a word, and waits the one instruction it takes to arrive. */
  lw(rt, offset, base) {
    this.#immediate(0x23, base, rt, offset);
    this.nop();
  }
  sw(rt, offset, base) {
    this.#immediate(0x2b, base, rt, offset);
  }
  // Branches, each with nothing in the instruction after it, which runs too.
  beq(rs, rt, label) {
    this.#branch(0x04, rs, rt, label);
  }
  bne(rs, rt, label) {
    this.#branch(0x05, rs, rt, label);
  }
  #branch(op, rs, rt, label) {
    this.#fixes.push([this.words.length, label]);
    this.#immediate(op, rs, rt, 0);
    this.nop();
  }
  jr(rs) {
    this.words.push(((rs << 21) | 0x08) >>> 0);
    this.nop();
  }
  finish() {
    for (const [at, label] of this.#fixes) this.words[at] |= (this.#labels.get(label) - at - 1) & 0xffff;
    return this.words;
  }
}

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
 * it calls, after that many frames, a BIOS function no console has.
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
  // The lists follow the code, whose length is known once it is written.
  const listAt = a.words.length;
  a.li(LIST, 0);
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
  const sceneAt = a.words.length;
  a.li(LIST, 0);
  a.addiu(FRAMES, FRAMES, 1);
  a.li(T4, stopAfter || 0xffffffff);
  a.bne(FRAMES, T4, "packet");
  a.addiu(T1, ZERO, 0xff);
  a.li(T0, 0xa0);
  a.jr(T0);

  const code = a.finish();
  const packets = (list) => list.flatMap((words) => [words.length, ...words]);
  const lists = [...control, ...packets(setup), ...packets(scene), 0];
  const address = (index) => LOAD + (code.length + index) * 4;
  const patch = (at, value) => {
    code[at] |= value >>> 16;
    code[at + 1] |= value & 0xffff;
  };
  patch(listAt, address(0));
  patch(sceneAt, address(control.length + packets(setup).length));

  const body = [...code, ...lists];
  const size = Math.ceil((body.length * 4) / 2048) * 2048;
  const file = new Uint8Array(2048 + size);
  const view = new DataView(file.buffer);
  file.set(new TextEncoder().encode("PS-X EXE"));
  view.setUint32(0x10, LOAD, true); // where it starts
  view.setUint32(0x18, LOAD, true); // where it is loaded
  view.setUint32(0x1c, size, true);
  view.setUint32(0x30, 0x801ffff0, true); // the stack
  body.forEach((word, i) => view.setUint32(2048 + i * 4, word, true));
  return file;
}
