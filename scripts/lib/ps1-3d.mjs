// What Pipit's own 3D programs for PlayStation share (ps1-cube.mjs,
// ps1-scene.mjs): the numbers of the 3D unit's registers and commands, matrices
// in its form, and pieces of program. Numbers are psx-spx's.

import { at } from "./ps1-assembler.mjs";

export const ONE = 4096; // 1.0 in the 3D unit's matrices and normals

// Data registers, the first control register of each group, commands.
export const [VXY, VZ] = [[0, 2, 4], [1, 3, 5]];
export const [RGBC, OTZ, IR1, SXY0, RGB0, RGB2, MAC0] = [6, 7, 9, 12, 20, 22, 24];
export const [ROTATION, MOVE, LIGHTS, AMBIENT, LIGHT_COLORS, FAR_COLOR] = [0, 5, 8, 13, 16, 21];
export const [OFFSET_X, OFFSET_Y, PLANE, FOG_SLOPE, FOG_START, ZSF3] = [24, 25, 26, 27, 28, 29];
const [SF, LM] = [1 << 19, 1 << 10];
export const [RTPT, NCLIP, AVSZ3, NCCS, NCDT] = [0x30 | SF, 0x06, 0x2d, 0x1b | SF | LM, 0x16 | SF | LM];
/** Matrix (0 rotation, 1 lights) times vector 0, 1 or 2, with nothing added. */
export const MVMVA = (matrix, vector) => 0x12 | SF | (matrix << 17) | (vector << 15) | (3 << 13);

export const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const minus = (a, b) => a.map((v, i) => v - b[i]);
export const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const unit = (v) => v.map((x) => x / Math.hypot(...v));
export const times = (a, b) => a.map((row) => [0, 1, 2].map((i) => dot(row, b.map((r) => r[i]))));
export const fixed = (x) => Math.round(x * ONE);
/** A matrix as its five control registers take it. */
export const packed = (matrix) => {
  const m = matrix.flat().map(fixed);
  return [at(m[0], m[1]), at(m[2], m[3]), at(m[4], m[5]), at(m[6], m[7]), at(m[8], 0)];
};
/** A turn about the axis to the right. */
export const leaning = (degrees) => {
  const [sin, cos] = [Math.sin((degrees * Math.PI) / 180), Math.cos((degrees * Math.PI) / 180)];
  return [[1, 0, 0], [0, cos, -sin], [0, sin, cos]];
};

/**
 * Pieces of program for the assembler `a`. `IO` is the register that holds
 * 1F801000h; they use t0 and t1.
 */
export function pieces(a, IO) {
  const [ZERO, T0, T1] = [0, 8, 9];
  const RUNNING = 1 << 24; // of a transfer
  const store = (value, offset) => {
    a.li(T0, value);
    a.sw(T0, offset, IO);
  };
  /** Waits until some bits of a register of the console are all set. */
  const wait = (name, offset, bits) => {
    a.label(name);
    a.lw(T0, offset, IO);
    a.li(T1, bits);
    a.and(T0, T0, T1);
    a.bne(T0, T1, name);
  };
  const waitClear = (name, offset, bits) => {
    a.label(name);
    a.lw(T0, offset, IO);
    a.li(T1, bits);
    a.and(T0, T0, T1);
    a.bne(T0, ZERO, name);
  };
  return {
    /** No interrupts; the graphics chip: reset, 320 x 240 at 60 Hz, takes transfers; channels 2 and 6 on. */
    start() {
      a.sw(ZERO, 0x074, IO);
      for (const word of [0x00000000, 0x08000001, 0x06000000 | 0x260 | ((0x260 + 320 * 8) << 12), 0x07000000 | 0x10 | ((0x10 + 240) << 10), 0x04000002]) store(word, 0x814);
      store(0x0f654b21, 0x0f0);
    },
    /** Sets control registers of the 3D unit from `first` on. */
    control: (first, values) =>
      values.forEach((value, i) => {
        a.li(T0, value);
        a.ctc2(T0, first + i);
      }),
    /** Waits for the next vertical blank: its bit in the interrupt status, then cleared. */
    blank(name) {
      wait(name, 0x070, 1);
      a.addiu(T0, ZERO, -2);
      a.sw(T0, 0x070, IO);
    },
    /** Puts the vectors 0 to 2 there that turn by an angle: sine in t1, cosine in t2. */
    angle() {
      const [T2, T3] = [10, 11];
      a.subu(T3, ZERO, T1);
      a.andi(T0, T2, 0xffff);
      a.mtc2(T0, VXY[0]);
      a.mtc2(T3, VZ[0]);
      a.li(T0, at(0, ONE));
      a.mtc2(T0, VXY[1]);
      a.mtc2(ZERO, VZ[1]);
      a.andi(T0, T1, 0xffff);
      a.mtc2(T0, VXY[2]);
      a.mtc2(T2, VZ[2]);
    },
    /** Turns the matrix in a slot of the 3D unit by those vectors, with the help of nine registers. */
    turn(slot, columns) {
      a.nop();
      a.nop();
      for (const vector of [0, 1, 2]) {
        a.gte(MVMVA(slot, vector));
        for (const row of [0, 1, 2]) a.mfc2(columns[row * 3 + vector], IR1 + row);
      }
      // Two numbers to a register, row after row.
      for (let i = 0; i < 9; i += 2) {
        a.andi(T0, columns[i], 0xffff);
        if (i < 8) {
          a.sll(T1, columns[i + 1], 16);
          a.or(T0, T0, T1);
        }
        a.ctc2(T0, [ROTATION, LIGHTS][slot] + i / 2);
      }
    },
    /** Starts to empty an ordering table whose last entry's address is in t0. */
    clearTable(entries) {
      a.sw(T0, 0x0e0, IO);
      store(entries, 0x0e4);
      store(0x11000002, 0x0e8);
      waitClear("clearing", 0x0e8, RUNNING);
    },
    /** Sends the list that starts at the address in t0. */
    send() {
      a.sw(T0, 0x0a0, IO);
      a.sw(ZERO, 0x0a4, IO);
      store(0x01000401, 0x0a8);
    },
    /** Waits until a list is sent and drawn. */
    drawn() {
      waitClear("sending", 0x0a8, RUNNING);
      wait("drawing", 0x814, 1 << 26);
    },
  };
}
