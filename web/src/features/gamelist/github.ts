// An entry as a new, filled-in entry on Pipit's GitHub page: its text, and the
// address that opens it. No DOM, and building either makes no request.

import { parseEntry } from "./entry";
import { formFields, formTitle, type FormField } from "./form";

/** Where entries go. A fork that wants its own changes this. */
export const NEW_ENTRY = "https://github.com/LouisMareau/pipit/issues/new";
/** The form's file in .github/ISSUE_TEMPLATE/. */
export const TEMPLATE = "game-report.yml";

export interface GithubEntry {
  title: string;
  fields: FormField[];
}

/**
 * What GitHub's form is filled with. The entry is cleaned here again, so
 * nothing but its known fields can go out, whatever the caller holds. Throws
 * when it is not an entry.
 */
export function githubEntry(value: unknown): GithubEntry {
  const entry = parseEntry(value);
  if (!entry) throw new Error("Not a game entry");
  return { title: formTitle(entry), fields: formFields(entry) };
}

/**
 * The address of the filled-in form. `labels` must never be added: GitHub
 * answers 404 to anyone who may not label. The caps on an entry keep the
 * address well under the length GitHub refuses (tested in sender.test.mjs).
 */
export function newEntryUrl(value: unknown): string {
  const { title, fields } = githubEntry(value);
  const query = new URLSearchParams({ template: TEMPLATE, title });
  for (const { id, value: text } of fields) if (text) query.append(id, text);
  return `${NEW_ENTRY}?${query}`;
}
