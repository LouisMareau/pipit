// Which of the Other tab's programs are running, from the desktop shell's
// started and exited events (design: docs/research/saved-programs.md). Kept
// apart from the cards so a later kind-specific program can reuse it.
//
// State is keyed by the shell's executable id, the one thing both events carry.
// It lives only in memory: after a restart of Pipit the shell's run table is
// empty, so a program still open from before shows as idle.

import * as desktop from "../platform/desktop";
import type { BridgeCode, BridgeResult, RegistryListing, RunExit, SaveSlot } from "../platform/desktop";
import type { ProgramEntry } from "../types";

/** What a card shows: running, or idle with the way its last run ended. */
export type RunState = { running: true; runId: string } | { running: false; lastExit: RunExit | null };

/** How the bridge limits arguments: at most 64 of 4096 bytes each. */
const MAX_ARGS = 64;
const MAX_ARG_BYTES = 4096;

/**
 * Splits what the user typed into arguments: spaces separate them, double
 * quotes group, and a backslash escapes only a quote, so Windows paths such
 * as `C:\Games` pass as they are. `null` when there are too many or one is too long.
 */
export function parseArgs(text: string): string[] | null {
  const args: string[] = [];
  let current = "";
  let started = false;
  let quoted = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i]!;
    if (c === "\\" && text[i + 1] === '"') {
      current += '"';
      started = true;
      i++;
    } else if (c === '"') {
      quoted = !quoted;
      started = true;
    } else if (!quoted && /\s/.test(c)) {
      if (started) args.push(current);
      current = "";
      started = false;
    } else {
      current += c;
      started = true;
    }
  }
  if (started) args.push(current);
  const encoder = new TextEncoder();
  if (args.length > MAX_ARGS || args.some((a) => encoder.encode(a).length > MAX_ARG_BYTES)) return null;
  return args;
}

/** How a run ended, in words, or `null` when there is nothing worth saying (a clean exit, or a stop). */
export function exitText(exit: RunExit | null): string | null {
  if (!exit || exit.stopped) return null;
  if (exit.signal !== null) return `Ended by signal ${exit.signal}`;
  if (exit.code === null || exit.code === 0) return null;
  // Windows codes such as 0xC0000005 arrive negative; they read better in hex.
  const code = exit.code < 0 ? `0x${(exit.code >>> 0).toString(16).toUpperCase()}` : String(exit.code);
  return `Exited with code ${code}`;
}

/**
 * What became of saves set aside for the last run, in words, or `null`: a
 * slot the game saved into meanwhile keeps the new save, and the older one
 * came back beside it under another name.
 */
export function clashText(exit: RunExit | null): string | null {
  const clashes = exit?.saveClashes ?? [];
  if (clashes.length === 0) return null;
  const each = clashes.map((c) => `${c.slot} was saved again while it was set aside, so the older save is kept as "${c.keptAs}".`);
  return each.join(" ");
}

/** A save slot's line under its name: "Saved 7 Dec 2026, 21:30 · 412 KB". */
export function slotDetail(slot: SaveSlot): string {
  const size = slot.size >= 1048576 ? `${(slot.size / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.ceil(slot.size / 1024))} KB`;
  if (!slot.modifiedMs) return size;
  const date = new Date(slot.modifiedMs).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
  return `Saved ${date} · ${size}`;
}

/**
 * The slot a launch should open: the entry's pick, when the game has at least
 * two slots and the picked one is still among them. Otherwise none, and the
 * game opens the slot it saved last, as it would on its own.
 */
export function slotToOpen(entry: ProgramEntry, slots: SaveSlot[]): string | undefined {
  return slots.length >= 2 && slots.some((s) => s.name === entry.saveSlot) ? entry.saveSlot : undefined;
}

/** Whether an entry can still be launched: its folder and its program are where they were picked. */
export type ProgramStatus = "ok" | "folder_missing" | "program_missing";

/**
 * An entry's status from the shell's registry (`listRegistry`), which re-checks
 * every folder and program on disk. The shell drops dead rows when it starts,
 * so an id it no longer knows counts as missing too; a missing folder wins,
 * since it explains its program's absence.
 */
export function programStatus(entry: ProgramEntry, registry: RegistryListing): ProgramStatus {
  const folder = registry.folders.find((f) => f.folderId === entry.folderId);
  if (!folder?.exists) return "folder_missing";
  const program = registry.executables.find((e) => e.executableId === entry.executableId);
  return program?.exists ? "ok" : "program_missing";
}

/**
 * The entry other than `exceptId` that already uses the folder `folderId`, if
 * any: a game folder is in the list only once. The shell hands back the same
 * folder id for the same folder on disk, however it was reached.
 */
export function folderTakenBy(entries: ProgramEntry[], folderId: string, exceptId?: string): ProgramEntry | undefined {
  return entries.find((e) => e.folderId === folderId && e.id !== exceptId);
}

/** The status a refused launch reveals, or `null` when the refusal is about something else. */
export function statusFromCode(code: BridgeCode): Exclude<ProgramStatus, "ok"> | null {
  if (code === "unknown_folder") return "folder_missing";
  if (code === "unknown_executable" || code === "file_missing" || code === "outside_folder") return "program_missing";
  return null;
}

class ProgramRuns {
  private runs = new Map<string, string>(); // executable id → run id
  private lastExits = new Map<string, RunExit>(); // executable id → how its last run ended
  private ended = new Set<string>(); // run ids that exited, so a late launch reply cannot revive them
  private listeners = new Set<() => void>();
  private ready: Promise<void> | null = null;

  /**
   * Listens to the shell once for the page's life (each registration gets
   * every event), then asks which runs are already alive: listening first
   * means a start between the two is not lost.
   */
  start(): Promise<void> {
    this.ready ??= (async () => {
      await desktop.onStarted((run) => {
        if (!this.ended.has(run.runId)) this.set(run.executableId, run.runId);
      });
      await desktop.onExited((exit) => {
        this.ended.add(exit.runId);
        if (this.runs.get(exit.executableId) !== exit.runId) return;
        this.runs.delete(exit.executableId);
        this.lastExits.set(exit.executableId, exit);
        this.changed();
      });
      const alive = await desktop.listRuns();
      if (alive.ok) for (const run of alive.value) this.set(run.executableId, run.runId);
    })();
    return this.ready;
  }

  /** Calls `listener` after every change; the value stops it. */
  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  state(executableId: string): RunState {
    const runId = this.runs.get(executableId);
    return runId ? { running: true, runId } : { running: false, lastExit: this.lastExits.get(executableId) ?? null };
  }

  /**
   * Starts an entry's program. Running shows at once from the reply, in case
   * the started event comes later; a program already running counts as started.
   * With a save `slot`, the shell is told first, and sets the other slots
   * aside for this launch. `hosted` takes its window into Pipit's (see
   * features/hosted.ts).
   */
  async launch(entry: ProgramEntry, slot?: string, hosted = false): Promise<BridgeResult<string>> {
    const args = parseArgs(entry.args);
    if (!args) return { ok: false, code: "bad_args" };
    if (slot) {
      const picked = await desktop.pickSaveSlot(entry.executableId, slot);
      if (!picked.ok) return picked;
    }
    const result = await desktop.launch(entry.executableId, args, hosted);
    const runId = result.ok ? result.value.runId : result.code === "already_running" ? result.runId : undefined;
    if (!runId) return result.ok ? { ok: false, code: "not_available" } : result;
    this.lastExits.delete(entry.executableId);
    if (!this.ended.has(runId)) this.set(entry.executableId, runId);
    else this.changed();
    return { ok: true, value: runId };
  }

  /** Asks the shell to end an entry's run; the card goes idle on the exit event, not here. */
  async stop(executableId: string): Promise<BridgeResult<boolean>> {
    const runId = this.runs.get(executableId);
    if (!runId) return { ok: true, value: false };
    const result = await desktop.stop(runId);
    // The run ended on its own meanwhile: its exit event is on the way or came already.
    if (!result.ok && result.code === "unknown_run") return { ok: true, value: false };
    return result;
  }

  private set(executableId: string, runId: string) {
    if (this.runs.get(executableId) === runId) return;
    this.runs.set(executableId, runId);
    this.changed();
  }

  private changed() {
    for (const listener of this.listeners) listener();
  }
}

/** The one run table of the page. */
export const programRuns = new ProgramRuns();
