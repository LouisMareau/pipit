// A GitHub issue, as GitHub's API gives it, read back into a report. No DOM
// and no network. The order of the checks and their reasons are in
// docs/research/game-list-job.md, contract 1; the form is in form.ts.

import { ANSWER_WORDS, CONSOLE_WORDS, FIELDS, fromWords } from "./form";
import { hasLink } from "./links";
import { parseReport, type ValidReport } from "./rules";

/** Why an issue is not in the list. */
export const DROP_REASONS = ["not-entry", "removed", "no-account", "broken", "link"] as const;
export type DropReason = (typeof DROP_REASONS)[number];

/** The label that takes an entry off the list. Only those who may label can add it or take it off, so not its sender. */
export const REMOVED_LABEL = "not listed";

/** GitHub's `ghost`, which owns the issues of every deleted account: they would all count as one player. */
const GHOST = 10137;

const NO_RESPONSE = "_No response_";

/**
 * The problem report a form may hold, between the answer and the player's
 * line (docs/research/game-problem-report.md). It is not part of an entry and
 * is never published, and older entries have no such heading.
 */
const REPORT_FIELD = "report";
const REPORT_HEADING = "### Pipit report";

const ENTRY_FIELDS = FIELDS.filter(({ id }) => id !== REPORT_FIELD);
const HEADINGS = ENTRY_FIELDS.map(({ heading }) => `### ${heading}`);

/**
 * The report an issue holds, or why it holds none. Who sent it and when come
 * from the issue alone, never from its text. Its title and state do not matter.
 */
export function readIssue(issue: unknown): ValidReport | DropReason {
  if (typeof issue !== "object" || issue === null) return "not-entry";
  const { body, labels, user, created_at: at, number: seq } = issue as Record<string, unknown>;
  // GitHub lists pull requests among the issues.
  if ("pull_request" in issue || typeof body !== "string") return "not-entry";
  const lines = body.replace(/\r\n?/g, "\n").split("\n");
  const start = lines.findIndex((line) => line.trim() !== "");
  if (lines[start]?.trimEnd() !== HEADINGS[0]) return "not-entry";

  if (isRemoved(labels)) return "removed";
  const account = property(user, "id");
  if (typeof account !== "number" || account === GHOST) return "no-account";

  const values = readFields(lines, start);
  if (!values) return "broken";
  const text = (id: string) => values.get(id) ?? "";
  const [name, number, line] = [text("game-name"), text("game-number"), text("line")];
  const report = parseReport({
    account,
    at,
    seq,
    entry: {
      schema: 1,
      console: fromWords(CONSOLE_WORDS, text("console")),
      name,
      number,
      fingerprint: text("file-fingerprint"),
      version: text("pipit-version"),
      answer: fromWords(ANSWER_WORDS, text("answer")),
      line,
    },
  });
  if (!report) return "broken";
  // The texts as they were sent: the report's own line is already cut.
  return [name, number, line].some(hasLink) ? "link" : report;
}

/**
 * Each field's text by its id; null when a heading is missing. Headings are
 * taken in the form's order, and the last field runs to the end, so a
 * player's line that imitates a heading stays part of the line.
 */
function readFields(lines: readonly string[], start: number): Map<string, string> | null {
  const at: number[] = [];
  let from = start;
  for (const heading of HEADINGS) {
    const found = lines.findIndex((line, index) => index >= from && line.trimEnd() === heading);
    if (found < 0) return null;
    at.push(found);
    from = found + 1;
  }
  return new Map(
    ENTRY_FIELDS.map(({ id }, i) => {
      const section = lines.slice((at[i] ?? 0) + 1, at[i + 1]);
      const report = id === "answer" ? section.findIndex((line) => line.trimEnd() === REPORT_HEADING) : -1;
      const value = (report < 0 ? section : section.slice(0, report)).join("\n").trim();
      const text = id === "line" ? withoutFence(value) : value;
      return [id, text === NO_RESPONSE ? "" : text];
    }),
  );
}

/** GitHub puts the player's line in a code block (`render` in the form); this takes that one off. */
function withoutFence(text: string): string {
  const lines = text.split("\n");
  const open = /^(`{3,})[^`]*$/.exec(lines[0] ?? "")?.[1];
  const close = lines.at(-1)?.trimEnd() ?? "";
  if (!open || lines.length < 2 || !/^`+$/.test(close) || close.length < open.length) return text;
  return lines.slice(1, -1).join("\n").trim();
}

/** GitHub gives labels as objects, or as plain names. */
function isRemoved(labels: unknown): boolean {
  if (!Array.isArray(labels)) return false;
  return labels.some((label: unknown) => {
    const name = typeof label === "string" ? label : property(label, "name");
    return typeof name === "string" && name.trim().toLowerCase() === REMOVED_LABEL;
  });
}

function property(value: unknown, key: string): unknown {
  return typeof value === "object" && value !== null ? (value as Record<string, unknown>)[key] : undefined;
}
