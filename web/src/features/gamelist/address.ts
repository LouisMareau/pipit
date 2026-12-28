// Where the published lists are, beside the app. No DOM and no network, so the
// app, the build and the scripts that publish share it.

import type { Entry } from "./entry";

/** The folder of the site that holds the lists, and nothing else. */
export const LIST_FOLDER = "list";

/** The address of a console's list; `base` is where the app is served from, with its last slash. */
export function listAddress(base: string, console: Entry["console"]): string {
  return `${base}${LIST_FOLDER}/${console}.json`;
}

/**
 * Matches a list's path, wherever the app is served from. The service worker
 * answers every page it does not know with the app, so it must leave these alone.
 */
export const LIST_PATH = new RegExp(`/${LIST_FOLDER}/\\w+\\.json(?:\\?|$)`);
