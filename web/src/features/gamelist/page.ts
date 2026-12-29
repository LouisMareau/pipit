// What a game list page shows, from a published list (list.ts). The file is
// checked field by field, as whatever answers at its address may not be one.
// No DOM and no network. The rules are in docs/research/game-list-pages.md.

import { ANSWERS, isOneOf, type ListedSystem } from "./entry";
import type { ListedAnswer, ListedGame } from "./list";
import { isCleanVersion } from "./repairs";
import { compare, LIGHTS, parseTime, type Counts, type GameRepair, type Light } from "./rules";

/** One file's line on the page. All of its text is what strangers sent: show it as text, never as HTML. */
export interface PageGame extends ListedGame {
  /** Another file in the list has the same name and number, so the fingerprint must tell them apart. */
  shared: boolean;
}

export interface PageList {
  /** By name ignoring case, then number and fingerprint; nameless games last. */
  games: PageGame[];
  /** Games left out because they could not be read. */
  skipped: number;
}

/**
 * The list of `console` in `value`, a file's parsed JSON; "unreadable" when it
 * is not one. A list without games is a list: nobody has answered yet.
 */
export function readList(console: ListedSystem, value: unknown): PageList | "unreadable" {
  if (!isObject(value) || value.schema !== 1 || value.console !== console || !Array.isArray(value.games)) return "unreadable";
  const games = value.games.map(readGame).filter((game) => game !== null);
  const skipped = value.games.length - games.length;
  if (skipped > 0 && games.length === 0) return "unreadable";

  const files = new Map<string, number>();
  for (const game of games) files.set(headerKey(game), (files.get(headerKey(game)) ?? 0) + 1);
  return {
    games: games.map((game) => ({ ...game, shared: (files.get(headerKey(game)) ?? 0) > 1 })).sort(byName),
    skipped,
  };
}

/** The games whose name or number holds every word of `query`, ignoring case; all of them when it has none. */
export function searchGames<G extends Pick<ListedGame, "name" | "number">>(games: readonly G[], query: string): G[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return games.filter(({ name, number }) => {
    const texts = [name.toLowerCase(), number.toLowerCase()];
    return words.every((word) => texts.some((text) => text.includes(word)));
  });
}

function readGame(value: unknown): ListedGame | null {
  if (!isObject(value)) return null;
  const { name, number, fingerprint, light, answers } = value;
  const counts = readCounts(value.counts);
  const repair = readRepair(value.repair);
  if (typeof name !== "string" || typeof number !== "string" || typeof fingerprint !== "string") return null;
  if ((!name && !number) || !isLight(light) || !counts || !Array.isArray(answers)) return null;
  return {
    name,
    number,
    fingerprint,
    light,
    counts,
    answers: answers
      .map(readAnswer)
      .filter((answer) => answer !== null)
      .sort((a, b) => Date.parse(b.at) - Date.parse(a.at)),
    ...(repair && { repair }),
  };
}

function readCounts(value: unknown): Counts | null {
  if (!isObject(value)) return null;
  const { yes, no, crashed } = value;
  return isCount(yes) && isCount(no) && isCount(crashed) ? { yes, no, crashed } : null;
}

/** Null for a game that was not repaired, and for a repair that cannot be read: the game still shows, without it. */
function readRepair(value: unknown): GameRepair | null {
  if (!isObject(value)) return null;
  const { version, before } = value;
  return typeof version === "string" && isCleanVersion(version) && isCount(before) ? { version, before } : null;
}

function readAnswer(value: unknown): ListedAnswer | null {
  if (!isObject(value)) return null;
  const { answer, at, version, line } = value;
  if (!isOneOf(ANSWERS, answer) || typeof at !== "string" || parseTime(at) === null) return null;
  if (typeof line !== "string" || (typeof version !== "string" && version !== null)) return null;
  return { answer, at, version, line };
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

// Own keys only: "toString" is in every object, and is no light.
function isLight(value: unknown): value is Light {
  return typeof value === "string" && Object.hasOwn(LIGHTS, value);
}

function isCount(value: unknown): value is number {
  return Number.isSafeInteger(value) && (value as number) >= 0;
}

function headerKey({ name, number }: ListedGame): string {
  return JSON.stringify([name, number]);
}

function byName(a: ListedGame, b: ListedGame): number {
  return (
    Number(a.name === "") - Number(b.name === "") ||
    compare(a.name.toLowerCase(), b.name.toLowerCase()) ||
    compare(a.number, b.number) ||
    compare(a.fingerprint, b.fingerprint)
  );
}
