// Writes PlayStation program files (`PS-X EXE`) without a compiler, for Pipit's
// own programs (ps1-demo.mjs, ps1-cube.mjs): the same bytes everywhere, and
// nothing binary in the project. Encodings are psx-spx's.

const LOAD = 0x80010000;

/** Encodes instructions one after another, with labels to jump to and to load. */
export class Assembler {
  words = [];
  #labels = new Map();
  #branches = [];
  #addresses = [];
  #pointers = [];

  label(name) {
    this.#labels.set(name, this.words.length);
  }
  /** Puts numbers after the code. */
  data(words) {
    for (const word of words) this.words.push(word >>> 0);
  }
  /** Puts the address of a label after the code. */
  address(label) {
    this.#pointers.push([this.words.length, label]);
    this.words.push(0);
  }
  #immediate(op, rs, rt, value) {
    this.words.push(((op << 26) | (rs << 21) | (rt << 16) | (value & 0xffff)) >>> 0);
  }
  #register(rs, rt, rd, shift, op) {
    this.words.push(((rs << 21) | (rt << 16) | (rd << 11) | (shift << 6) | op) >>> 0);
  }
  nop() {
    this.words.push(0);
  }
  /** Puts a 32-bit number in a register. */
  li(rt, value) {
    this.#immediate(0x0f, 0, rt, value >>> 16); // lui
    this.#immediate(0x0d, rt, rt, value); // ori
  }
  /** Puts the address of a label in a register. */
  la(rt, label) {
    this.#addresses.push([this.words.length, label]);
    this.li(rt, 0);
  }
  addiu(rt, rs, value) {
    this.#immediate(0x09, rs, rt, value);
  }
  andi(rt, rs, value) {
    this.#immediate(0x0c, rs, rt, value);
  }
  sll(rd, rt, shift) {
    this.#register(0, rt, rd, shift, 0x00);
  }
  srl(rd, rt, shift) {
    this.#register(0, rt, rd, shift, 0x02);
  }
  sra(rd, rt, shift) {
    this.#register(0, rt, rd, shift, 0x03);
  }
  addu(rd, rs, rt) {
    this.#register(rs, rt, rd, 0, 0x21);
  }
  subu(rd, rs, rt) {
    this.#register(rs, rt, rd, 0, 0x23);
  }
  and(rd, rs, rt) {
    this.#register(rs, rt, rd, 0, 0x24);
  }
  or(rd, rs, rt) {
    this.#register(rs, rt, rd, 0, 0x25);
  }
  xor(rd, rs, rt) {
    this.#register(rs, rt, rd, 0, 0x26);
  }
  /** 1 if `rs` is below `rt`, with their signs, otherwise 0. */
  slt(rd, rs, rt) {
    this.#register(rs, rt, rd, 0, 0x2a);
  }
  /** Multiplies, which takes 6 to 13 cycles; `mflo` waits for the rest of them. */
  mult(rs, rt) {
    this.#register(rs, rt, 0, 0, 0x18);
  }
  /** The lower half of the product. */
  mflo(rd) {
    this.#register(0, 0, rd, 0, 0x12);
  }
  /** Loads a word, and waits the one instruction it takes to arrive. */
  lw(rt, offset, base) {
    this.#immediate(0x23, base, rt, offset);
    this.nop();
  }
  sw(rt, offset, base) {
    this.#immediate(0x2b, base, rt, offset);
  }

  // The 3D unit, coprocessor 2. What it is given needs up to two more
  // instructions to arrive before a command may use it: put `nop`s there.
  /** Moves a register to one of its data registers. */
  mtc2(rt, data) {
    this.#register((0x12 << 5) | 0x04, rt, data, 0, 0);
  }
  /** Moves a register to one of its control registers. */
  ctc2(rt, control) {
    this.#register((0x12 << 5) | 0x06, rt, control, 0, 0);
  }
  /** Reads a data register once the running command is done, and waits for it to arrive. */
  mfc2(rt, data) {
    this.#register(0x12 << 5, rt, data, 0, 0);
    this.nop();
  }
  lwc2(data, offset, base) {
    this.#immediate(0x32, base, data, offset);
  }
  swc2(data, offset, base) {
    this.#immediate(0x3a, base, data, offset);
  }
  /** Starts a command, once the one before is done. */
  gte(command) {
    this.words.push((0x4a000000 | command) >>> 0);
  }

  // Branches, each with nothing in the instruction after it, which runs too.
  beq(rs, rt, label) {
    this.#branch(0x04, rs, rt, label);
  }
  bne(rs, rt, label) {
    this.#branch(0x05, rs, rt, label);
  }
  /** Jumps if a number is not above 0. */
  blez(rs, label) {
    this.#branch(0x06, rs, 0, label);
  }
  #branch(op, rs, rt, label) {
    this.#branches.push([this.words.length, label]);
    this.#immediate(op, rs, rt, 0);
    this.nop();
  }
  jr(rs) {
    this.#register(rs, 0, 0, 0, 0x08);
    this.nop();
  }

  #place(label) {
    const place = this.#labels.get(label);
    if (place === undefined) throw new Error(`no label ${label}`);
    return place;
  }

  /** The bytes of a program file that starts at the first instruction. */
  finish() {
    const words = [...this.words];
    for (const [at, label] of this.#branches) words[at] |= (this.#place(label) - at - 1) & 0xffff;
    for (const [at, label] of this.#addresses) {
      const address = LOAD + this.#place(label) * 4;
      words[at] |= address >>> 16;
      words[at + 1] |= address & 0xffff;
    }
    for (const [at, label] of this.#pointers) words[at] = LOAD + this.#place(label) * 4;
    const size = Math.ceil((words.length * 4) / 2048) * 2048;
    const file = new Uint8Array(2048 + size);
    const view = new DataView(file.buffer);
    file.set(new TextEncoder().encode("PS-X EXE"));
    view.setUint32(0x10, LOAD, true); // where it starts
    view.setUint32(0x18, LOAD, true); // where it is loaded
    view.setUint32(0x1c, size, true);
    view.setUint32(0x30, 0x801ffff0, true); // the stack
    words.forEach((word, i) => view.setUint32(2048 + i * 4, word, true));
    return file;
  }
}

/** A colour (red, green, blue) as the graphics chip takes it. */
export const color = ([red, green, blue]) => red | (green << 8) | (blue << 16);
/** A place or a size on the screen, or any two 16-bit numbers in a word. */
export const at = (x, y) => ((x & 0xffff) | (y << 16)) >>> 0;
