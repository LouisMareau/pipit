// How players' answers become a game's light. No DOM and no network, so the
// list job, the list pages and the app share it. The rules and their reasons
// are in docs/research/game-entries.md.

import { parseEntry, type Answer, type Entry } from "./entry";
import { hasRepair, type Repairs } from "./repairs";

/** An entry as it was received. Everything but `entry` comes from GitHub, never from text the player typed. */
export interface Report {
  /** The account's numeric id, which stays when the account is renamed. */
  account: number;
  /** When it was sent (ISO 8601). */
  at: string;
  /** The issue number: the higher one is the later of two sent in the same second. */
  seq: number;
  entry: unknown;
}

export type Light = "works" | "second" | "mixed" | "problems" | "retest";

/** What each light is called and its colour. The only place that says so: change them here. */
export const LIGHTS: Record<Light, { name: string; colour: string }> = {
  works: { name: "Works in Pipit", colour: "#5fd38a" },
  second: { name: "Needs a second player", colour: "#f2c94c" },
  mixed: { name: "Mixed answers", colour: "#f2c94c" },
  problems: { name: "Has problems", colour: "#ff7b7b" },
  // Repaired, and nobody has answered from a Pipit with the repair yet.
  retest: { name: "Please test again", colour: "#8ab4f8" },
};

/** How many accounts gave each answer. */
export type Counts = Record<Answer, number>;

/** The fields that say which game an entry is about. */
export type GameId = Pick<Entry, "console" | "name" | "number" | "fingerprint">;

/** The latest repair of a game's file. */
export interface GameRepair {
  /** The first Pipit version that has it. */
  version: string;
  /** How many accounts answered only from before it. Their answers are listed, but not in the counts. */
  before: number;
}

/** One account's answer, without the account that sent it. */
export interface CountedAnswer extends Pick<Entry, "answer" | "version" | "line"> {
  /** When it was sent (ISO 8601). */
  at: string;
}

export interface GameSummary extends GameId {
  key: string;
  counts: Counts;
  light: Light;
  /** The answers in `counts`, and those from before the repair, newest first. */
  answers: CountedAnswer[];
  /** Only for a repaired game. */
  repair?: GameRepair;
}

export interface Summary {
  /** By name, then number, console and fingerprint. */
  games: GameSummary[];
  /** Reports that could not be read, and count for nothing. */
  skipped: number;
}

/**
 * Entries with the same key are about the same game. The fingerprint gives a
 * ROM hack its own key when it keeps the original's name and number, and every
 * other build of a game too. Entries without one share a key of their own.
 */
export function groupKey({ console, name, number, fingerprint }: GameId): string {
  return JSON.stringify([console, name, number, fingerprint]);
}

/** The light for these counts; null when nobody has answered. */
export function lightFor({ yes, no, crashed }: Counts): Light | null {
  const bad = no + crashed;
  if (yes === 0) return bad > 0 ? "problems" : null;
  if (bad > 0) return "mixed";
  return yes >= 2 ? "works" : "second";
}

/**
 * Every game in `reports` (each a `Report`, but checked, as they come from
 * outside), with its counts, light and answers. An account counts once per
 * game, with its latest answer. After a repair only answers from a Pipit that
 * has it count, so an account's latest one of those goes before a later one
 * from an older Pipit.
 */
export function summarise(reports: readonly unknown[], repairs: Repairs = new Map()): Summary {
  // For each game, each account's latest report.
  const byGame = new Map<string, Map<number, ValidReport>>();
  let skipped = 0;
  for (const value of reports) {
    const report = parseReport(value);
    if (!report) {
      skipped++;
      continue;
    }
    const key = groupKey(report.entry);
    const latest = byGame.get(key) ?? new Map<number, ValidReport>();
    byGame.set(key, latest);
    const other = latest.get(report.account);
    const repair = repairs.get(report.entry.fingerprint);
    if (!other || replaces(report, other, repair)) latest.set(report.account, report);
  }

  const games: GameSummary[] = [];
  for (const [key, latest] of byGame) {
    const [first] = latest.values();
    if (!first) continue;
    const { console, name, number, fingerprint } = first.entry;
    const version = repairs.get(fingerprint);
    const counted = [...latest.values()].filter(({ entry }) => version === undefined || hasRepair(entry.version, version));
    const counts: Counts = { yes: 0, no: 0, crashed: 0 };
    for (const { entry } of counted) counts[entry.answer]++;
    const light = lightFor(counts) ?? "retest";
    const answers = [...latest.values()]
      .sort((a, b) => (isLater(a, b) ? -1 : 1))
      .map(({ at, entry: { answer, version, line } }) => ({ answer, at, version, line }));
    const repair = version === undefined ? {} : { repair: { version, before: latest.size - counted.length } };
    games.push({ key, console, name, number, fingerprint, counts, light, answers, ...repair });
  }
  games.sort(
    (a, b) =>
      compare(a.name, b.name) || compare(a.number, b.number) || compare(a.console, b.console) || compare(a.fingerprint, b.fingerprint),
  );
  return { games, skipped };
}

/** A report that was checked, its entry cleaned. */
export interface ValidReport extends Report {
  /** Milliseconds since 1970. */
  time: number;
  entry: Entry;
}

/** The report in `value`; null when it is malformed and so counts for nothing. */
export function parseReport(value: unknown): ValidReport | null {
  if (typeof value !== "object" || value === null) return null;
  const { account, at, seq, entry: sent } = value as Record<string, unknown>;
  if (!isInteger(account) || account <= 0 || !isInteger(seq)) return null;
  if (typeof at !== "string") return null;
  const time = parseTime(at);
  const entry = parseEntry(sent);
  if (time === null || !entry) return null;
  return { account, at, time, seq, entry };
}

/** An ISO 8601 time in milliseconds since 1970; null for any other text. */
export function parseTime(at: string): number | null {
  // Date.parse alone also takes "1" and the like, each engine in its own way.
  if (!/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?(Z|[+-]\d\d:\d\d)$/.test(at)) return null;
  const time = Date.parse(at);
  return Number.isNaN(time) ? null : time;
}

function isInteger(value: unknown): value is number {
  return Number.isSafeInteger(value);
}

/** Whether an account's report `a` stands for it instead of `b`; `repair` is the version of the game's repair, if any. */
function replaces(a: ValidReport, b: ValidReport, repair: string | undefined): boolean {
  if (repair !== undefined) {
    const [after, otherAfter] = [hasRepair(a.entry.version, repair), hasRepair(b.entry.version, repair)];
    if (after !== otherAfter) return after;
  }
  return isLater(a, b);
}

function isLater(a: ValidReport, b: ValidReport): boolean {
  return a.time === b.time ? a.seq > b.seq : a.time > b.time;
}

export function compare(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}
