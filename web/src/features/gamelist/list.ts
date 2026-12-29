// The published lists, one per console, built from GitHub's issues. No DOM and
// no network: the list job reads the issues and writes the files. The fields
// and their reasons are in docs/research/game-list-job.md, contract 4.

import { parseVersion } from "../version";
import { CONSOLES, type Entry } from "./entry";
import { readIssue, type DropReason } from "./issue";
import type { Repairs } from "./repairs";
import { summarise, type CountedAnswer, type GameSummary, type ValidReport } from "./rules";

/** A console that has a list. */
type Console = Entry["console"];

/** The most answers a game lists; its counts, and `repair.before`, cover all of them. */
export const ANSWERS_MAX = 50;

/** All of it is plain text: show it as text, never as HTML or Markdown. */
export interface ListedAnswer extends Omit<CountedAnswer, "version"> {
  /** Null when what was sent is not a Pipit version, as anyone can type in that field. */
  version: string | null;
}

export interface ListedGame extends Pick<GameSummary, "name" | "number" | "fingerprint" | "light" | "counts" | "repair"> {
  /** Newest first. */
  answers: ListedAnswer[];
}

/** One published file. It names no account and no issue, since both lead to a person. */
export interface GameList {
  schema: 1;
  console: Console;
  games: ListedGame[];
}

export interface Lists {
  /** Always one per console, empty ones included. */
  lists: Record<Console, GameList>;
  /** The numbers of the issues left out, by reason; null for one without a number. For the job's log, not for publishing. */
  dropped: Record<DropReason, (number | null)[]>;
}

/** The lists for `issues`, as GitHub's API gives them. One that cannot be read never stops the others. */
export function buildLists(issues: readonly unknown[], repairs?: Repairs): Lists {
  const dropped: Lists["dropped"] = { "not-entry": [], removed: [], "no-account": [], broken: [], link: [] };
  const reports: ValidReport[] = [];
  for (const issue of issues) {
    const result = readSafely(issue);
    if (typeof result === "string") dropped[result].push(issueNumber(issue));
    else reports.push(result);
  }

  const lists = Object.fromEntries(
    CONSOLES.map((console): [Console, GameList] => [console, { schema: 1, console, games: [] }]),
  ) as Record<Console, GameList>;
  for (const game of summarise(reports, repairs).games) lists[game.console].games.push(listed(game));
  return { lists, dropped };
}

function readSafely(issue: unknown): ValidReport | DropReason {
  try {
    return readIssue(issue);
  } catch {
    return "broken";
  }
}

function listed({ name, number, fingerprint, light, counts, answers, repair }: GameSummary): ListedGame {
  return {
    name,
    number,
    fingerprint,
    light,
    counts,
    answers: answers.slice(0, ANSWERS_MAX).map(({ answer, at, version, line }) => ({
      answer,
      at,
      version: parseVersion(version) ? version : null,
      line,
    })),
    ...(repair && { repair }),
  };
}

function issueNumber(issue: unknown): number | null {
  const number = typeof issue === "object" && issue !== null ? (issue as Record<string, unknown>).number : null;
  return typeof number === "number" ? number : null;
}
