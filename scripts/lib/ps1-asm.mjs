// A small MIPS assembler for Pipit's own PlayStation programs (ps1-demo.mjs,
// ps1-save-demo.mjs, ps1-cube.mjs and ps1-scene.mjs): no compiler, the same bytes
// everywhere, and nothing binary in the project.
// Instructions are encoded as IDT's software reference guide says, those of the 3D
// unit as psx-spx does, and the program file is laid out as facts PSF-1007 and
// PSF-1008 say (docs/ps1-bios).

/**
 * Where the programs are loaded and start: the first address a program may use
 * (PSF-1017), in the cached view of RAM at 80000000h (psx-spx, "Memory Map").
 */
export const LOAD = 0x80010000;

/** The processor's registers, by their usual names. */
export const REG = {
  ZERO: 0, V0: 2, A0: 4, A1: 5, A2: 6, A3: 7,
  T0: 8, T1: 9, T2: 10, T3: 11, T4: 12, T5: 13, T6: 14, T7: 15,
  S0: 16, S1: 17, S2: 18, S3: 19, S4: 20, S5: 21, S6: 22, S7: 23,
  SP: 29, RA: 31,
};

/** Encodes instructions one after another, with labels to jump to and to load. */
export class Assembler {
  words = [];
  #labels = new Map();
  #fixes = [];
  #addresses = [];
  #pointers = [];

  label(name) {
    if (this.#labels.has(name)) throw new Error(`the label "${name}" is there twice`);
    this.#labels.set(name, this.words.length);
  }
  #immediate(op, rs, rt, value) {
    this.words.push(((op << 26) | (rs << 21) | (rt << 16) | (value & 0xffff)) >>> 0);
  }
  #register(code, rd, rs, rt, shift = 0) {
    this.words.push(((rs << 21) | (rt << 16) | (rd << 11) | (shift << 6) | code) >>> 0);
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
  move(rd, rs) {
    this.or(rd, rs, 0);
  }
  addiu(rt, rs, value) {
    this.#immediate(0x09, rs, rt, value);
  }
  /** 1 when `rs`, taken as unsigned, is below `value`, otherwise 0. */
  sltiu(rt, rs, value) {
    this.#immediate(0x0b, rs, rt, value);
  }
  andi(rt, rs, value) {
    this.#immediate(0x0c, rs, rt, value);
  }
  xori(rt, rs, value) {
    this.#immediate(0x0e, rs, rt, value);
  }
  and(rd, rs, rt) {
    this.#register(0x24, rd, rs, rt);
  }
  or(rd, rs, rt) {
    this.#register(0x25, rd, rs, rt);
  }
  addu(rd, rs, rt) {
    this.#register(0x21, rd, rs, rt);
  }
  subu(rd, rs, rt) {
    this.#register(0x23, rd, rs, rt);
  }
  xor(rd, rs, rt) {
    this.#register(0x26, rd, rs, rt);
  }
  /** 1 if `rs` is below `rt`, with their signs, otherwise 0. */
  slt(rd, rs, rt) {
    this.#register(0x2a, rd, rs, rt);
  }
  sll(rd, rt, shift) {
    this.#register(0x00, rd, 0, rt, shift);
  }
  srl(rd, rt, shift) {
    this.#register(0x02, rd, 0, rt, shift);
  }
  sra(rd, rt, shift) {
    this.#register(0x03, rd, 0, rt, shift);
  }
  /** Multiplies, which takes 6 to 13 cycles (psx-spx); `mflo` waits for the rest of them. */
  mult(rs, rt) {
    this.#register(0x18, 0, rs, rt);
  }
  /** The lower half of the product. */
  mflo(rd) {
    this.#register(0x12, rd, 0, 0);
  }
  // Loads, each waiting the one instruction it takes to arrive.
  lw(rt, offset, base) {
    this.#immediate(0x23, base, rt, offset);
    this.nop();
  }
  lbu(rt, offset, base) {
    this.#immediate(0x24, base, rt, offset);
    this.nop();
  }
  lhu(rt, offset, base) {
    this.#immediate(0x25, base, rt, offset);
    this.nop();
  }
  sw(rt, offset, base) {
    this.#immediate(0x2b, base, rt, offset);
  }
  sb(rt, offset, base) {
    this.#immediate(0x28, base, rt, offset);
  }

  // The 3D unit, coprocessor 2. What it is given needs up to two more
  // instructions to arrive before a command may use it (nugget `write-to-use`,
  // measured on consoles): put `nop`s there.
  /** Moves a register to one of its data registers. */
  mtc2(rt, data) {
    this.#register(0, data, (0x12 << 5) | 0x04, rt);
  }
  /** Moves a register to one of its control registers. */
  ctc2(rt, control) {
    this.#register(0, control, (0x12 << 5) | 0x06, rt);
  }
  /** Reads a data register once the running command is done, and waits for it to arrive. */
  mfc2(rt, data) {
    this.#register(0, data, 0x12 << 5, rt);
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

  // Branches and jumps, each with nothing in the instruction after it, which runs too.
  beq(rs, rt, label) {
    this.#branch(0x04, rs, rt, label);
  }
  bne(rs, rt, label) {
    this.#branch(0x05, rs, rt, label);
  }
  /** Branches if a number is not above 0. */
  blez(rs, label) {
    this.#branch(0x06, rs, 0, label);
  }
  /** Branches always. */
  go(label) {
    this.beq(0, 0, label);
  }
  /** Calls a routine of the program; it comes back with `jr(RA)`. */
  call(label) {
    this.la(REG.T7, label);
    this.jalr(REG.T7);
  }
  #branch(op, rs, rt, label) {
    this.#fixes.push([this.words.length, label]);
    this.#immediate(op, rs, rt, 0);
    this.nop();
  }
  jr(rs) {
    this.#register(0x08, 0, rs, 0);
    this.nop();
  }
  jalr(rs) {
    this.#register(0x09, REG.RA, rs, 0);
    this.nop();
  }
  syscall() {
    this.words.push(0x0c);
  }
  /** Asks the BIOS for `number`, in register 9, of the table at `table`: A0h, B0h or C0h (PSF-1101). */
  bios(table, number) {
    this.addiu(REG.T1, 0, number);
    this.addiu(REG.T2, 0, table);
    this.jalr(REG.T2);
  }
  // Data, at a label of its own.
  data(name, words) {
    this.label(name);
    this.numbers(words);
  }
  /** More data, behind what is there. */
  numbers(words) {
    for (const word of words) this.words.push(word >>> 0);
  }
  /** The address of a label as data. */
  address(label) {
    this.#pointers.push([this.words.length, label]);
    this.words.push(0);
  }
  /** Bytes, or a text with the zero that ends it, filled up to whole words. */
  bytes(name, content) {
    const bytes = typeof content === "string" ? [...new TextEncoder().encode(content), 0] : content;
    const words = [];
    for (let i = 0; i < bytes.length; i++) words[i >> 2] = (words[i >> 2] ?? 0) | (bytes[i] << (8 * (i % 4)));
    this.data(name, words);
  }
  #place(label) {
    const place = this.#labels.get(label);
    if (place === undefined) throw new Error(`no label "${label}"`);
    return place;
  }
  finish() {
    for (const [at, label] of this.#fixes) {
      const distance = this.#place(label) - at - 1;
      if (Math.abs(distance) > 0x7fff) throw new Error(`"${label}" is too far away`);
      this.words[at] |= distance & 0xffff;
    }
    for (const [at, label] of this.#addresses) {
      const address = LOAD + this.#place(label) * 4;
      this.words[at] |= address >>> 16;
      this.words[at + 1] |= address & 0xffff;
    }
    for (const [at, label] of this.#pointers) this.words[at] = LOAD + this.#place(label) * 4;
    return this.words;
  }
}

/**
 * The program file (`PS-X EXE`) that holds these words and starts at the first. The
 * stack is Pipit's own choice: it grows down from the end of the 2 MB of RAM, as far from
 * the program as it can be, less 16 bytes so that nothing at its top is past the end.
 */
export function programFile(words, stack = 0x801ffff0) {
  const size = Math.ceil((words.length * 4) / 2048) * 2048;
  const file = new Uint8Array(2048 + size);
  const view = new DataView(file.buffer);
  file.set(new TextEncoder().encode("PS-X EXE"));
  view.setUint32(0x10, LOAD, true); // where it starts
  view.setUint32(0x18, LOAD, true); // where it is loaded
  view.setUint32(0x1c, size, true);
  view.setUint32(0x30, stack, true);
  words.forEach((word, i) => view.setUint32(2048 + i * 4, word, true));
  return file;
}

/** A colour (red, green, blue) as the graphics chip takes it. */
export const color = ([red, green, blue]) => red | (green << 8) | (blue << 16);
/** A place or a size on the screen, or any two 16-bit numbers in a word. */
export const at = (x, y) => ((x & 0xffff) | (y << 16)) >>> 0;
