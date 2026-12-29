// Where the published lists and the page that shows them are, beside the app.
// No DOM and no network, so the app, the build and the scripts that publish
// share it.

import type { Entry } from "./entry";

/** The folder of the site that holds the lists, and nothing else. */
export const LIST_FOLDER = "list";

/** Pipit's own published site. A fork that publishes its lists changes this for its desktop app. */
export const PUBLISHED_SITE = "https://louismareau.github.io/pipit/";

/**
 * The site whose lists the app reads: the one it is served from (`base`), or
 * the published one in the desktop app, whose bundled copy has none.
 */
export function listSite(desktop: boolean, base: string): string {
  return desktop ? PUBLISHED_SITE : base;
}

/** The address of a console's list; `base` is where the app is served from, with its last slash. */
export function listAddress(base: string, console: Entry["console"]): string {
  return `${base}${LIST_FOLDER}/${console}.json`;
}

/**
 * Matches a list's path, wherever the app is served from. The service worker
 * answers every page it does not know with the app, so it must leave these alone.
 */
export const LIST_PATH = new RegExp(`/${LIST_FOLDER}/\\w+\\.json(?:\\?|$)`);

/** The folder of the page that shows the lists. Not `list`, which every publish replaces. */
export const PAGE_FOLDER = "games";

/** The address of the list page, open at a console. */
export function pageAddress(base: string, console: Entry["console"]): string {
  return `${base}${PAGE_FOLDER}/#${console}`;
}

/** Matches the list page's path, with or without its last slash, for the service worker as `LIST_PATH` is. */
export function pagePath(base: string): RegExp {
  const start = base.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return new RegExp(`^${start}${PAGE_FOLDER}(?:/|/index\\.html)?(?:\\?|$)`);
}
