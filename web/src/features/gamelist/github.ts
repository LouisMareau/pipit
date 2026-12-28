// An entry as a new, filled-in entry on Pipit's GitHub page: its text, and the
// address that opens it. No DOM, and building either makes no request.

import { parseEntry, type Entry } from "./entry";
import { formFields, formTitle, type FormField } from "./form";
import { fitReport } from "./report";

/** Where entries go. A fork that wants its own changes this. */
export const NEW_ENTRY = "https://github.com/LouisMareau/pipit/issues/new";
/** The form's file in .github/ISSUE_TEMPLATE/. */
export const TEMPLATE = "game-report.yml";

/**
 * The longest address, and the longest once GitHub's sign-in page has encoded
 * it again for someone who is signed out. Measured: GitHub kept 6,000
 * characters and failed at 7,000. The desktop shell refuses more than the
 * first (desktop/src-tauri/src/report.rs).
 */
export const MAX_ADDRESS = 4000;
export const MAX_SIGN_IN = 6000;

export interface GithubEntry {
  title: string;
  fields: FormField[];
}

/**
 * What GitHub's form is filled with. The entry is cleaned here again, so
 * nothing but its known fields can go out, whatever the caller holds, and its
 * report is cut to what the address can carry. Throws when it is not an entry.
 */
export function githubEntry(value: unknown): GithubEntry {
  const entry = parseEntry(value);
  if (!entry) throw new Error("Not a game entry");
  const { report, ...rest } = entry;
  if (!report) return filledIn(rest);
  return filledIn({ ...rest, report: fitReport(report, (shorter) => fits(address(filledIn({ ...rest, report: shorter })))) });
}

function filledIn(entry: Entry): GithubEntry {
  return { title: formTitle(entry), fields: formFields(entry) };
}

function fits(url: string): boolean {
  return url.length <= MAX_ADDRESS && signInAddress(url).length <= MAX_SIGN_IN;
}

/** Where GitHub sends someone who opens `url` signed out. */
export function signInAddress(url: string): string {
  return `https://github.com/login?return_to=${encodeURIComponent(url)}`;
}

/**
 * The address of the filled-in form. `labels` must never be added: GitHub
 * answers 404 to anyone who may not label. The caps on an entry, and the cut
 * of its report, keep the address under the length GitHub refuses (tested in
 * sender.test.mjs and report.test.mjs).
 */
export function newEntryUrl(value: unknown): string {
  return address(githubEntry(value));
}

function address({ title, fields }: GithubEntry): string {
  const query = new URLSearchParams({ template: TEMPLATE, title });
  for (const { id, value: text } of fields) if (text) query.append(id, text);
  return `${NEW_ENTRY}?${query}`;
}
