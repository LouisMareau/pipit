// Where a player's finished entry goes. This is the one part to replace when
// entries go somewhere else than GitHub: write another `Sender` and export it
// as `sender`. The window that asks the question knows only this interface.

import { isDesktop, openReport } from "../platform/desktop";
import type { Entry } from "./gamelist/entry";
import { githubEntry, newEntryUrl } from "./gamelist/github";

/** What the player reads before anything goes out: exactly what `send` delivers. */
export interface Preview {
  title: string | null;
  fields: { heading: string; value: string }[];
}

export type Delivery =
  /** Handed to a page where the player finishes it. `link` opens the same page. */
  | { ok: true; state: "opened"; link?: string }
  /** Delivered for good; no sender does this yet. */
  | { ok: true; state: "sent" }
  | { ok: false; reason: "blocked" | "failed"; link?: string };

export interface Sender {
  /** What the player must know before the click. */
  notice: string;
  /** The words on the button. */
  action: string;
  /** Makes no request. */
  preview(entry: Entry): Preview;
  /** Call it straight from the click, with nothing awaited before: browsers block a page opened later. */
  send(entry: Entry): Promise<Delivery>;
}

/** Opens a filled-in entry on GitHub. The player sends it there, which Pipit cannot see. */
export const githubSender: Sender = {
  notice:
    "Sending opens a filled-in entry on GitHub, and you send it from there. " +
    "You need a free GitHub account. The entry and your GitHub name are public.",
  action: "Open on GitHub",

  preview(entry) {
    const { title, fields } = githubEntry(entry);
    return { title, fields: fields.map(({ heading, value }) => ({ heading, value })) };
  },

  // Nothing may be awaited before `window.open`, or browsers block the page.
  async send(entry) {
    const link = newEntryUrl(entry);
    if (isDesktop()) {
      // The desktop app's window opens no pages: its shell does, in the player's browser.
      const opened = await openReport(link);
      if (opened.ok) return { ok: true, state: "opened" };
      console.warn("could not open the entry", opened.code, opened.message);
      return { ok: false, reason: "failed", link };
    }
    // Asking for `noopener` would always return null, and hide a blocked page.
    const page = window.open(link, "_blank");
    if (!page) return { ok: false, reason: "blocked", link };
    page.opener = null;
    return { ok: true, state: "opened", link };
  },
};

/** The sender in use. */
export const sender: Sender = githubSender;
