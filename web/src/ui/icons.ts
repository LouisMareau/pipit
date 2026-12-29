// Inline SVG icons for the toolbar and dialogs. All draw with `currentColor`, so
// a button's active/inactive colours apply to them unchanged. The four
// PlayStation buttons were drawn for Pipit (docs/sources.md); where the older ones come
// from was not recorded.

import type { ControlScheme } from "../types";
import { PS1_SCHEME } from "../types";

const PATHS = {
  back: '<path d="M15 5l-7 7 7 7" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>',
  pause: '<rect x="6" y="5" width="4.5" height="14" rx="1.2"/><rect x="13.5" y="5" width="4.5" height="14" rx="1.2"/>',
  fastForward:
    '<path d="M3 6.4v11.2c0 .9 1 1.5 1.8 1l8-5.6c.7-.5.7-1.5 0-2l-8-5.6c-.8-.5-1.8.1-1.8 1z"/>' +
    '<path d="M12 6.4v11.2c0 .9 1 1.5 1.8 1l8-5.6c.7-.5.7-1.5 0-2l-8-5.6c-.8-.5-1.8.1-1.8 1z"/>',
  camera:
    '<path fill-rule="evenodd" d="M9 4.5h6l1.4 2.5H20a2 2 0 0 1 2 2V18a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2h3.6L9 4.5z' +
    'M12 9.2a3.8 3.8 0 1 0 0 7.6 3.8 3.8 0 0 0 0-7.6z"/><circle cx="12" cy="13" r="2.2"/>',
  gear:
    '<path d="M12 15.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zm7.4-2.5c.1-.3.1-.7.1-1s0-.7-.1-1l2.1-1.6c.2-.2.2-.4.1-.6l-2-3.5c-.1-.2-.4-.3-.6-.2l-2.5 1c-.5-.4-1.1-.7-1.7-1l-.4-2.6c0-.2-.2-.4-.5-.4h-4c-.2 0-.4.2-.5.4l-.4 2.6c-.6.3-1.2.6-1.7 1l-2.5-1c-.2-.1-.5 0-.6.2l-2 3.5c-.1.2-.1.5.1.6L4.6 11c-.1.3-.1.7-.1 1s0 .7.1 1l-2.1 1.6c-.2.2-.2.4-.1.6l2 3.5c.1.2.4.3.6.2l2.5-1c.5.4 1.1.7 1.7 1l.4 2.6c0 .2.2.4.5.4h4c.2 0 .4-.2.5-.4l.4-2.6c.6-.3 1.2-.6 1.7-1l2.5 1c.2.1.5 0 .6-.2l2-3.5c.1-.2.1-.5-.1-.6L19.4 13z"/>',
  more: '<circle cx="5" cy="12" r="2.1"/><circle cx="12" cy="12" r="2.1"/><circle cx="19" cy="12" r="2.1"/>',
  menu: '<path d="M5 7h14M5 12h14M5 17h14" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"/>',
  close: '<path d="M6 6l12 12M18 6L6 18" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"/>',
  sync: '<path d="M4 9h13l-3.5-3.5M20 15H7l3.5 3.5" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="19" cy="6" r="3"/>',
  info:
    '<circle cx="12" cy="12" r="9.2" fill="none" stroke="currentColor" stroke-width="2"/>' +
    '<path d="M12 10.8v6" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/><circle cx="12" cy="7.5" r="1.35"/>',
  // The PlayStation's four round buttons, as plain shapes of Pipit's own.
  padCross: '<path d="M6.5 6.5l11 11M17.5 6.5l-11 11" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"/>',
  padCircle: '<circle cx="12" cy="12" r="6.6" fill="none" stroke="currentColor" stroke-width="2.4"/>',
  padSquare: '<rect x="6" y="6" width="12" height="12" rx="1.2" fill="none" stroke="currentColor" stroke-width="2.4"/>',
  padTriangle: '<path d="M12 5.4l7.2 12.2H4.8z" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linejoin="round"/>',
} as const;

export type IconName = keyof typeof PATHS;

export function icon(name: IconName, size = 20): string {
  return `<svg viewBox="0 0 24 24" width="${size}" height="${size}" aria-hidden="true" fill="currentColor">${PATHS[name]}</svg>`;
}

/** A chevron pointing up, down, left or right (for the touch D-pad). */
export function chevron(direction: "up" | "down" | "left" | "right", size = 18): string {
  const rotate = { up: 90, down: -90, left: 0, right: 180 }[direction];
  return (
    `<svg viewBox="0 0 24 24" width="${size}" height="${size}" aria-hidden="true" style="transform: rotate(${rotate}deg)">` +
    '<path d="M15 5l-7 7 7 7" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/></svg>'
  );
}

/** The picture for each of the PlayStation's four round buttons, by where the key sits. */
export const PS1_BUTTON_ICONS = { A: "padCircle", B: "padCross", X: "padTriangle", Y: "padSquare" } as const satisfies Record<string, IconName>;

/** What a button or action is called in a list, with its picture where it has one. */
export function actionLabel(scheme: ControlScheme, action: keyof ControlScheme["labels"]): string {
  const picture = scheme === PS1_SCHEME && action in PS1_BUTTON_ICONS ? PS1_BUTTON_ICONS[action as keyof typeof PS1_BUTTON_ICONS] : null;
  return `${picture ? `${icon(picture, 16)} ` : ""}${scheme.labels[action]}`;
}
