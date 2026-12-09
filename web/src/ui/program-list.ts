// The Other tab's saved programs, one card each: what it is, whether it runs,
// Launch or Stop, and Remove. Only built in the desktop app; the run state
// comes from features/programs.ts. A program whose folder or file has gone
// (moved, renamed, deleted) says so and offers to pick the folder again.
// Pokémon Infinite Fusion 2 with two or more save slots unfolds a list of
// them (the library's SaveList) to pick the one the next launch opens.
// In a desktop build made from a source checkout it also offers "Rebuild and
// play": Pipit rebuilds itself, restarts into the new build and starts it.

import {
  clashText,
  exitText,
  folderTakenBy,
  programRuns,
  programStatus,
  slotDetail,
  slotToOpen,
  statusFromCode,
  type ProgramStatus,
} from "../features/programs";
import * as desktop from "../platform/desktop";
import type { BridgeCode, BridgeResult, CheckedExecutable, SaveSlot } from "../platform/desktop";
import * as storage from "../platform/storage";
import { programKind, type ProgramEntry } from "../types";
import { explain } from "./program-dialog";
import { SaveList } from "./save-list";

/** Said above an Infinite Fusion 2 entry's list of save slots. */
const SLOTS_NOTE =
  "Pipit sets the other saves aside while the game runs and puts them back when it closes. Without a pick, the game opens the save it wrote last.";

/** Why Pokémon Infinite Fusion 2 could not be added or found again, in words. */
export function gameFailureText(code: BridgeCode, message?: string): string {
  if (code === "folder_too_broad") return "Choose the game's folder, not a whole drive.";
  if (code === "unsupported_type") return "Pipit can start this game only on Windows; elsewhere it needs Wine, which Pipit does not set up.";
  return explain(code, "", message);
}

/** A yes/no question; the app's ConfirmDialog answers it. */
export type Ask = (title: string, text: string, labels: { confirm: string; cancel: string }) => Promise<boolean>;

/** What has gone missing, in words: which path, as the user picked it. */
function missingText(entry: ProgramEntry, status: Exclude<ProgramStatus, "ok">): string {
  return status === "folder_missing"
    ? `The folder ${entry.folderPath} is gone or has moved.`
    : `${entry.fileName} is no longer in ${entry.folderPath}.`;
}

/** Why a launch or a stop did not happen, in words (missing files are told by `missingText`). */
function failureText(code: BridgeCode, message?: string): string {
  switch (code) {
    case "bad_args":
      return "These arguments are too long or contain a character the program cannot take.";
    case "spawn_failed":
      return `Windows would not start it${message ? `: ${message}` : "."}`;
    case "stop_failed":
      return "It could not be stopped. Close it from its own window.";
    case "not_available":
      return "The desktop app could not be reached.";
    case "unknown_slot":
      return "The picked save is no longer there. Pick another one.";
    case "saves_unreadable":
    case "backup_failed":
    case "hold_failed":
      return `The other saves could not be set aside, so the game was not started${message ? `: ${message}` : "."}`;
    default:
      return message ?? `It could not be started (${code}).`;
  }
}

export class ProgramList {
  /** Set by the add and edit flow: shows an Edit button on each card. */
  onEdit: ((entry: ProgramEntry) => void) | null = null;
  /** Called with the saved entries each time the list is redrawn (after an add, edit or removal). */
  onChange: ((entries: ProgramEntry[]) => void) | null = null;
  /** Launches Pokémon Infinite Fusion 2 (on save `slot`) inside Pipit's game screen instead of its own window. */
  onHost: ((entry: ProgramEntry, slot?: string) => Promise<BridgeResult<string>>) | null = null;
  /** Rebuilds Pipit and restarts it to play Pokémon Infinite Fusion 2; resolves if it did not restart. */
  onRebuild: ((entry: ProgramEntry) => Promise<void>) | null = null;
  /** Whether this desktop app can rebuild itself; asked once. */
  private canRebuild: Promise<boolean> | null = null;
  private rebuildable = false;
  private entries: ProgramEntry[] = [];
  private cards = new Map<string, HTMLLIElement>(); // entry id → card
  private errors = new Map<string, string>(); // entry id → why the last launch, stop or re-pick failed
  private missing = new Map<string, Exclude<ProgramStatus, "ok">>(); // entry id → what has gone
  private busy = new Set<string>(); // entry ids with a launch, stop or re-pick under way
  private slots = new Map<string, SaveSlot[]>(); // entry id → its game's save slots, as last listed
  private saveLists = new Map<string, SaveList>(); // entry id → its list of save slots (Infinite Fusion 2)

  constructor(
    private readonly list: HTMLUListElement,
    private readonly ask: Ask,
  ) {
    programRuns.subscribe(() => {
      this.update();
      // A run that ended may have saved: list the slots again.
      void this.listSlots();
    });
    // Back from the file explorer, where a folder may have been put back or moved away.
    window.addEventListener("focus", () => {
      if (this.list.offsetParent) void this.check();
    });
  }

  async refresh() {
    await programRuns.start();
    this.entries = await storage.listPrograms();
    this.cards.clear();
    this.saveLists.clear();
    this.list.replaceChildren();
    this.onChange?.(this.entries);
    if (this.entries.length === 0) {
      const empty = document.createElement("li");
      empty.className = "muted empty";
      empty.textContent = "Nothing added yet.";
      this.list.append(empty);
      return;
    }
    for (const entry of this.entries) {
      const card = this.card(entry);
      this.cards.set(entry.id, card);
      this.list.append(card);
    }
    this.update();
    void this.showRebuild();
    await this.check();
  }

  /** Shows "Rebuild and play" on the Infinite Fusion 2 cards once the shell says it can build. */
  private async showRebuild() {
    this.canRebuild ??= desktop.desktopBuildAvailable().then((r) => r.ok && r.value === true);
    this.rebuildable = (await this.canRebuild) && !!this.onRebuild;
    this.update();
  }

  /**
   * Starts the Infinite Fusion 2 entry of `executableId` as its Launch would,
   * on its picked save; the start of a Pipit restarted to play it. False when
   * no such entry is listed or it already runs.
   */
  async play(executableId: string): Promise<boolean> {
    const entry = this.entries.find((e) => e.executableId === executableId && programKind(e) === "infinite-fusion-2");
    if (!entry || programRuns.state(entry.executableId).running) return false;
    this.cards.get(entry.id)?.querySelector<HTMLButtonElement>("[data-action=run]")?.focus();
    await this.toggle(entry);
    return true;
  }

  private async rebuild(entry: ProgramEntry) {
    if (this.busy.has(entry.id) || !this.onRebuild) return;
    this.errors.delete(entry.id);
    this.update();
    await this.onRebuild(this.latest(entry));
  }

  /**
   * Asks the shell, which looks on disk, whether each entry's folder and
   * program are still there. When the shell cannot be reached nothing is
   * marked: a launch will say so instead.
   */
  async check() {
    if (this.entries.length === 0) return;
    const registry = await desktop.listRegistry();
    if (registry.ok) {
      for (const entry of this.entries) {
        const status = programStatus(entry, registry.value);
        if (status === "ok") this.missing.delete(entry.id);
        else this.missing.set(entry.id, status);
      }
      this.update();
    }
    await this.listSlots();
  }

  /**
   * Asks the shell for the save slots of the entries that have a list, and
   * shows each list only with two slots or more. An entry running (or being
   * started) is left as it is: its other slots are set aside meanwhile.
   */
  private async listSlots() {
    const idle = this.entries.filter(
      (e) => this.saveLists.has(e.id) && !this.busy.has(e.id) && !programRuns.state(e.executableId).running,
    );
    if (idle.length === 0) return;
    const result = await desktop.listSaveSlots("infinite-fusion-2");
    for (const entry of idle) {
      const list = this.saveLists.get(entry.id);
      if (!list || this.busy.has(entry.id) || programRuns.state(entry.executableId).running) continue;
      const slots = result.ok ? result.value : [];
      this.slots.set(entry.id, slots);
      const shown = slots.length >= 2;
      list.toggle.classList.toggle("hidden", !shown);
      this.cards.get(entry.id)?.classList.toggle("has-saves", shown);
      if (shown) await list.reload();
      else await list.setOpen(false);
    }
  }

  /** The entry as last saved (a card's own copy may predate a pick). */
  private latest(entry: ProgramEntry): ProgramEntry {
    return this.entries.find((e) => e.id === entry.id) ?? entry;
  }

  /** Remembers the slot the entry's next launch opens. */
  private async pickSlot(entry: ProgramEntry, slot: string) {
    const updated = { ...this.latest(entry), saveSlot: slot };
    await storage.putProgram(updated);
    this.entries = this.entries.map((e) => (e.id === updated.id ? updated : e));
  }

  /** The list of save slots under an Infinite Fusion 2 entry; hidden until two slots or more are found. */
  private saveList(entry: ProgramEntry, card: HTMLLIElement): SaveList {
    const list = new SaveList({
      label: entry.name,
      ask: this.ask,
      note: SLOTS_NOTE,
      load: async () => ({
        items: (this.slots.get(entry.id) ?? []).map((s) => ({ id: s.name, name: s.name, detail: slotDetail(s) })),
        picked: slotToOpen(this.latest(entry), this.slots.get(entry.id) ?? []) ?? null,
      }),
      pick: (slot) => this.pickSlot(entry, slot),
    });
    list.toggle.classList.add("hidden");
    card.querySelector(".program-actions")!.prepend(list.toggle);
    card.append(list.panel);
    return list;
  }

  private card(entry: ProgramEntry): HTMLLIElement {
    const card = document.createElement("li");
    card.className = "rom program";
    card.dataset["program"] = entry.id;
    card.innerHTML = `
      <div class="rom-main program-main">
        <span class="rom-name"></span>
        <span class="rom-meta muted small"></span>
        <span class="program-state small" role="status"></span>
      </div>
      <div class="program-actions">
        <button type="button" class="btn btn-primary" data-action="run"></button>
        <button type="button" class="btn btn-primary" data-action="repick">Pick the folder again…</button>
        ${programKind(entry) === "infinite-fusion-2" ? `<button type="button" class="btn hidden" data-action="rebuild" title="Build Pipit from its source folder, restart into the new build and play">Rebuild and play</button>` : ""}
        ${this.onEdit ? `<button type="button" class="btn btn-icon" data-action="edit-program" title="Edit">&#9998;</button>` : ""}
        <button type="button" class="btn btn-icon rom-delete" data-action="remove">&#10005;</button>
      </div>`;
    card.querySelector(".rom-name")!.textContent = entry.name;
    card.querySelector(".rom-meta")!.textContent = `${entry.fileName} · ${entry.folderPath}`;
    card.querySelector("[data-action=repick]")!.setAttribute("aria-label", `Pick the folder of ${entry.name} again`);
    card.querySelector("[data-action=edit-program]")?.setAttribute("aria-label", `Edit ${entry.name}`);
    card.querySelector("[data-action=remove]")!.setAttribute("aria-label", `Remove ${entry.name}`);
    card.querySelector("[data-action=run]")!.addEventListener("click", () => void this.toggle(entry));
    card.querySelector("[data-action=repick]")!.addEventListener("click", () => void this.repick(entry));
    card.querySelector("[data-action=rebuild]")?.setAttribute("aria-label", `Rebuild Pipit and play ${entry.name}`);
    card.querySelector("[data-action=rebuild]")?.addEventListener("click", () => void this.rebuild(entry));
    card.querySelector("[data-action=edit-program]")?.addEventListener("click", () => this.onEdit?.(this.latest(entry)));
    card.querySelector("[data-action=remove]")!.addEventListener("click", () => void this.remove(entry));
    if (programKind(entry) === "infinite-fusion-2") this.saveLists.set(entry.id, this.saveList(entry, card));
    return card;
  }

  /** Brings every card in line with the run table, in place, so focus stays where it is. */
  private update() {
    for (const entry of this.entries) {
      const card = this.cards.get(entry.id);
      if (!card) continue;
      const state = programRuns.state(entry.executableId);
      const error = this.errors.get(entry.id);
      // A running program is plainly there; what went missing matters once it is idle.
      const gone = state.running ? undefined : this.missing.get(entry.id);
      const busy = this.busy.has(entry.id);
      card.classList.toggle("running", state.running);
      card.classList.toggle("failed", !!error || !!gone);
      // Written only when it changes: the line is a live region, read out on each write.
      const line = card.querySelector(".program-state")!;
      const parts = [gone && missingText(entry, gone), error];
      const ended = state.running ? [] : [exitText(state.lastExit), clashText(state.lastExit)];
      const text = parts.some(Boolean)
        ? parts.filter(Boolean).join(" ")
        : state.running ? "Running" : ended.filter(Boolean).join(" ");
      if (line.textContent !== text) line.textContent = text;

      const run = card.querySelector<HTMLButtonElement>("[data-action=run]")!;
      const repick = card.querySelector<HTMLButtonElement>("[data-action=repick]")!;
      // The re-pick takes Launch's place, and the focus with it when it appears.
      const swap = run.classList.contains("hidden") !== !!gone;
      const hadFocus = document.activeElement === (gone ? run : repick);
      run.classList.toggle("hidden", !!gone);
      repick.classList.toggle("hidden", !gone);
      if (swap && hadFocus) (gone ? repick : run).focus();
      run.textContent = state.running ? "Stop" : "Launch";
      run.classList.toggle("btn-primary", !state.running);
      run.setAttribute("aria-label", `${state.running ? "Stop" : "Launch"} ${entry.name}`);
      // aria-disabled rather than disabled keeps the focus on the button while it swaps.
      run.setAttribute("aria-disabled", String(busy));
      repick.setAttribute("aria-disabled", String(busy));
      // A gone game cannot be played after the restart either.
      const rebuild = card.querySelector<HTMLButtonElement>("[data-action=rebuild]");
      rebuild?.classList.toggle("hidden", !this.rebuildable || !!gone);
      rebuild?.setAttribute("aria-disabled", String(busy));

      // A running program cannot be removed: it would keep running, out of reach.
      const remove = card.querySelector<HTMLButtonElement>("[data-action=remove]")!;
      remove.setAttribute("aria-disabled", String(state.running));
      remove.title = state.running ? "Stop it before removing it" : "Remove from the list";
      // Nor edited: a new folder or file would leave Stop aiming at the old program.
      const edit = card.querySelector<HTMLButtonElement>("[data-action=edit-program]");
      edit?.setAttribute("aria-disabled", String(state.running));
      if (edit) edit.title = state.running ? "Stop it before editing it" : "Edit";
    }
  }

  private async toggle(entry: ProgramEntry) {
    if (this.busy.has(entry.id)) return;
    this.busy.add(entry.id);
    this.errors.delete(entry.id);
    this.update();
    const running = programRuns.state(entry.executableId).running;
    const slot = slotToOpen(this.latest(entry), this.slots.get(entry.id) ?? []);
    const host = programKind(entry) === "infinite-fusion-2" ? this.onHost : null;
    const result = running
      ? await programRuns.stop(entry.executableId)
      : host
        ? await host(this.latest(entry), slot)
        : await programRuns.launch(this.latest(entry), slot);
    this.busy.delete(entry.id);
    if (!result.ok) {
      // A refused pick: the slots changed on disk since they were listed.
      if (result.code === "unknown_slot") void this.listSlots();
      const status = statusFromCode(result.code);
      if (status) {
        // The registry tells a gone folder from a gone file better than the code does.
        await this.check();
        if (!this.missing.has(entry.id)) this.missing.set(entry.id, status);
      } else {
        this.errors.set(entry.id, failureText(result.code, result.message));
      }
    }
    this.update();
  }

  /**
   * Picks the entry's folder again and finds its program there. The entry
   * keeps its id, name and arguments and takes the new ids; the old ones are
   * forgotten by the shell when no other entry uses them (its list only).
   */
  private async repick(entry: ProgramEntry) {
    if (this.busy.has(entry.id)) return;
    this.busy.add(entry.id);
    this.errors.delete(entry.id);
    this.update();
    const done = (error?: string) => {
      this.busy.delete(entry.id);
      if (error) this.errors.set(entry.id, error);
      this.update();
    };
    let checked: CheckedExecutable;
    if (programKind(entry) === "infinite-fusion-2") {
      // The game is looked for again, so a renamed program is found too.
      const found = await desktop.pickInfiniteFusion();
      if (!found.ok) return done(gameFailureText(found.code, found.message));
      if (!found.value) return done(); // cancelled: nothing changes
      checked = found.value;
    } else {
      const picked = await desktop.pickFolder();
      if (!picked.ok) return done(explain(picked.code, entry.fileName));
      if (!picked.value) return done(); // cancelled: nothing changes
      const result = await desktop.checkExecutable(picked.value.folderId, entry.fileName);
      if (!result.ok) return done(explain(result.code, entry.fileName));
      checked = result.value;
    }
    const taken = folderTakenBy(this.entries, checked.folderId, entry.id);
    if (taken) return done(`That folder is already in the list, as "${taken.name}".`);

    const updated: ProgramEntry = {
      ...this.latest(entry),
      folderId: checked.folderId,
      folderPath: checked.folderPath,
      fileName: checked.fileName,
      executableId: checked.executableId,
    };
    await storage.putProgram(updated);
    const others = this.entries.filter((e) => e.id !== entry.id);
    if (entry.executableId !== updated.executableId && !others.some((e) => e.executableId === entry.executableId)) {
      await desktop.forget(entry.executableId);
    }
    if (entry.folderId !== updated.folderId && !others.some((e) => e.folderId === entry.folderId)) {
      await desktop.forget(entry.folderId);
    }
    this.busy.delete(entry.id);
    this.missing.delete(entry.id);
    await this.refresh();
    this.cards.get(entry.id)?.querySelector<HTMLButtonElement>("[data-action=run]")?.focus();
  }

  private async remove(entry: ProgramEntry) {
    if (programRuns.state(entry.executableId).running) return;
    const card = this.cards.get(entry.id);
    const agreed = await this.ask(
      "Remove this program?",
      `Remove "${entry.name}" from the list? The program and its files stay where they are.`,
      { confirm: "Remove", cancel: "Keep" },
    );
    if (!agreed) {
      card?.querySelector<HTMLButtonElement>("[data-action=remove]")?.focus();
      return;
    }
    // The next card (or the one before) takes the focus, so it does not fall back to the page.
    const index = this.entries.findIndex((e) => e.id === entry.id);
    const next = this.entries[index + 1] ?? this.entries[index - 1];
    await storage.deleteProgram(entry.id);
    // Tidy the shell's list too, but only of what no other entry still uses
    // (forgetting a folder forgets its programs). The disk is never touched.
    const rest = this.entries.filter((e) => e.id !== entry.id);
    if (!rest.some((e) => e.executableId === entry.executableId)) await desktop.forget(entry.executableId);
    if (!rest.some((e) => e.folderId === entry.folderId)) await desktop.forget(entry.folderId);
    this.errors.delete(entry.id);
    this.missing.delete(entry.id);
    await this.refresh();
    const target = next && this.cards.get(next.id)?.querySelector<HTMLButtonElement>("[data-action=run]");
    (target ?? this.list.closest(".tab-panel")?.querySelector<HTMLButtonElement>("[data-action=add-program]"))?.focus();
  }
}
