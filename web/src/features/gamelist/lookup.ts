// Which line of the published lists is about a game in the library. Worked out
// on the device: nothing here, or anywhere else, asks a server about a game.
// No DOM and no network. The rules are in docs/research/game-lights-in-app.md.

import type { RomEntry } from "../../types";
import type { ListedSystem } from "./entry";
import { fileFingerprint } from "./identity";
import type { PageGame, PageList } from "./page";
import { groupKey } from "./rules";

/** A console's list, its games by `groupKey`. */
export type ListIndex = ReadonlyMap<string, PageGame>;

/** The lists there are; a console without one is absent. */
export type ListIndexes = Partial<Record<ListedSystem, ListIndex>>;

export function indexList(console: ListedSystem, list: PageList): ListIndex {
  return new Map(list.games.map((game) => [groupKey({ console, ...game }), game]));
}

/**
 * The listed game that is this very file; null when there is none. Console,
 * name, number and fingerprint must all be the same: a near match is how a ROM
 * hack would take the original's light. Its text is what strangers sent: show
 * it as text, never as HTML.
 */
export function lightOf(lists: ListIndexes, { id, system = "gba", header }: Pick<RomEntry, "id" | "system" | "header">): PageGame | null {
  if (system === "ps1" || !header || (!header.name && !header.number)) return null;
  const { name, number } = header;
  return lists[system]?.get(groupKey({ console: system, name, number, fingerprint: fileFingerprint(id) })) ?? null;
}
