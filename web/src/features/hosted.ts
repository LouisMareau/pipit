// The rules of a hosted game screen: a program whose own window the desktop
// shell takes into Pipit's (Pokémon Infinite Fusion 2), drawn where Pipit
// draws a game. Pure logic only, so it can be tested without a shell; the
// screen itself is ui/hosted-game.ts. Shell side and findings: the vault note
// "Pokémon Infinite Fusion 2 hosted in the game screen: shell".

import { Key } from "../types";

/** The game's picture: Infinite Fusion 2 draws 640×480. */
export const HOSTED_ASPECT = 4 / 3;

/** Where the game's window goes, in CSS pixels of the viewport (what `host_place` takes). */
export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/**
 * The largest box of `aspect` that fits `area`, centred in it, in whole CSS
 * pixels (the shell rounds outwards to device pixels). Empty when the area is.
 */
export function fitBox(area: Rect, aspect: number = HOSTED_ASPECT): Rect {
  if (!(area.width > 0) || !(area.height > 0) || !(aspect > 0)) return { x: Math.round(area.x), y: Math.round(area.y), width: 0, height: 0 };
  const width = Math.floor(Math.min(area.width, area.height * aspect));
  const height = Math.floor(Math.min(area.height, width / aspect));
  return {
    x: Math.round(area.x + (area.width - width) / 2),
    y: Math.round(area.y + (area.height - height) / 2),
    width,
    height,
  };
}

/** True when two boxes are the same, so an unchanged layout is not sent again. */
export function sameRect(a: Rect | null, b: Rect | null): boolean {
  return !!a && !!b && a.x === b.x && a.y === b.y && a.width === b.width && a.height === b.height;
}

/**
 * The game's keys for Pipit's buttons (controller and touch), after Pokémon
 * Essentials' default bindings, which the game keeps: C uses, X goes back
 * (and opens the menu, like Start), Z is the action key, Q and W page.
 * Several buttons may share a key. The keyboard is not mapped: its keys
 * reach the game as they are, with the game's own bindings.
 */
export const PAD_KEYS: Readonly<Record<number, string>> = {
  [Key.A]: "KeyC",
  [Key.B]: "KeyX",
  [Key.Start]: "Escape",
  [Key.Select]: "KeyZ",
  [Key.X]: "KeyZ",
  [Key.Right]: "ArrowRight",
  [Key.Left]: "ArrowLeft",
  [Key.Up]: "ArrowUp",
  [Key.Down]: "ArrowDown",
  [Key.L]: "KeyQ",
  [Key.R]: "KeyW",
};

/** The game keys held for a set of Pipit buttons (`Key` bits). */
export function padCodes(keys: number): Set<string> {
  const codes = new Set<string>();
  for (const [bit, code] of Object.entries(PAD_KEYS)) {
    if (keys & Number(bit)) codes.add(code);
  }
  return codes;
}

/**
 * The presses and releases that take the game from the buttons held in
 * `before` to those in `after`. A key shared by two buttons stays down
 * while either is held. Releases come first.
 */
export function padChanges(before: number, after: number): { code: string; down: boolean }[] {
  const was = padCodes(before);
  const now = padCodes(after);
  const changes: { code: string; down: boolean }[] = [];
  for (const code of was) if (!now.has(code)) changes.push({ code, down: false });
  for (const code of now) if (!was.has(code)) changes.push({ code, down: true });
  return changes;
}

/** What a keyboard event says about forwarding it to the game. */
export interface KeyLike {
  code: string;
  altKey: boolean;
  metaKey: boolean;
  repeat: boolean;
}

/**
 * Whether a key from Pipit's keyboard goes to the game. Not Tab, which moves
 * the focus to Pipit's own buttons; nothing with Alt or the Windows key, so
 * Alt+Enter (the game's own fullscreen, which would leave Pipit's window)
 * and the system's shortcuts stay out; no auto-repeats, since the game
 * holds a key down by itself.
 */
export function forwardsKey(e: KeyLike): boolean {
  if (e.repeat || e.altKey || e.metaKey) return false;
  if (e.code === "" || e.code === "Tab" || e.code.startsWith("Alt") || e.code.startsWith("Meta")) return false;
  return true;
}

/** Where a hosted screen stands. */
export type HostedPhase =
  /** Nothing hosted. */
  | { phase: "idle" }
  /**
   * Launch asked for; `runId` once the shell has answered. The window may
   * be taken in before that answer arrives: `early` keeps the latest such
   * report (or its exit) until the run id tells whether it is ours.
   */
  | { phase: "starting"; runId: string | null; early?: { runId: string; attached: boolean; exited?: boolean } }
  /** The game's window is in Pipit's. */
  | { phase: "playing"; runId: string }
  /** Stop asked for; the exit is awaited. */
  | { phase: "stopping"; runId: string };

export type HostedEvent =
  | { type: "launch" }
  | { type: "launched"; runId: string }
  | { type: "launch-failed" }
  | { type: "attached"; runId: string; attached: boolean }
  | { type: "stop" }
  | { type: "stop-failed" }
  | { type: "exited"; runId: string };

/**
 * The next phase. Events for another run are ignored. At start-up the shell
 * reports attached, detached, attached within a few milliseconds (SDL makes
 * a throwaway window first), possibly before the launch's answer: each one
 * moves the phase, and the last one wins.
 */
export function hostedStep(state: HostedPhase, event: HostedEvent): HostedPhase {
  const runId = state.phase === "idle" ? null : state.runId;
  switch (event.type) {
    case "launch":
      return state.phase === "idle" ? { phase: "starting", runId: null } : state;
    case "launched": {
      if (state.phase !== "starting" || state.runId !== null) return state;
      const early = state.early?.runId === event.runId ? state.early : undefined;
      if (early?.exited) return { phase: "idle" };
      return early?.attached ? { phase: "playing", runId: event.runId } : { phase: "starting", runId: event.runId };
    }
    case "launch-failed":
      return state.phase === "starting" && state.runId === null ? { phase: "idle" } : state;
    case "attached":
      if (state.phase === "starting" && runId === null) {
        if (state.early?.exited && state.early.runId === event.runId) return state;
        return { phase: "starting", runId: null, early: { runId: event.runId, attached: event.attached } };
      }
      if (event.runId !== runId || state.phase === "stopping") return state;
      return event.attached ? { phase: "playing", runId: event.runId } : { phase: "starting", runId: event.runId };
    case "stop":
      return runId !== null ? { phase: "stopping", runId } : state;
    case "stop-failed":
      return state.phase === "stopping" ? { phase: "playing", runId: state.runId } : state;
    case "exited":
      if (state.phase === "starting" && runId === null) {
        return { phase: "starting", runId: null, early: { runId: event.runId, attached: false, exited: true } };
      }
      return event.runId === runId ? { phase: "idle" } : state;
  }
}

/** What the screen says over the game's box, or `null` once the game shows there. */
export function hostedStatus(state: HostedPhase, name: string): string | null {
  switch (state.phase) {
    case "starting":
      return `Starting ${name}…`;
    case "stopping":
      return `Stopping ${name}…`;
    default:
      return null;
  }
}
