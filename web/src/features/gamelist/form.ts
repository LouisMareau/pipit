// The fields of an entry as people read them: the one table behind the window,
// the address that fills in GitHub's form, the form itself
// (.github/ISSUE_TEMPLATE/game-report.yml) and the list job that reads sent
// entries back. No DOM and no network. The reasons are in
// docs/research/game-report-sending.md.
//
// Sent entries hold the headings and wordings, so changing one breaks reading
// the older ones.

import type { Answer, Entry, ListedSystem } from "./entry";

export const CONSOLE_WORDS: Record<ListedSystem, string> = {
  gbc: "Game Boy / Color",
  gba: "Game Boy Advance",
  nds: "DS",
};

export const ANSWER_WORDS: Record<Answer, string> = { yes: "Yes", no: "No", crashed: "Crashed" };

interface Field {
  /** The field's id in GitHub's form, and so its name in the address. */
  id: string;
  heading: string;
  text: (entry: Entry) => string;
}

/**
 * In the order they are shown and sent. The player's line stays last: whoever
 * reads an entry back takes everything after its heading, so a line that
 * imitates a heading cannot replace another field.
 */
export const FIELDS: readonly Field[] = [
  { id: "console", heading: "Console", text: (entry) => CONSOLE_WORDS[entry.console] },
  { id: "game-name", heading: "Game name", text: (entry) => entry.name },
  { id: "game-number", heading: "Game number", text: (entry) => entry.number },
  { id: "file-fingerprint", heading: "File fingerprint", text: (entry) => entry.fingerprint },
  { id: "pipit-version", heading: "Pipit version", text: (entry) => entry.version },
  { id: "answer", heading: "Does it work?", text: (entry) => ANSWER_WORDS[entry.answer] },
  { id: "report", heading: "Pipit report", text: (entry) => entry.report ?? "" },
  { id: "line", heading: "In your own words", text: (entry) => entry.line },
];

export interface FormField {
  id: string;
  heading: string;
  value: string;
}

/** Every field of the entry, the empty ones included. */
export function formFields(entry: Entry): FormField[] {
  return FIELDS.map(({ id, heading, text }) => ({ id, heading, value: text(entry) }));
}

/** For people reading the page; nothing reads it back, and it never holds the player's line. */
export function formTitle({ name, number, console, answer }: Entry): string {
  const game = [number, console.toUpperCase()].filter(Boolean).join(", ");
  return `Game report: ${name || "Untitled"} (${game}): ${ANSWER_WORDS[answer]}`;
}

/** The console or answer that `text` words, ignoring case and outer spaces; null when none does. */
export function fromWords<K extends string>(words: Record<K, string>, text: string): K | null {
  const wanted = text.trim().toLowerCase();
  return (Object.keys(words) as K[]).find((key) => words[key].toLowerCase() === wanted) ?? null;
}
