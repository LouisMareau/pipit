// The PlayStation's controller: Pipit's key bits in the console's own order.

import type { System } from "../types";
import { HANDHELD_KEYS, Key } from "../types";

/**
 * Pipit's keys and the pad's bits (fact PSF-3104). A digital pad has no L3 and R3, bits
 * 1 and 2. Where the four round ones sit is psx-spx's ("Standard Controllers"; docs/sources.md). */
const PAD_BITS: readonly [number, number][] = [
  [Key.Select, 1 << 0],
  [Key.Start, 1 << 3],
  [Key.Up, 1 << 4],
  [Key.Right, 1 << 5],
  [Key.Down, 1 << 6],
  [Key.Left, 1 << 7],
  [Key.L2, 1 << 8],
  [Key.R2, 1 << 9],
  [Key.L, 1 << 10],
  [Key.R, 1 << 11],
  [Key.X, 1 << 12], // triangle, above
  [Key.A, 1 << 13], // circle, right
  [Key.B, 1 << 14], // cross, below
  [Key.Y, 1 << 15], // square, left
];

/** The keys held, as the console's core takes them. */
export function consoleKeys(system: System | undefined, keys: number): number {
  if (system !== "ps1") return keys & HANDHELD_KEYS;
  return PAD_BITS.reduce((bits, [key, bit]) => (keys & key ? bits | bit : bits), 0);
}
