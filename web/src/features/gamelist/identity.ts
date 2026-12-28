// What a game is called and how it is told apart: its name and number, read
// from the cartridge header and never from the file name. No DOM and no
// network, so the app, the list pages and Node share it. The rules and their
// reasons are in docs/research/game-entries.md.

import type { System } from "../../types";

export interface GameHeader {
  /** What the game calls itself; empty when its header has no name. */
  name: string;
  /** The game code, or `H-XX` for a Game Boy game without one; empty when an Advance or DS game has none, and for a PlayStation program. */
  number: string;
}

/** Raised when the rules below change: libraries then read their games' headers again. */
export const HEADER_REV = 1;

const NAME_MAX = 16;
const NUMBER_MAX = 8;

/** The parts of a library entry, or of a game offered by another device, that say which game it is. */
export interface KnownGame {
  /** Absent in entries from before the Game Boy core: those are Advance games. */
  system?: System;
  title: string;
  gameCode: string;
  header?: GameHeader;
}

/** The name and number in a ROM's header. Bytes past the end of the file read as 00. */
export function headerIdentity(system: System, rom: Uint8Array): GameHeader {
  if (system === "gbc") return gameBoyIdentity(rom);
  // A PlayStation program's header holds addresses and sizes, not a name.
  if (system === "ps1") return { name: "", number: "" };
  // GBATEK: the DS header starts with the title and game code; the Advance's are at A0h.
  const at = system === "nds" ? 0 : 0xa0;
  return { name: cleanText(field(rom, at, 12)), number: gameCode(rom, at + 12) };
}

/**
 * Pan Docs, "The Cartridge Header": the title starts at 0134h. Color games gave
 * its last byte to the CGB flag, and newer ones four more to a manufacturer
 * code. Nothing in the header says whether that code is there, so it takes a
 * Color game with the new licensee code (33h at 014Bh) and four letters or digits.
 */
function gameBoyIdentity(rom: Uint8Array): GameHeader {
  const color = ((rom[0x143] ?? 0) & 0x80) !== 0;
  if (color && rom[0x14b] === 0x33) {
    const name = cleanText(field(rom, 0x134, 11));
    const number = gameCode(rom, 0x13f);
    if (name && number) return { name, number };
  }
  // The header checksum, computed: homebrew may store a wrong one.
  let sum = 0;
  for (let at = 0x134; at <= 0x14c; at++) sum = (sum - (rom[at] ?? 0) - 1) & 0xff;
  return {
    name: cleanText(field(rom, 0x134, color ? 15 : 16)),
    number: `H-${sum.toString(16).toUpperCase().padStart(2, "0")}`,
  };
}

/** How much of the hash an entry holds: 48 bits, so files that share a header never meet by chance. */
export const FINGERPRINT_LENGTH = 12;

/**
 * A short code for a game's file, which tells a ROM hack from the original
 * whose name and number it kept. `sha1` is the SHA-1 of the whole file in hex,
 * as a library entry's `id` is. The same file gives the same code everywhere.
 */
export function fileFingerprint(sha1: string): string {
  return sha1.slice(0, FINGERPRINT_LENGTH).toLowerCase();
}

/** The header another device sent, cleaned as our own are; undefined when it sent none, or something else. */
export function receivedHeader(value: unknown): GameHeader | undefined {
  if (typeof value !== "object" || value === null) return undefined;
  const { name, number } = value as Record<string, unknown>;
  if (typeof name !== "string" || typeof number !== "string") return undefined;
  return { name: cleanText(name).slice(0, NAME_MAX), number: cleanText(number).slice(0, NUMBER_MAX) };
}

/**
 * Whether a game in the library and one offered by another device are the same
 * game, perhaps in another build. An older Pipit sends no header: then the
 * title and game code it has always sent decide.
 */
export function sameGame(local: KnownGame, offered: KnownGame): boolean {
  if ((local.system ?? "gba") !== (offered.system ?? "gba")) return false;
  const [a, b] = [local.header, offered.header];
  if (!a || !b) return local.gameCode === offered.gameCode && local.title === offered.title;
  if (a.name !== b.name) return false;
  if (a.number === b.number) return a.name !== "" || a.number !== "";
  // A new build of a homebrew game may change its header, so its checksum;
  // without a name nothing else would tie the two.
  return a.name !== "" && a.number.startsWith("H-") && b.number.startsWith("H-");
}

function field(rom: Uint8Array, at: number, length: number): string {
  return String.fromCharCode(...rom.subarray(at, at + length));
}

/** Header text up to its first 00: printable ASCII only, single spaces, trimmed. */
function cleanText(text: string): string {
  const [upToNul = ""] = text.split("\0", 1);
  return upToNul
    .replace(/[^\x20-\x7e]/g, "")
    .replace(/ +/g, " ")
    .trim();
}

/** The four characters of a game code; empty unless all are capital letters or digits (homebrew has 0 or `####`). */
function gameCode(rom: Uint8Array, at: number): string {
  const code = field(rom, at, 4);
  return /^[A-Z0-9]{4}$/.test(code) ? code : "";
}
