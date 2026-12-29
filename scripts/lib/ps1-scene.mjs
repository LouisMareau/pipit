// Pipit's own heavy 3D scene for PlayStation, for measuring speed: the same work
// in every run. `ps1Scene()` returns the bytes of a program file; the speed page
// makes it in the browser, `scripts/ps1-scene.mjs` writes it for `pipit bench`.
//
// Twelve turning balls and rings, four of them of glass, before a wall, all of
// textured triangles in smooth colours with three lights and mist. As in a game,
// the processor prepares a picture while the one before is drawn, and spends the
// rest of the frame on ordinary arithmetic, not on waiting. It uses no BIOS, no
// controller and no interrupt handler. Registers and commands are psx-spx's.

import {
  AMBIENT, AVSZ3, FAR_COLOR, fixed, FOG_SLOPE, FOG_START, leaning, LIGHT_COLORS, LIGHTS, MAC0, minus, MOVE, NCDT, NCLIP, OFFSET_X, OFFSET_Y, OTZ, cross, dot,
  packed, pieces, PLANE, RGB0, RGBC, ROTATION, RTPT, SXY0, times, unit, VXY, VZ, ZSF3,
} from "./ps1-3d.mjs";
import { Assembler, at, color, programFile } from "./ps1-asm.mjs";

/**
 * `sum` is that of the program's bytes (`sumOf`). When they change, raise the
 * version as well: times of two versions do not compare.
 */
export const SCENE = { name: "Pipit heavy scene", version: 1, sum: 2482944003 };
/** All bytes as one number (FNV-1a). */
export const sumOf = (bytes) => bytes.reduce((sum, byte) => Math.imul(sum ^ byte, 0x01000193) >>> 0, 0x811c9dc5);
/** What a video frame of it has to hold at least, on average (docs/research/ps1-3d-design.md, 5.1). */
export const FLOORS = { instructions: 300_000, commands: 2_000, triangles: 700, pixels: 150_000 };

const TURN = 1024; // angles in a full turn
const ENTRIES = 256; // of an ordering table: a triangle's is its distance / 8
const FACE_WORDS = 16;
const OBJECT_WORDS = 17;
/** Things of four words the arithmetic goes through, and how many between two looks at the screen. */
const [THINGS, ROUND] = [64, 16];
/** They fill the processor's own fast memory, as games use it. */
const FAST = 0x1f800000;
/** Free memory after the program, for each of the two pictures: ordering table and triangles. */
const PICTURES = [[0x80100000, 0x80110000], [0x80100800, 0x80120000]];
const TRIANGLE_WORDS = 10;

// Where things are in video memory, beside the two pictures.
const [CLOTH, WALL, COLORS, GLASS] = [[640, 0], [704, 0], [640, 256], [640, 257]];
const page = ([x, y], depth) => (x / 64) | ((y / 256) << 4) | (depth << 7);
const table = ([x, y]) => (x / 16) | (y << 6);

// Processor registers.
const [ZERO, T0, T1, T2, T3, T4, T5] = [0, 8, 9, 10, 11, 15, 1];
const COLUMNS = [2, 3, 4, 5, 6, 7, 12, 13, 14];
const [IO, FACE, PACKET, OBJECT, ORDER, LEFT, OBJECTS, SINES] = [16, 17, 18, 19, 20, 21, 22, 23];
const [MASK, PICTURE, THING, THINGS_END] = [24, 25, 30, 31];

/**
 * Triangles of corners `{ place, normal, texel }` in the form the program reads:
 * three places, three normals, colour, and the texture word of each corner.
 */
function mesh(triangles, { rgb, glass = false, texture, depth, colors }) {
  return triangles.flatMap((corners) => {
    let [a, b, c] = corners;
    const facing = cross(minus(b.place, a.place), minus(c.place, a.place));
    // Clockwise seen from outside.
    if (dot(facing, a.normal) + dot(facing, b.normal) + dot(facing, c.normal) > 0) [b, c] = [c, b];
    const words = (v) => [at(v[0], v[1]), at(v[2], 0)];
    const extra = [table(colors), page(texture, depth), 0];
    return [
      ...[a, b, c].flatMap((corner) => words(corner.place.map(Math.round))),
      ...[a, b, c].flatMap((corner) => words(corner.normal.map(fixed))),
      ((glass ? 0x36000000 : 0x34000000) | color(rgb)) >>> 0,
      ...[a, b, c].map(({ texel: [u, v] }, i) => at(u | (v << 8), extra[i])),
    ];
  });
}

/** The triangles of a surface of `across` x `down` cells; ones without a size are left out. */
function surface(across, down, corner) {
  const triangles = [];
  for (let y = 0; y < down; y++) {
    for (let x = 0; x < across; x++) {
      const [a, b, c, d] = [[x, y], [x + 1, y], [x, y + 1], [x + 1, y + 1]].map(([i, j]) => corner(i, j));
      for (const triangle of [[a, b, c], [b, d, c]]) {
        const [p, q, r] = triangle.map((t) => t.place);
        if (Math.hypot(...cross(minus(q, p), minus(r, p))) > 1) triangles.push(triangle);
      }
    }
  }
  return triangles;
}

const [sin, cos] = [(part) => Math.sin(part * 2 * Math.PI), (part) => Math.cos(part * 2 * Math.PI)];

function ball(radius, across, down) {
  return surface(across, down, (x, y) => {
    const [lon, lat] = [x / across, y / down / 2];
    const normal = [sin(lat) * cos(lon), -cos(lat), sin(lat) * sin(lon)];
    return { place: normal.map((v) => v * radius), normal, texel: [Math.round(lon * 63), Math.round(lat * 126)] };
  });
}

function ring(radius, thickness, around, across) {
  return surface(around, across, (x, y) => {
    const [turn, tube] = [x / around, y / across];
    const normal = [cos(tube) * cos(turn), sin(tube), cos(tube) * sin(turn)];
    const middle = [radius * cos(turn), 0, radius * sin(turn)];
    return { place: normal.map((v, i) => v * thickness + middle[i]), normal, texel: [Math.round(turn * 63), Math.round(tube * 63)] };
  });
}

function wall(width, height, across, down) {
  return surface(across, down, (x, y) => ({
    place: [(x / across - 0.5) * width, (y / down - 0.5) * height, 0],
    normal: [0, 0, -1],
    // Every cell shows the picture once: every other one mirrored.
    texel: [(x % 2) * 63, (y % 2) * 63],
  }));
}

/** 64 x 64 texels of 4 bits with waves of the colours 1 to 15 (0 would not be drawn), four a pixel. */
function cloth() {
  const texel = (x, y) => 1 + Math.round(7 + 4 * sin(x / 64) * cos(y / 32) + 3 * sin((x + y) / 32));
  return Array.from({ length: 512 }, (_, i) => {
    const [x, y] = [(i % 8) * 8, i >> 3];
    return Array.from({ length: 8 }, (_, n) => texel(x + n, y) << (4 * n)).reduce((all, bits) => (all | bits) >>> 0, 0);
  });
}

/** 64 x 64 pixels of 15 bits: stones with dark joints. */
function stones() {
  const pixel = (x, y) => {
    const joint = y % 16 === 0 || (x + (y >> 4) * 8) % 32 === 0;
    const grain = (x * 7 + y * 13 + ((x * y) >> 3)) % 5;
    const [red, green, blue] = joint ? [5, 5, 7] : [15 + grain, 14 + grain, 17 + grain];
    return red | (green << 5) | (blue << 10);
  };
  return Array.from({ length: 2048 }, (_, i) => {
    const [x, y] = [(i % 32) * 2, i >> 5];
    return at(pixel(x, y), pixel(x + 1, y));
  });
}

/** A colour table from dark to light; with `glass` its texels are blended with what is behind. */
const colorTable = (glass) =>
  Array.from({ length: 8 }, (_, i) => {
    const level = (n) => (glass ? 0x8000 : 0) | ((10 + n) * 0x421);
    return at(level(2 * i), level(2 * i + 1));
  });

const upload = ([x, y], width, height, words) => [0xa0000000, at(x, y), at(width, height), ...words];

export function ps1Scene() {
  const of = { texture: CLOTH, depth: 0, colors: COLORS };
  const meshes = {
    ball: mesh(ball(142, 10, 6), { ...of, rgb: [230, 90, 70] }),
    ring: mesh(ring(108, 42, 10, 6), { ...of, rgb: [80, 190, 110] }),
    glass: mesh(ball(142, 10, 6), { ...of, rgb: [120, 170, 250], colors: GLASS, glass: true }),
    wall: mesh(wall(1880, 1400, 10, 8), { rgb: [150, 140, 150], texture: WALL, depth: 2, colors: COLORS }),
  };
  const lights = [unit([-0.5, -0.8, -0.6]), unit([0.9, 0.2, -0.4]), [0, 0, -1]];
  const lightColors = [[0.75, 0.1, 0.25], [0.72, 0.15, 0.25], [0.66, 0.3, 0.25]];
  /** What the program keeps of a thing: matrices, place, speed, mesh, faces, angle. */
  const object = (name, place, lean, speed, angle) => {
    const tilt = leaning(lean);
    return { name, words: [...packed(tilt), ...packed(times(lights, tilt)), ...place, speed], faces: meshes[name].length / FACE_WORDS, angle };
  };
  const objects = [object("wall", [0, 0, 1900], 0, 0, 0)];
  for (let i = 0; i < 12; i++) {
    const [column, row] = [i % 4, i >> 2];
    objects.push(object(["ball", "ring", "glass"][(column + row) % 3], [(column - 1.5) * 215, (row - 1) * 210, 1000 + ((i * 5) % 4) * 40], 15 + i * 13, 3 + (i % 5) * 2, i * 85));
  }

  const a = new Assembler();
  const { angle, blank, clearTable, control, drawn, send, start, turn } = pieces(a, IO);
  a.li(IO, 0x1f801000);
  start();

  // The textures, word by word: packets with their length in front, 0 ends them.
  a.la(FACE, "textures");
  a.label("texture");
  a.lw(LEFT, 0, FACE);
  a.addiu(FACE, FACE, 4);
  a.beq(LEFT, ZERO, "loaded");
  a.label("texel");
  a.lw(T0, 0, FACE);
  a.addiu(FACE, FACE, 4);
  a.sw(T0, 0x810, IO);
  a.addiu(LEFT, LEFT, -1);
  a.bne(LEFT, ZERO, "texel");
  a.beq(ZERO, ZERO, "texture");
  a.label("loaded");

  control(AMBIENT, [0.2, 0.2, 0.26].map(fixed));
  control(LIGHT_COLORS, packed(lightColors));
  // The mist's colour has 4 more bits than a drawn one. There is none at the
  // front, and at the wall it is half of the colour.
  control(FAR_COLOR, [90, 80, 120].map((c) => c << 4));
  const [near, far, plane] = [800, 1900, 360];
  const nearness = (distance) => (plane * 0x10000) / distance;
  const slope = Math.round((-0.5 * 4096 * 4096) / (nearness(near) - nearness(far)));
  control(FOG_SLOPE, [slope & 0xffff]);
  control(FOG_START, [Math.round(-slope * nearness(near))]);
  control(OFFSET_X, [160 << 16]);
  control(OFFSET_Y, [120 << 16]);
  control(PLANE, [plane]);
  control(ZSF3, [fixed(1 / 3 / 8)]);
  a.la(SINES, "sines");
  a.li(MASK, 0x00ffffff);
  a.la(PICTURE, "even");
  a.la(FACE, "things");
  a.li(THING, FAST);
  a.li(THINGS_END, FAST + THINGS * 16);
  a.label("moving");
  a.lw(T0, 0, FACE);
  a.sw(T0, 0, THING);
  a.addiu(FACE, FACE, 4);
  a.addiu(THING, THING, 4);
  a.bne(THING, THINGS_END, "moving");
  a.li(THING, FAST);

  a.label("frame");
  a.lw(ORDER, 0, PICTURE);
  a.lw(PACKET, 4, PICTURE);
  a.addiu(T0, ORDER, (ENTRIES - 1) * 4);
  clearTable(ENTRIES);
  a.la(OBJECT, "objects");
  a.li(OBJECTS, objects.length);

  a.label("object");
  // Its angle goes on; sine and cosine of it.
  a.lw(T3, 13 * 4, OBJECT);
  a.lw(T4, 16 * 4, OBJECT);
  a.addu(T3, T3, T4);
  a.andi(T3, T3, TURN - 1);
  a.sw(T3, 16 * 4, OBJECT);
  a.sll(T0, T3, 2);
  a.addu(T0, T0, SINES);
  a.lw(T1, 0, T0);
  a.addiu(T0, T3, TURN / 4);
  a.andi(T0, T0, TURN - 1);
  a.sll(T0, T0, 2);
  a.addu(T0, T0, SINES);
  a.lw(T2, 0, T0);
  angle();
  const load = (first, count, word) => {
    for (let i = 0; i < count; i++) {
      a.lw(T0, (word + i) * 4, OBJECT);
      a.ctc2(T0, first + i);
    }
  };
  load(ROTATION, 5, 0);
  turn(0, COLUMNS);
  // The lights stand still, so for the thing they turn the other way: the same product.
  load(LIGHTS, 5, 5);
  turn(1, COLUMNS);
  load(MOVE, 3, 10);
  a.lw(FACE, 14 * 4, OBJECT);
  a.lw(LEFT, 15 * 4, OBJECT);

  a.label("face");
  const vectors = (word) => {
    for (const corner of [0, 1, 2]) {
      a.lwc2(VXY[corner], (word + corner * 2) * 4, FACE);
      a.lwc2(VZ[corner], (word + corner * 2 + 1) * 4, FACE);
    }
  };
  vectors(0);
  a.nop();
  a.nop();
  a.gte(RTPT);
  a.gte(NCLIP);
  a.mfc2(T0, MAC0);
  a.blez(T0, "next"); // it faces away
  vectors(6);
  a.lwc2(RGBC, 12 * 4, FACE);
  a.nop();
  a.nop();
  a.gte(AVSZ3);
  a.gte(NCDT);
  a.mfc2(T0, OTZ);
  a.sll(T0, T0, 2);
  a.addu(T0, T0, ORDER);
  // Into the table's list, in front of what is there.
  a.lw(T1, 0, T0);
  a.li(T2, (TRIANGLE_WORDS - 1) << 24);
  a.or(T1, T1, T2);
  a.sw(T1, 0, PACKET);
  for (const corner of [0, 1, 2]) {
    const to = 4 + corner * 12;
    a.swc2(RGB0 + corner, to, PACKET);
    a.swc2(SXY0 + corner, to + 4, PACKET);
    a.lw(T2, (13 + corner) * 4, FACE);
    a.sw(T2, to + 8, PACKET);
  }
  a.and(T1, PACKET, MASK);
  a.sw(T1, 0, T0);
  a.addiu(PACKET, PACKET, TRIANGLE_WORDS * 4);
  a.label("next");
  a.addiu(FACE, FACE, FACE_WORDS * 4);
  a.addiu(LEFT, LEFT, -1);
  a.bne(LEFT, ZERO, "face");
  a.addiu(OBJECT, OBJECT, OBJECT_WORDS * 4);
  a.addiu(OBJECTS, OBJECTS, -1);
  a.bne(OBJECTS, ZERO, "object");

  // What a game does besides: things that move, bounce off two edges and draw
  // lots, until the screen is through.
  a.label("arithmetic");
  a.addiu(LEFT, ZERO, ROUND);
  a.label("thing");
  a.lw(T0, 0, THING); // place
  a.lw(T1, 4, THING); // speed
  a.lw(T2, 8, THING); // lot
  a.addu(T0, T0, T1);
  a.slt(T3, T0, ZERO);
  a.li(T4, 0x00100000);
  a.slt(T4, T4, T0);
  a.or(T3, T3, T4);
  a.beq(T3, ZERO, "inside");
  a.subu(T1, ZERO, T1);
  a.addu(T0, T0, T1);
  a.label("inside");
  // The next lot. The shifts 13, 17 and 5 are not Pipit's own: they are the 32-bit
  // xorshift generator of George Marsaglia ("Xorshift RNGs", 2003), known from
  // memory, not looked up (docs/sources.md).
  a.sll(T3, T2, 13);
  a.xor(T2, T2, T3);
  a.srl(T3, T2, 17);
  a.xor(T2, T2, T3);
  a.sll(T3, T2, 5);
  a.xor(T2, T2, T3);
  a.andi(T3, T2, (TURN - 1) * 4);
  a.addu(T3, T3, SINES);
  a.lw(T3, 0, T3);
  a.mult(T3, T1);
  a.sw(T0, 0, THING);
  a.sw(T1, 4, THING);
  a.sw(T2, 8, THING);
  a.andi(T5, T0, 0xffff);
  a.mflo(T4);
  a.sra(T4, T4, 12);
  a.xor(T4, T4, T5);
  a.sll(T5, T4, 3);
  a.addu(T4, T4, T5);
  a.sra(T4, T4, 2);
  a.sw(T4, 12, THING);
  a.addiu(THING, THING, 16);
  a.bne(THING, THINGS_END, "more");
  a.li(THING, FAST);
  a.label("more");
  a.addiu(LEFT, LEFT, -1);
  a.bne(LEFT, ZERO, "thing");
  a.lw(T0, 0x070, IO);
  a.andi(T0, T0, 1);
  a.beq(T0, ZERO, "arithmetic");

  // The picture before this one is drawn: it is shown, and this one sent.
  drawn();
  blank("blank");
  a.lw(T0, 8, PICTURE);
  a.sw(T0, 0x814, IO);
  a.li(T0, 0x03000000); // the screen on
  a.sw(T0, 0x814, IO);
  a.addiu(T0, PICTURE, 16);
  a.and(T0, T0, MASK);
  send();
  a.lw(PICTURE, 12, PICTURE);
  a.beq(ZERO, ZERO, "frame");

  // For each of the two pictures: where it is prepared, the command that shows
  // the other one, the other one's address, and the list's first packet.
  const last = PICTURES.map(([order]) => (order + (ENTRIES - 1) * 4) & 0xffffff);
  for (const [i, name] of ["even", "odd"].entries()) {
    const y = i * 240;
    a.data(name, [...PICTURES[i], 0x05000000 | ((240 - y) << 10)]);
    a.address(["odd", "even"][i]);
    a.numbers([(6 << 24) | last[i], 0xe1000200, 0xe2000000, 0xe3000000 | (y << 10), 0xe4000000 | 319 | ((y + 239) << 10), 0xe5000000 | (y << 11), 0xe6000000]);
  }
  a.label("objects");
  for (const { name, words, faces, angle: first } of objects) {
    a.numbers(words);
    a.address(name);
    a.numbers([faces, first]);
  }
  for (const [name, faces] of Object.entries(meshes)) {
    a.data(name, faces);
  }
  a.data("sines", Array.from({ length: TURN }, (_, i) => fixed(sin(i / TURN))));
  // Place, speed, lot and result of each. Own choice, no source is recorded: 4001 sets
  // the places apart, 37 mixes speeds from -100 to 99, and 2654435 keeps
  // the first lots apart, with the 1 because a lot of 0 would stay 0. 2654435 has the
  // first digits of 2^32 divided by the golden ratio (2654435769), a usual number for
  // spreading values; whether it was taken from there was not recorded.
  a.data("things", Array.from({ length: THINGS }, (_, i) => [i * 4001, ((i * 37) % 200) - 100, i * 2654435 + 1, 0]).flat());
  a.label("textures");
  for (const words of [upload(CLOTH, 16, 64, cloth()), upload(WALL, 64, 64, stones()), upload(COLORS, 16, 1, colorTable(false)), upload(GLASS, 16, 1, colorTable(true))]) {
    a.numbers([words.length, ...words]);
  }
  a.numbers([0]);
  return programFile(a.finish());
}
