// The published game lists, for the library: connects the keeper
// (features/gamelist/keep.ts) to the network, the storage and the window.

import { listSite } from "../features/gamelist/address";
import { ListKeeper } from "../features/gamelist/keep";
import type { ListIndexes } from "../features/gamelist/lookup";
import { isDesktop } from "./desktop";
import { getListCopy, putListCopy } from "./storage";

/**
 * Reads the kept lists and downloads the published ones, now and when the app
 * is looked at again much later. Returns at once; `onChange` is given the
 * lists as they come, and is never called when there are none.
 */
export function followLists(onChange: (lists: ListIndexes) => void): void {
  const keeper = new ListKeeper(
    {
      site: listSite(isDesktop(), import.meta.env.BASE_URL),
      fetch: (url, init) => fetch(url, init),
      read: getListCopy,
      write: putListCopy,
      // Not performance.now(), which may stand still while the device sleeps.
      now: Date.now,
    },
    onChange,
  );
  void keeper.start();
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible") void keeper.shown();
  });
}
