// The desktop app (the Tauri shell) loads the same files as the website, so it
// is told apart at run time. Tauri v2 always injects `__TAURI_INTERNALS__` into
// its webview; `__TAURI__` only appears with `withGlobalTauri`, which is off.

/** True only inside the desktop app; false in a browser, on a phone and in the installed PWA. */
export function isDesktop(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

// The launch bridge: the shell's own commands for picking a folder and starting
// a program in it (design: docs/research/desktop-launch-bridge.md). The page
// only ever holds opaque ids; the shell keeps the paths and re-checks them.
// `@tauri-apps/api` is imported on first use and only inside the shell, so the
// website and phone builds never load it.

/** Why a call did not happen: one of the shell's error codes, or `not_available` (no shell, or the call was refused). */
export type BridgeCode =
  | "not_available"
  | "folder_too_broad"
  | "folder_unreadable"
  | "dialog_failed"
  | "unknown_folder"
  | "bad_file_name"
  | "not_found"
  | "not_a_file"
  | "outside_folder"
  | "unsupported_type"
  | "unknown_id"
  | "unknown_executable"
  | "file_missing"
  | "already_running"
  | "bad_args"
  | "spawn_failed"
  | "unknown_run"
  | "stop_failed"
  // Pokémon Infinite Fusion 2's folder: its `message` is the sentence to show.
  | "not_the_game"
  | "game_no_program"
  | "game_ambiguous"
  // Save slots (Pokémon Infinite Fusion 2).
  | "unknown_slot"
  | "no_saves"
  | "saves_unreadable"
  | "backup_failed"
  | "hold_failed"
  // A hosted game (one whose window sits inside Pipit's).
  | "host_failed"
  | "not_hosted"
  | "not_attached"
  | "bad_rect"
  | "unknown_key"
  | "bad_volume"
  // Opening an entry on GitHub.
  | "bad_address"
  | "open_failed"
  // Rebuilding Pipit from its source folder.
  | "busy"
  | "not_built"
  | "game_running";

export type BridgeResult<T> =
  | { ok: true; value: T }
  /** `runId` is set with `already_running`: the run still alive. */
  | { ok: false; code: BridgeCode; message?: string; runId?: string };

export interface PickedFolder {
  folderId: string;
  /** The folder as the user picked it, for showing only. */
  displayPath: string;
}

export interface CheckedExecutable {
  executableId: string;
  folderId: string;
  fileName: string;
  folderPath: string;
}

export interface RegistryListing {
  folders: { folderId: string; displayPath: string; exists: boolean }[];
  executables: { executableId: string; folderId: string; fileName: string; exists: boolean }[];
}

export interface Run {
  runId: string;
  executableId: string;
  pid: number;
}

export interface RunExit {
  runId: string;
  executableId: string;
  /** The exit code; a Windows code above 0x7FFFFFFF arrives negative (`code >>> 0` gives it back). */
  code: number | null;
  /** The signal that ended it (Unix only). */
  signal: number | null;
  /** True when the exit followed a `stop`. */
  stopped: boolean;
  /**
   * Save slots set aside for the run that came back beside a newer save of
   * the same name, under `keptAs`. Missing from shells before the save pick.
   */
  saveClashes?: SaveClash[];
}

/** A save slot of a game, as the shell finds it on disk. */
export interface SaveSlot {
  /** The slot's name as the game shows it, such as "File A". */
  name: string;
  size: number;
  /** The file's modified time, in milliseconds since 1970 (0 if unknown). */
  modifiedMs: number;
}

export interface SaveClash {
  slot: string;
  /** The file name the held save came back under, beside the game's newer one. */
  keptAs: string;
}

const NOT_AVAILABLE = { ok: false, code: "not_available" } as const;

let core: Promise<typeof import("@tauri-apps/api/core")> | null = null;
let events: Promise<typeof import("@tauri-apps/api/event")> | null = null;

/** A refusal from a command is `{ code, message, runId? }`; anything else (no permission, no such command) is not available. */
function failure(error: unknown): BridgeResult<never> {
  if (typeof error === "object" && error !== null && typeof (error as { code?: unknown }).code === "string") {
    const { code, message, runId } = error as { code: BridgeCode; message?: string; runId?: string };
    return { ok: false, code, message, runId };
  }
  return { ok: false, code: "not_available", message: String(error) };
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<BridgeResult<T>> {
  if (!isDesktop()) return NOT_AVAILABLE;
  try {
    core ??= import("@tauri-apps/api/core");
    return { ok: true, value: await (await core).invoke<T>(command, args) };
  } catch (error) {
    return failure(error);
  }
}

async function on<T>(event: string, handler: (payload: T) => void): Promise<BridgeResult<() => void>> {
  if (!isDesktop()) return NOT_AVAILABLE;
  try {
    events ??= import("@tauri-apps/api/event");
    const unlisten = await (await events).listen<T>(event, (e) => handler(e.payload));
    return { ok: true, value: unlisten };
  } catch (error) {
    return failure(error);
  }
}

/** Opens the native folder picker; `null` when the user cancels. */
export const pickFolder = () => call<PickedFolder | null>("pick_folder");

/** Checks that `fileName` is a program directly inside the picked folder, and makes it launchable. */
export const checkExecutable = (folderId: string, fileName: string) =>
  call<CheckedExecutable>("check_executable", { folderId, fileName });

/**
 * Opens the folder picker for Pokémon Infinite Fusion 2; the shell finds the
 * game in the picked folder or one folder down and makes its own program (never
 * a launcher) launchable, in the game's folder. `null` when the user cancels.
 */
export const pickInfiniteFusion = () => call<CheckedExecutable | null>("pick_infinite_fusion");

/** Every folder and program the user added, each re-checked on disk. */
export const listRegistry = () => call<RegistryListing>("list_registry");

/** Removes a program, or a folder with its programs. */
export const forget = (id: string) => call<boolean>("forget", { id });

/**
 * Starts a program the user added, in its folder; each argument reaches it as
 * is, never through a shell. `hosted` (Windows only) takes its window into
 * Pipit's: `onHosted` says when, `hostPlace` puts it, and closing Pipit ends it.
 */
export const launch = (executableId: string, args: string[] = [], hosted = false) =>
  call<{ runId: string; pid: number }>("launch", { executableId, args, ...(hosted ? { hosted } : {}) });

/** The save slots of a kind of game (only "infinite-fusion-2" has any), as they are on disk now. */
export const listSaveSlots = (kind: string) => call<SaveSlot[]>("list_save_slots", { kind });

/**
 * Makes the next `launch` of this Pokémon Infinite Fusion 2 entry open `slot`:
 * that launch sets the other slots aside until the game ends. Call it right
 * before `launch`; an unused pick expires.
 */
export const pickSaveSlot = (executableId: string, slot: string) =>
  call<boolean>("pick_save_slot", { executableId, slot });

/** Ends a run (and on Windows the programs it started). */
export const stop = (runId: string) => call<boolean>("stop", { runId });

/** Runs still alive, for a page that reloaded while a program ran. */
export const listRuns = () => call<Run[]>("list_runs");

/** How a hosted game's window sits: over the page's box and taking its mouse and touch, seen under the page (which takes the input), or not shown. */
export type HostLayer = "front" | "behind" | "hidden";

/** When a hosted game's window is taken into Pipit's (`attached`) and when it is gone. */
export interface HostedChange {
  runId: string;
  attached: boolean;
}

/**
 * Puts a hosted game's window over `rect` (CSS pixels of the viewport) at the
 * page's `devicePixelRatio`. Works before the window exists: it is applied
 * when the window is taken in. The page only shows the game where it leaves
 * itself transparent.
 */
export const hostPlace = (runId: string, rect: { x: number; y: number; width: number; height: number }, layer: HostLayer) =>
  call<boolean>("host_place", { runId, rect, scale: window.devicePixelRatio || 1, layer });

/** Presses (`down`) or releases a key of a hosted game, named by `KeyboardEvent.code`; it goes to the game's window only. */
export const hostKey = (runId: string, code: string, down: boolean) => call<boolean>("host_key", { runId, code, down });

/**
 * Sets a hosted game's own sound: it plays through its own audio session
 * (as in the system mixer), which Pipit's page audio cannot reach. Applied as
 * soon as the game has made a sound; Pipit puts the game's earlier mixer
 * level back when it closes.
 */
export const hostVolume = (runId: string, volume: number, muted: boolean) => call<boolean>("host_volume", { runId, volume, muted });

/** Calls `handler` when a hosted game's window is taken in or is gone; at start-up expect true, false, true. */
export const onHosted = (handler: (change: HostedChange) => void) => on("desktop://hosted", handler);

/** Calls `handler` each time a program starts; the value is the function that stops listening. */
export const onStarted = (handler: (run: Run) => void) => on("desktop://started", handler);

/** Calls `handler` once per run when its program exits; the value is the function that stops listening. */
export const onExited = (handler: (exit: RunExit) => void) => on("desktop://exited", handler);

/**
 * Opens a filled-in entry on GitHub in the player's own browser. The shell
 * refuses any address but Pipit's form with its own fields (`bad_address`).
 */
export const openReport = (url: string) => call<boolean>("open_report", { url });

// Rebuilding Pipit (a desktop build made from a source checkout): the shell
// runs its one fixed build command in its own source folder, renaming the
// running exe aside, and on success restarts into the new build. The page
// passes no path, command or argument; it only starts, cancels and restarts.

/** A line the build printed, then once its end. */
export type BuildEvent = { line: string } | { done: true; ok: boolean; code: number | null };

/** Whether this desktop app was built from a source folder that is still there, so it can rebuild itself. */
export const desktopBuildAvailable = () => call<boolean>("desktop_build_available");

/** Starts the build; refused with `busy` while one runs. Its output arrives through `onDesktopBuild`. */
export const desktopBuildStart = () => call<boolean>("desktop_build_start");

/** Stops the build under way (the shell puts the running exe's name back). */
export const desktopBuildCancel = () => call<boolean>("desktop_build_cancel");

/**
 * After a build that succeeded (`not_built` otherwise): stops a hosted game
 * with its saves put back, starts the new build to play `executableId` and
 * closes this one.
 */
export const desktopBuildRestart = (executableId: string) => call<boolean>("desktop_build_restart", { executableId });

/** Calls `handler` for each line of the build's output and for its end. */
export const onDesktopBuild = (handler: (event: BuildEvent) => void) => on("desktop://build", handler);

/** The program this instance was restarted to play (once; null afterwards and on a plain start). */
export const startupIntent = () => call<string | null>("startup_intent");

/** `window.pipitDesktop` in dev builds: the bridge from the dev console, e.g. `await pipitDesktop.pickFolder()`. */
export function exposeForDevConsole() {
  const bridge = { isDesktop, pickFolder, checkExecutable, pickInfiniteFusion, listRegistry, forget, listSaveSlots, pickSaveSlot, launch, stop, listRuns, onStarted, onExited, hostPlace, hostKey, onHosted, openReport, desktopBuildAvailable, desktopBuildStart, desktopBuildCancel, desktopBuildRestart, onDesktopBuild, startupIntent };
  (window as unknown as { pipitDesktop: typeof bridge }).pipitDesktop = bridge;
}
