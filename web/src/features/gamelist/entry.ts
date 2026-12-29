// One player's answer to "does this game work in Pipit?": what it holds, and
// how text from outside becomes one. No DOM and no network, so the app, the
// list pages and Node share it. The rules and their reasons are in
// docs/research/game-entries.md.

import type { System } from "../../types";
import { FINGERPRINT_LENGTH } from "./identity";

// Not the PlayStation yet: its programs have no name or number to tell them apart.
export type ListedSystem = Exclude<System, "ps1">;
export const CONSOLES: readonly ListedSystem[] = ["gbc", "gba", "nds"];

export type Answer = "yes" | "no" | "crashed";
export const ANSWERS: readonly Answer[] = ["yes", "no", "crashed"];

/** What the player reads and sends. All of it is plain text: show it as text, never as HTML or Markdown. */
export interface Entry {
  schema: 1;
  console: ListedSystem;
  /** From the game's header (identity.ts), like the number; one of the two may be empty. */
  name: string;
  number: string;
  /** From the game's file (`fileFingerprint` in identity.ts); empty when a hand-filled entry has none. */
  fingerprint: string;
  /** The Pipit version the game was played in. */
  version: string;
  answer: Answer;
  /** The player's own words; may be empty. */
  line: string;
  /**
   * What Pipit noted about the run (report.ts), when the player chose to add it
   * to a "no" or "crashed"; never empty. It has no say in the lights.
   */
  report?: string;
}

/** The longest each text may be, in characters (code points, so an emoji counts once). */
export const CAPS = { name: 16, number: 8, version: 48, line: 200, report: 1500 } as const;

const FINGERPRINT = new RegExp(`^(?:[0-9a-f]{${FINGERPRINT_LENGTH}})?$`);

/**
 * The entry in `value`, cleaned; null when it is not one. Fields it does not
 * know are ignored, so a later Pipit can add some.
 */
export function parseEntry(value: unknown): Entry | null {
  if (typeof value !== "object" || value === null) return null;
  const fields = value as Record<string, unknown>;
  const { schema, console, answer, line = "", fingerprint = "" } = fields;
  if (schema !== 1 || !isOneOf(CONSOLES, console) || !isOneOf(ANSWERS, answer) || typeof line !== "string") return null;
  const name = machineText(fields.name, CAPS.name);
  const number = machineText(fields.number, CAPS.number);
  const version = machineText(fields.version, CAPS.version);
  if (name === null || number === null || !version) return null;
  if (typeof fingerprint !== "string" || !FINGERPRINT.test(fingerprint)) return null;
  // Without a name and a number, nothing tells a reader which game this is.
  if (!name && !number) return null;
  const entry: Entry = { schema, console, name, number, fingerprint, version, answer, line: cleanLine(line) };
  const report = answer === "yes" ? "" : cleanReport(fields.report);
  return report ? { ...entry, report } : entry;
}

/** Printable ASCII and line breaks. A report that is no text or too long is dropped: the answer still counts without it. */
function cleanReport(value: unknown): string {
  if (typeof value !== "string") return "";
  const text = value.replace(/\r\n?/g, "\n").replace(/[^\x20-\x7e\n]/g, "").trim();
  return text.length <= CAPS.report ? text : "";
}

/** The player's line as it is kept: one line, no invisible controls, cut at the cap. */
export function cleanLine(text: string): string {
  return [...cleanText(text)].slice(0, CAPS.line).join("").trimEnd();
}

/** How long the line is once cleaned but not yet cut, counted as the cap is. */
export function lineLength(text: string): number {
  return [...cleanText(text)].length;
}

function cleanText(text: string): string {
  return text
    // Control characters, line breaks and halves of a broken emoji.
    .replace(/[\p{Cc}\p{Cs}\u2028\u2029]/gu, " ")
    // Characters that reorder or hide text. U+200D stays: it joins emoji.
    .replace(/[\u061c\u200b\u200e\u200f\u202a-\u202e\u2066-\u2069\ufeff]/g, "")
    .replace(/\s+/g, " ")
    .trim()
    .normalize("NFC");
}

/** Text Pipit filled in itself: printable ASCII within its cap, trimmed. Null for anything else, as nobody typed it. */
function machineText(value: unknown, cap: number): string | null {
  if (typeof value !== "string" || !/^[\x20-\x7e]*$/.test(value)) return null;
  const text = value.trim();
  return text.length <= cap ? text : null;
}

export function isOneOf<T>(known: readonly T[], value: unknown): value is T {
  return (known as readonly unknown[]).includes(value);
}
