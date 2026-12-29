// Pipit's own turning 3D model for PlayStation, for the web check and for
// screenshots, made without a compiler (ps1-assembler.mjs). `ps1Cube()` returns
// the bytes of a program file.
//
// A cut gem with a small stone circling it, all of flat triangles in three
// lights. The 3D unit turns, projects and lights them; an ordering table puts
// the far ones first, which matters when the stone passes behind the gem; and
// two pictures take turns, one shown while the other is drawn. It uses no BIOS
// and no interrupt handler. Registers and commands are psx-spx's.

import {
  AMBIENT, AVSZ3, cross, dot, fixed, leaning, LIGHT_COLORS, LIGHTS, MAC0, minus, MOVE, NCCS, NCLIP, OFFSET_X, OFFSET_Y, OTZ, packed, pieces, PLANE,
  RGB2, RGBC, ROTATION, RTPT, SXY0, times, unit, VXY, VZ, ZSF3,
} from "./ps1-3d.mjs";
import { Assembler, at, color } from "./ps1-assembler.mjs";

/** Angles in a full turn, and how many pass in a frame: one turn in 256 frames. */
const TURN = 1024;
const STEP = 4;
/** Ordering table entries. A triangle's is its distance / 8, which stays between 75 and 175. */
const ENTRIES = 256;
const DISTANCE = 1000;
/** The words of a face: three corners of two words each, its normal in two, its colour. */
const FACE_WORDS = 9;
/** Free memory after the program: the ordering table, then the triangles of a picture. */
const TABLE = 0x80100000;
const TRIANGLES = 0x80101000;

// Processor registers.
const [ZERO, T0, T1, T2] = [0, 8, 9, 10];
const COLUMNS = [2, 3, 4, 5, 6, 7, 12, 13, 14]; // nine more, for a matrix
const [IO, FACE, PACKET, FRAMES, ORDER, LEFT, ANGLE, SINES] = [16, 17, 18, 19, 20, 21, 22, 23]; // s0 to s7
const [MASK, BACK] = [24, 25];

/**
 * The faces of a solid without hollows around `middle`: triangles of corners, each
 * with its colour. x is to the right, y down and z away.
 */
function solid(middle, triangles) {
  return triangles.flatMap(([corners, rgb]) => {
    let [a, b, c] = corners.map((corner) => corner.map((v, i) => Math.round(v + middle[i])));
    let normal = unit(cross(minus(b, a), minus(c, a)));
    // Clockwise seen from outside, which is how NCLIP tells front from back.
    if (dot(normal, minus(a, middle)) > 0) [b, c] = [c, b];
    else normal = normal.map((v) => -v);
    const n = normal.map(fixed);
    return [...[a, b, c].flatMap(([x, y, z]) => [at(x, y), at(z, 0)]), at(n[0], n[1]), at(n[2], 0), (0x20000000 | color(rgb)) >>> 0];
  });
}

/** The gem, 22 faces: a flat top, a band of twelve and six that meet below. */
function gem() {
  const ring = (radius, y, turn) =>
    Array.from({ length: 6 }, (_, i) => {
      const angle = ((i + turn) * Math.PI) / 3;
      return [radius * Math.cos(angle), y, radius * Math.sin(angle)];
    });
  const [top, wide, tip] = [ring(135, -145, 0), ring(230, -50, 0.5), [0, 150, 0]];
  const [flat, light, dark, below] = [[190, 240, 235], [90, 220, 205], [30, 150, 175], [[70, 90, 220], [130, 70, 215]]];
  const next = (i) => (i + 1) % 6;
  return solid([0, 0, 0], [
    ...[1, 2, 3, 4].map((i) => [[top[0], top[i], top[i + 1]], flat]),
    ...top.flatMap((corner, i) => [
      [[corner, top[next(i)], wide[i]], light],
      [[wide[i], wide[next(i)], top[next(i)]], dark],
    ]),
    ...wide.map((corner, i) => [[corner, wide[next(i)], tip], below[i % 2]]),
  ]);
}

/** The small stone, 8 faces. */
function stone() {
  const [r, h] = [38, 56];
  const around = [[r, 0, 0], [0, 0, r], [-r, 0, 0], [0, 0, -r]];
  return solid([330, 0, 0], around.flatMap((corner, i) => [[0, -h, 0], [0, h, 0]].map((tip) => [[corner, around[(i + 1) % 4], tip], [250, 160, 50]])));
}

/**
 * The program: 60 pictures a second (NTSC), 320 x 240. With `stopAfter` it calls,
 * once that many pictures were shown, a BIOS function no console has.
 */
export function ps1Cube({ stopAfter = 0 } = {}) {
  const faces = [...gem(), ...stone()];
  // Seen a little from above.
  const tilt = leaning(20);
  // The directions to a main light, a faint one from the right, and the viewer.
  const lights = [unit([-0.5, -0.8, -0.6]), unit([0.9, 0.2, -0.4]), [0, 0, -1]];
  // What each adds to red, green and blue.
  const lightColors = [[0.75, 0.1, 0.25], [0.72, 0.15, 0.25], [0.66, 0.3, 0.25]];

  const a = new Assembler();
  const { angle, blank, clearTable, control, drawn, send, start, turn } = pieces(a, IO);
  a.li(IO, 0x1f801000);
  start();
  control(MOVE, [0, 0, DISTANCE]);
  control(AMBIENT, [0.16, 0.16, 0.24].map(fixed));
  control(LIGHT_COLORS, packed(lightColors));
  control(OFFSET_X, [160 << 16]);
  control(OFFSET_Y, [120 << 16]);
  control(PLANE, [360]);
  control(ZSF3, [fixed(1 / 3 / 8)]);
  a.la(SINES, "sines");
  a.li(MASK, 0x00ffffff);
  a.li(ORDER, TABLE);
  a.or(ANGLE, ZERO, ZERO);
  a.or(FRAMES, ZERO, ZERO);
  a.la(BACK, "even");

  a.label("frame");
  // The angle's sine and cosine, as the columns of a turn about the upright axis.
  a.sll(T0, ANGLE, 2);
  a.addu(T0, T0, SINES);
  a.lw(T1, 0, T0);
  a.addiu(T0, ANGLE, TURN / 4);
  a.andi(T0, T0, TURN - 1);
  a.sll(T0, T0, 2);
  a.addu(T0, T0, SINES);
  a.lw(T2, 0, T0);
  angle();
  // The lights stand still, so for the model they turn the other way: the same product.
  control(ROTATION, packed(tilt));
  turn(0, COLUMNS);
  control(LIGHTS, packed(times(lights, tilt)));
  turn(1, COLUMNS);

  // An empty ordering table, each entry pointing to the one before.
  a.li(T0, TABLE + (ENTRIES - 1) * 4);
  clearTable(ENTRIES);

  a.la(FACE, "faces");
  a.li(PACKET, TRIANGLES);
  a.li(LEFT, faces.length / FACE_WORDS);
  a.label("face");
  for (const corner of [0, 1, 2]) {
    a.lwc2(VXY[corner], corner * 8, FACE);
    a.lwc2(VZ[corner], corner * 8 + 4, FACE);
  }
  a.nop();
  a.nop();
  a.gte(RTPT);
  a.gte(NCLIP);
  a.mfc2(T0, MAC0);
  a.blez(T0, "next"); // it faces away
  a.lwc2(VXY[0], 24, FACE);
  a.lwc2(VZ[0], 28, FACE);
  a.lwc2(RGBC, 32, FACE);
  a.nop();
  a.nop();
  a.gte(AVSZ3);
  a.gte(NCCS);
  a.mfc2(T0, OTZ);
  a.sll(T0, T0, 2);
  a.addu(T0, T0, ORDER);
  // Into the table's list, in front of what is there.
  a.lw(T1, 0, T0);
  a.li(T2, 4 << 24);
  a.or(T1, T1, T2);
  a.sw(T1, 0, PACKET);
  a.swc2(RGB2, 4, PACKET);
  for (const corner of [0, 1, 2]) a.swc2(SXY0 + corner, 8 + corner * 4, PACKET);
  a.and(T1, PACKET, MASK);
  a.sw(T1, 0, T0);
  a.addiu(PACKET, PACKET, 5 * 4);
  a.label("next");
  a.addiu(FACE, FACE, FACE_WORDS * 4);
  a.addiu(LEFT, LEFT, -1);
  a.bne(LEFT, ZERO, "face");

  // The backdrop goes first and the table follows, from its far end.
  a.addiu(T0, BACK, 4);
  a.and(T0, T0, MASK);
  send();
  drawn();

  // Shows it from the next vertical blank on.
  blank("blank");
  a.lw(T0, 0, BACK);
  a.sw(T0, 0x814, IO);
  a.li(T0, 0x03000000); // the screen on
  a.sw(T0, 0x814, IO);
  a.addiu(ANGLE, ANGLE, STEP);
  a.andi(ANGLE, ANGLE, TURN - 1);
  a.addiu(FRAMES, FRAMES, 1);
  a.li(T0, stopAfter || 0xffffffff);
  a.beq(FRAMES, T0, "stop");
  a.andi(T0, FRAMES, 1);
  a.la(BACK, "even");
  a.beq(T0, ZERO, "frame");
  a.la(BACK, "odd");
  a.beq(ZERO, ZERO, "frame");

  a.label("stop");
  // The last picture stays for a whole frame first.
  blank("last");
  blank("after");
  a.addiu(T1, ZERO, 0xff);
  a.li(T0, 0xa0);
  a.jr(T0);

  // For each of the two pictures: the command that shows it, then its backdrop.
  for (const [name, y] of [["even", 0], ["odd", 240]]) {
    a.label(name);
    a.data([
      0x05000000 | (y << 10),
      (12 << 24) | ((TABLE + (ENTRIES - 1) * 4) & 0xffffff),
      0xe1000200, // smooth colours are dithered
      0xe3000000 | (y << 10),
      0xe4000000 | 319 | ((y + 239) << 10),
      0xe5000000 | (y << 11),
      ...[[0, 0, [14, 14, 34]], [320, 0, [14, 14, 34]], [0, 240, [62, 44, 84]], [320, 240, [62, 44, 84]]].flatMap(([x, row, rgb], i) => [
        ((i === 0 ? 0x38000000 : 0) | color(rgb)) >>> 0,
        at(x, row),
      ]),
    ]);
  }
  a.label("faces");
  a.data(faces);
  a.label("sines");
  a.data(Array.from({ length: TURN }, (_, i) => fixed(Math.sin((i * 2 * Math.PI) / TURN))));
  return a.finish();
}
