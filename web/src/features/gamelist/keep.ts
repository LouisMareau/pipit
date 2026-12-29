// Gets the published lists for the library and keeps the last good copy of each
// for offline use. It knows nothing of the library, so what it asks for cannot
// depend on it: always the same files, whatever games are there. Nothing here
// fails: without a list there is simply nothing to show. The network and the
// storage are given to it, so `npm test` runs it. The rules are in
// docs/research/game-lights-in-app.md.

import { listAddress } from "./address";
import { CONSOLES, type ListedSystem } from "./entry";
import { indexList, type ListIndex, type ListIndexes } from "./lookup";
import { readList } from "./page";

/** Coming back to the app asks again only when the last time is longer ago than this. */
export const ASK_AGAIN_MS = 60 * 60 * 1000;

/** "no-cache" asks the server even when the browser holds a copy. The rest tells it nothing about the player or the page. */
const REQUEST = { cache: "no-cache", credentials: "omit", referrerPolicy: "no-referrer" } as const satisfies RequestInit;

export interface ListSource {
  /** The site the lists are on, with its last slash (`listSite`). */
  site: string;
  fetch: (url: string, init: RequestInit) => Promise<Pick<Response, "ok" | "text">>;
  /** The copy `write` kept: the file's text, or null when there is none. */
  read: (console: ListedSystem) => Promise<string | null>;
  write: (console: ListedSystem, text: string) => Promise<void>;
  /** Milliseconds, from any start. */
  now: () => number;
}

export class ListKeeper {
  // Written out, not declared in the constructor's parameters: Node only strips types.
  private readonly source: ListSource;
  private readonly onChange: (lists: ListIndexes) => void;
  private lists: ListIndexes = {};
  private askedAt = -Infinity;

  /** `onChange` is given every list there is, each time one is read or replaced. */
  constructor(source: ListSource, onChange: (lists: ListIndexes) => void) {
    this.source = source;
    this.onChange = onChange;
  }

  /** Once, when the app starts: the kept copies first, then the published lists. */
  async start(): Promise<void> {
    this.askedAt = this.source.now();
    await Promise.all(CONSOLES.map((console) => this.readCopy(console)));
    await this.download();
  }

  /** The app is looked at again. */
  async shown(): Promise<void> {
    if (this.source.now() - this.askedAt > ASK_AGAIN_MS) await this.download();
  }

  private async download(): Promise<void> {
    this.askedAt = this.source.now();
    await Promise.all(CONSOLES.map((console) => this.downloadOne(console)));
  }

  private async readCopy(console: ListedSystem): Promise<void> {
    const text = await this.source.read(console).catch(() => null);
    // Checked again: the Pipit that kept it may have read lists differently.
    const list = text === null ? null : parse(console, text);
    if (list) this.put(console, list);
  }

  /** Only a list that can be read replaces the one there is, and its copy. */
  private async downloadOne(console: ListedSystem): Promise<void> {
    let text: string;
    try {
      const response = await this.source.fetch(listAddress(this.source.site, console), REQUEST);
      if (!response.ok) return;
      text = await response.text();
    } catch {
      return;
    }
    const list = parse(console, text);
    if (!list) return;
    this.put(console, list);
    // Not kept (a full disk, say): this list still shows until the app closes.
    await this.source.write(console, text).catch(() => {});
  }

  private put(console: ListedSystem, list: ListIndex): void {
    this.lists = { ...this.lists, [console]: list };
    this.onChange(this.lists);
  }
}

/** The list in a file's text; null when it is not this console's list. */
function parse(console: ListedSystem, text: string): ListIndex | null {
  try {
    const list = readList(console, JSON.parse(text));
    return list === "unreadable" ? null : indexList(console, list);
  } catch {
    return null;
  }
}
