// The ROM library: the games stored on this device, one tab per console, and an
// "Other" tab for programs that are not consoles. Other is kept out of SYSTEMS
// (which drives the ROM panels and refresh()) and pinned to the strip's right end.

import { pageAddress } from "../features/gamelist/address";
import { CONSOLES } from "../features/gamelist/entry";
import { lightOf, type ListIndexes } from "../features/gamelist/lookup";
import { LIGHTS } from "../features/gamelist/rules";
import { PIPIT_VERSION } from "../features/pipit-version";
import { programRuns } from "../features/programs";
import { ps1Bios, removePs1Bios, setPs1Bios } from "../features/ps1-bios";
import { exportSave, pickFile, pickSaveFile, refusedSave } from "../features/saves";
import { forget, isDesktop, pickInfiniteFusion, type BridgeResult } from "../platform/desktop";
import { followLists } from "../platform/game-lists";
import * as storage from "../platform/storage";
import { INFINITE_FUSION_NAME, type ProgramEntry, type RomEntry, type SaveInfo, type System } from "../types";
import { icon, type IconName } from "./icons";
import { ProgramDialog } from "./program-dialog";
import { gameFailureText, ProgramList, type Ask } from "./program-list";
import { SaveList } from "./save-list";

/** One line of the keyboard summary: an action and the key(s) bound to it. */
export interface KeyHelpRow {
  action: string;
  keys: string[];
  /** Shown before the keys, e.g. "hold". */
  note?: string;
  /** The button's picture, shown before its name. */
  icon?: IconName;
}

interface Section {
  id: System;
  name: string;
  accept: string;
  /** The files it takes, as the panel names them. */
  files: string;
  /** The button's words around `files`, when these are not ROMs. */
  add?: string;
  /** Plain lines under the button. */
  notes?: string[];
}

const SYSTEMS: Section[] = [
  { id: "gba", name: "GBA", accept: ".gba,application/octet-stream", files: ".gba" },
  { id: "gbc", name: "GBC", accept: ".gb,.gbc,application/octet-stream", files: ".gb or .gbc" },
  { id: "nds", name: "DS", accept: ".nds,application/octet-stream", files: ".nds" },
  {
    id: "ps1",
    name: "PS1",
    // Phones know no type for these names, and would grey the files out without the last two.
    accept: ".exe,.ps-exe,.psexe,.psx,application/x-msdownload,application/octet-stream",
    files: ".exe",
    add: "Add a program (<code>.exe</code>)",
    notes: [
      "Your own games and programs. Pipit is not connected to, affiliated with or endorsed by Sony.",
      "Small programs run, 3D included, with a controller and a memory card. There are no discs or sound yet.",
    ],
  },
];

/**
 * The Other panel: programs that are not consoles. Only the desktop app can
 * start them, so a browser or a phone gets a plain note instead, and never
 * reads the saved programs.
 */
function otherPanel(): string {
  if (!isDesktop()) {
    return `<p class="muted empty">Starting other programs from Pipit needs the desktop app.</p>`;
  }
  return `
        <div class="add-row">
          <button type="button" class="btn btn-primary" data-action="add-program" aria-describedby="add-program-hint">Add a program…</button>
          <span class="muted small" id="add-program-hint">A program installed on this computer, started from its folder.</span>
        </div>
        <div class="add-row">
          <button type="button" class="btn" data-action="add-infinite-fusion" aria-describedby="add-infinite-fusion-hint">Add Pokémon Infinite Fusion 2…</button>
          <span class="muted small" id="add-infinite-fusion-hint">Pick the folder you installed it in. Pipit finds the game and starts it without its launcher.</span>
        </div>
        <ul class="rom-list app-list" data-list="other">
          <li class="muted empty">Nothing added yet.</li>
        </ul>
        <p class="program-error" role="alert" data-error="add-game"></p>`;
}

/** The option to use a BIOS file of the player's own. Pipit works without one. */
const BIOS_SETTING = `
        <details class="bios-setting">
          <summary>BIOS: <span data-bios="which">Pipit's own</span></summary>
          <p class="muted small" data-bios="text"></p>
          <p class="bios-actions">
            <button type="button" class="btn" data-action="choose-bios">Use your own BIOS file…</button>
            <button type="button" class="btn hidden" data-action="remove-bios">Remove your file</button>
          </p>
          <p class="program-error" role="alert" data-error="bios"></p>
        </details>`;

/** A tab button, tied to its panel for screen readers. Only the selected tab is in the Tab order. */
function tabButton(id: string, name: string, selected: boolean, extraClass = ""): string {
  return `<button class="tab${extraClass}${selected ? " active" : ""}" role="tab" id="tab-${id}" aria-controls="panel-${id}" aria-selected="${selected}" tabindex="${selected ? 0 : -1}" data-tab="${id}">${name}</button>`;
}

/** The public game lists, open at the tab's console; the first one's on a tab without a list. */
function gamesAddress(tab: string): string {
  return pageAddress(import.meta.env.BASE_URL, CONSOLES.find((console) => console === tab) ?? "gba");
}

/** How long a game is held before it is sent. */
const HOLD_MS = 600;

export class Library {
  readonly element: HTMLDivElement;
  onPlay: (entry: RomEntry) => void = () => {};
  /** A long press (or a right click) on a game: send it to another device. */
  onHold: (entry: RomEntry) => void = () => {};
  /** "Does this game work?" was pressed on a game's card. */
  onAsk: (entry: RomEntry) => void = () => {};
  /** "Receive from another device" was chosen. */
  onReceive: () => void = () => {};
  /** Adds and edits the Other tab's programs; only in the desktop app. */
  private programDialog: ProgramDialog | null = null;
  /** The Other tab's program cards; only in the desktop app. */
  private programList: ProgramList | null = null;
  /** Asks before removing a program; the app points it at its ConfirmDialog. */
  ask: Ask = async (_title, text) => confirm(text);
  /** Launches Pokémon Infinite Fusion 2 inside Pipit's game screen; the app sets it. */
  onHost: ((entry: ProgramEntry, slot?: string) => Promise<BridgeResult<string>>) | null = null;
  /** Rebuilds Pipit and restarts it to play Pokémon Infinite Fusion 2; the app sets it. */
  onRebuild: ((entry: ProgramEntry) => Promise<void>) | null = null;

  /** The published game lists there are, for `lightOf`; none until they are read. */
  private lists: ListIndexes = {};
  /** The games on screen, each with the part of its card that holds its light. */
  private cards: { entry: RomEntry; main: HTMLElement }[] = [];

  constructor() {
    followLists((lists) => {
      this.lists = lists;
      // In place: `refresh` would close an open save list and lose the focus.
      for (const { entry, main } of this.cards) this.paintLight(entry, main);
    });
    this.element = document.createElement("div");
    this.element.className = "library";
    const panels = SYSTEMS.map(
      (s) => `
      <section class="tab-panel${s.id === "gba" ? "" : " hidden"}" role="tabpanel" id="panel-${s.id}" aria-labelledby="tab-${s.id}" data-panel="${s.id}">
        <div class="add-row">
          <label class="add-rom">
            <input type="file" accept="${s.accept}" multiple hidden />
            <span class="btn btn-primary">${s.add ?? `Add a <code>${s.files}</code> ROM`}</span>
          </label>
          <span class="info">
            <button type="button" class="info-btn" aria-label="Which files can I add?" aria-expanded="false">
              ${icon("info", 18)}
            </button>
            <span class="info-pop" role="tooltip"><code>${s.files}</code> files you own, including your own builds and hacks.</span>
          </span>
        </div>
        ${s.id === "ps1" ? BIOS_SETTING : ""}
        ${(s.notes ?? []).map((note) => `<p class="muted small section-note">${note}</p>`).join("")}
        <p class="program-error" role="alert" data-error="add-rom"></p>
        <ul class="rom-list" data-system="${s.id}"></ul>
      </section>`,
    );
    this.element.innerHTML = `
      <header class="library-header">
        <h1><img src="${import.meta.env.BASE_URL}icons/icon.svg" alt="" width="36" height="36" /> Pipit</h1>
        <p class="muted">Your games and saves stay on this device unless you share them.</p>
        <p class="library-transfer"><button class="btn" data-action="receive">Receive from another device…</button><span class="muted small hold-hint">Hold a game to send it to another device.</span></p>
        ${isDesktop() ? "" : `<p><a class="games-link" href="${gamesAddress("gba")}">Which games work?</a></p>`}
      </header>
      <nav class="tabs" role="tablist" aria-label="Library">
        ${SYSTEMS.map((s) => tabButton(s.id, s.name, s.id === "gba")).join("")}
        ${tabButton("other", "Other", false, " tab-other")}
      </nav>
      ${panels.join("")}
      <section class="tab-panel hidden" role="tabpanel" id="panel-other" aria-labelledby="tab-other" data-panel="other">${otherPanel()}</section>
      <aside class="alert keys-help">
        <span class="alert-icon">${icon("info", 20)}</span>
        <div class="alert-body">
          <strong>Keyboard controls</strong>
          <div class="keys"></div>
          <p class="muted small">Change them in the player&#8217;s ⋯ menu. Controllers work too: press a button on one.</p>
        </div>
      </aside>
      <p class="library-version muted small">Pipit ${PIPIT_VERSION}</p>`;

    this.element.querySelector('[data-action="receive"]')!.addEventListener("click", () => this.onReceive());
    this.wireBios();
    if (isDesktop()) {
      this.programDialog = new ProgramDialog();
      this.element.append(this.programDialog.element);
      this.element.querySelector('[data-action="add-program"]')!.addEventListener("click", () => void this.editProgram());
      this.element.querySelector('[data-action="add-infinite-fusion"]')!.addEventListener("click", () => void this.addInfiniteFusion());
      const list = this.element.querySelector<HTMLUListElement>('.rom-list[data-list="other"]')!;
      this.programList = new ProgramList(list, (...question) => this.ask(...question));
      this.programList.onEdit = (entry) => void this.editProgram(entry);
      // The game is in the list once: its add action goes while it is there.
      const addGame = this.element.querySelector<HTMLElement>('[data-action="add-infinite-fusion"]')!.closest<HTMLElement>(".add-row")!;
      this.programList.onChange = (entries) => {
        addGame.classList.toggle("hidden", entries.some((e) => e.kind === "infinite-fusion-2"));
      };
      this.programList.onHost = (entry, slot) => this.onHost?.(entry, slot) ?? programRuns.launch(entry, slot);
      this.programList.onRebuild = (entry) => this.onRebuild?.(entry) ?? Promise.resolve();
    }
    for (const input of this.element.querySelectorAll<HTMLInputElement>("input[type=file]")) {
      input.addEventListener("change", async () => {
        const error = input.closest(".tab-panel")!.querySelector<HTMLElement>('[data-error="add-rom"]')!;
        error.textContent = "";
        const refused: string[] = [];
        let added: RomEntry | undefined;
        for (const file of input.files ?? []) {
          try {
            added = await storage.addRom(file);
          } catch (e) {
            refused.push(e instanceof Error ? e.message : String(e));
          }
        }
        error.textContent = refused.join(" ");
        input.value = "";
        await this.refresh();
        // A PlayStation program is known by its bytes, so it may belong under another tab.
        if (added?.system === "ps1" && !refused.length) this.showTab("ps1");
      });
    }

    const tabs = Array.from(this.element.querySelectorAll<HTMLButtonElement>(".tab"));
    for (const tab of tabs) {
      tab.addEventListener("click", () => this.showTab(tab.dataset["tab"]!));
    }
    const strip = this.element.querySelector<HTMLElement>(".tabs")!;
    const other = strip.querySelector<HTMLElement>(".tab-other")!;
    // A focused tab must not sit under the sticky Other tab (or off the left
    // edge) when the strip scrolls; the browser's own scroll-into-view ignores
    // sticky overlays. The margin keeps the focus ring in view too.
    const reveal = (tab: HTMLElement) => {
      if (tab === other) return;
      const margin = 4;
      const r = tab.getBoundingClientRect();
      const end = other.getBoundingClientRect().left - margin;
      const start = strip.getBoundingClientRect().left + margin;
      if (r.right > end) strip.scrollLeft += r.right - end;
      else if (r.left < start) strip.scrollLeft -= start - r.left;
    };
    strip.addEventListener("focusin", (e) => reveal(e.target as HTMLElement));

    // The ARIA tabs pattern: arrows move between tabs (wrapping), Home and End
    // jump to the ends, and the tab reached is selected at once.
    strip.addEventListener("keydown", (e) => {
      const key = (e as KeyboardEvent).key;
      const at = tabs.indexOf(document.activeElement as HTMLButtonElement);
      if (at < 0) return;
      const n = tabs.length;
      const to =
        key === "ArrowRight" ? (at + 1) % n
        : key === "ArrowLeft" ? (at + n - 1) % n
        : key === "Home" ? 0
        : key === "End" ? n - 1
        : -1;
      if (to < 0) return;
      e.preventDefault();
      const tab = tabs[to]!;
      this.showTab(tab.dataset["tab"]!);
      tab.focus();
      reveal(tab); // after focus(), whose own scrolling may have moved the strip
    });

    // The (i) popovers: a tap toggles one; a tap anywhere else or Escape closes them.
    // (With a mouse, hovering shows them too; see the CSS.)
    const infos = Array.from(this.element.querySelectorAll<HTMLElement>(".info"));
    const setInfo = (info: HTMLElement, open: boolean) => {
      info.classList.toggle("open", open);
      info.querySelector("button")!.setAttribute("aria-expanded", String(open));
    };
    for (const info of infos) {
      info.querySelector("button")!.addEventListener("click", (e) => {
        e.stopPropagation();
        setInfo(info, !info.classList.contains("open"));
      });
    }
    const closeAll = () => infos.forEach((info) => setInfo(info, false));
    document.addEventListener("click", closeAll);
    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape") closeAll();
    });
  }

  showTab(id: string) {
    this.element.dataset["tab"] = id;
    this.showKeys();
    // The desktop app has no link: it holds no lists and opens no other address.
    this.element.querySelector(".games-link")?.setAttribute("href", gamesAddress(id));
    for (const tab of this.element.querySelectorAll<HTMLButtonElement>(".tab")) {
      const on = tab.dataset["tab"] === id;
      tab.classList.toggle("active", on);
      tab.setAttribute("aria-selected", String(on));
      tab.tabIndex = on ? 0 : -1;
    }
    for (const panel of this.element.querySelectorAll<HTMLElement>(".tab-panel")) {
      panel.classList.toggle("hidden", panel.dataset["panel"] !== id);
    }
    // PlayStation programs cannot be sent (see `item`).
    this.element.querySelector(".hold-hint")!.classList.toggle("hidden", id === "ps1");
    // A folder may have moved since the list was drawn.
    if (id === "other") void this.programList?.check();
  }

  /** The current bindings for the keyboard summary; the PlayStation has its own. */
  setKeys(rows: KeyHelpRow[], ps1Rows: KeyHelpRow[]) {
    this.keyRows = { ps1: ps1Rows, others: rows };
    this.showKeys();
  }
  private keyRows: { ps1: KeyHelpRow[]; others: KeyHelpRow[] } = { ps1: [], others: [] };

  private showKeys() {
    const keys = this.element.querySelector<HTMLElement>(".keys")!;
    keys.replaceChildren();
    for (const row of this.keyRows[this.element.dataset["tab"] === "ps1" ? "ps1" : "others"]) {
      const item = document.createElement("div");
      item.className = "key-row";
      const action = document.createElement("span");
      action.className = "key-action";
      action.innerHTML = row.icon ? `${icon(row.icon, 16)} ` : "";
      action.append(row.action);
      const bound = document.createElement("span");
      bound.className = "key-keys";
      if (row.note) {
        const note = document.createElement("span");
        note.className = "muted small";
        note.textContent = row.note;
        bound.append(note);
      }
      for (const key of row.keys) {
        const kbd = document.createElement("kbd");
        kbd.textContent = key;
        bound.append(kbd);
      }
      item.append(action, bound);
      keys.append(item);
    }
  }

  async refresh() {
    const entries = await storage.listRoms();
    this.cards = [];
    for (const system of SYSTEMS) {
      const list = this.element.querySelector<HTMLUListElement>(`.rom-list[data-system=${system.id}]`)!;
      list.replaceChildren();
      const mine = entries.filter((e) => (e.system ?? "gba") === system.id);
      if (mine.length === 0) {
        const empty = document.createElement("li");
        empty.className = "muted empty";
        empty.textContent = `${system.id === "ps1" ? "No programs yet. Add an" : "No games yet. Add a"} ${system.files} file to get started.`;
        list.append(empty);
        continue;
      }
      for (const entry of mine) list.append(this.item(entry));
    }
    if (this.programDialog) await this.refreshPrograms();
  }

  /**
   * Shows the Other tab and starts the Pokémon Infinite Fusion 2 entry of
   * `executableId` there, on its picked save (a Pipit restarted to play it).
   */
  async playProgram(executableId: string): Promise<boolean> {
    if (!this.programList) return false;
    this.showTab("other");
    return this.programList.play(executableId);
  }

  /** Lists the saved programs in the Other panel (desktop app only). */
  async refreshPrograms() {
    await this.programList?.refresh();
  }

  /**
   * Opens the add dialog, or the edit dialog for `entry`, and saves the result.
   * When the edit re-picked the folder, the shell forgets the old folder and
   * program if no other entry uses them (its list only, never the disk).
   * A running program is not edited (its card's Edit is inactive then): a new
   * folder or file would leave Stop aiming at the old program.
   */
  async editProgram(entry?: ProgramEntry) {
    if (!this.programDialog) return;
    if (entry && programRuns.state(entry.executableId).running) return;
    const saved = await this.programDialog.open(entry);
    if (!saved) return;
    // It may have been started meanwhile (by another entry for the same file).
    if (entry && saved.executableId !== entry.executableId && programRuns.state(entry.executableId).running) return;
    await storage.putProgram(saved);
    if (entry) {
      const others = (await storage.listPrograms()).filter((e) => e.id !== saved.id);
      if (entry.executableId !== saved.executableId && !others.some((e) => e.executableId === entry.executableId)) {
        await forget(entry.executableId);
      }
      if (entry.folderId !== saved.folderId && !others.some((e) => e.folderId === entry.folderId)) {
        await forget(entry.folderId);
      }
    }
    await this.refreshPrograms();
    // The edit button that opened the dialog was redrawn: focus its new self.
    if (entry) this.element.querySelector<HTMLElement>(`[data-program="${saved.id}"] [data-action="edit-program"]`)?.focus();
  }

  /**
   * Adds Pokémon Infinite Fusion 2: the shell opens the folder picker, finds
   * the game in the picked folder or one folder down and makes its own program
   * launchable (never a launcher). A wrong folder is told under the list and
   * the focus stays on the action; the same game twice is not added again.
   */
  async addInfiniteFusion() {
    const button = this.element.querySelector<HTMLButtonElement>('[data-action="add-infinite-fusion"]')!;
    const error = this.element.querySelector<HTMLElement>('[data-error="add-game"]')!;
    if (button.getAttribute("aria-disabled") === "true") return;
    button.setAttribute("aria-disabled", "true");
    error.textContent = "";
    const found = await pickInfiniteFusion();
    button.setAttribute("aria-disabled", "false");
    if (!found.ok) {
      error.textContent = gameFailureText(found.code, found.message);
      return;
    }
    if (!found.value) return; // cancelled
    const checked = found.value;
    const existing = (await storage.listPrograms()).find((e) => e.executableId === checked.executableId || e.folderId === checked.folderId);
    if (existing) {
      error.textContent = `That game is already in the list, as "${existing.name}".`;
      return;
    }
    const entry: ProgramEntry = {
      id: crypto.randomUUID(),
      kind: "infinite-fusion-2",
      name: INFINITE_FUSION_NAME,
      folderId: checked.folderId,
      folderPath: checked.folderPath,
      fileName: checked.fileName,
      executableId: checked.executableId,
      args: "",
      addedAt: Date.now(),
    };
    await storage.putProgram(entry);
    await this.refreshPrograms();
    this.element.querySelector<HTMLElement>(`[data-program="${entry.id}"] [data-action="run"]`)?.focus();
  }

  private item(entry: RomEntry): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "rom";
    item.innerHTML = `
      <button class="rom-main">
        <span class="rom-name"></span>
        <span class="rom-meta muted small"></span>
      </button>
      <button class="btn small rom-ask" data-action="ask-works">Does this game work?</button>
      <button class="btn btn-icon rom-delete" title="Remove from library" aria-label="Remove">&#10005;</button>`;
    item.querySelector(".rom-name")!.textContent = entry.name;
    const main = item.querySelector<HTMLButtonElement>(".rom-main")!;
    if (entry.system === "ps1") {
      // Its file names nothing, and the Pipit of another device may be too old to
      // know PlayStation programs, so none is sent. The game list has no PlayStation
      // yet (see `CONSOLES` in gamelist/entry.ts).
      item.querySelector(".rom-ask")!.remove();
      item.querySelector(".rom-meta")!.textContent = sizeText(entry.size);
      main.title = "Run";
      main.addEventListener("click", () => this.onPlay(entry));
      this.wireDelete(item, entry, "all its saves");
      this.addSaves(item, entry);
      return item;
    }
    const { name, number } = entry.header ?? { name: entry.title, number: entry.gameCode };
    item.querySelector(".rom-meta")!.textContent = [name || "Untitled", number, `${(entry.size / 1048576).toFixed(1)} MB`]
      .filter(Boolean)
      .join(" · ");
    this.cards.push({ entry, main });
    this.paintLight(entry, main);
    main.title = "Play; hold to send to another device";
    // A long press (or a right click) sends the game, with a ring around the
    // entry filling as the controller toggle's does; the click that follows a
    // completed hold is not a play.
    let frame: number | null = null;
    let fired = false;
    const stop = () => {
      if (frame !== null) cancelAnimationFrame(frame);
      frame = null;
      item.classList.remove("holding");
      item.style.setProperty("--hold", "0");
    };
    const hold = () => {
      stop();
      if (fired) return;
      fired = true;
      this.onHold(entry);
    };
    main.addEventListener("pointerdown", (e) => {
      if (e.button !== 0) return;
      fired = false;
      stop();
      const start = performance.now();
      item.classList.add("holding");
      const tick = () => {
        const progress = Math.min(1, (performance.now() - start) / HOLD_MS);
        item.style.setProperty("--hold", String(progress));
        if (progress >= 1) {
          hold();
          return;
        }
        frame = requestAnimationFrame(tick);
      };
      frame = requestAnimationFrame(tick);
    });
    for (const type of ["pointerup", "pointercancel", "pointerleave"]) main.addEventListener(type, stop);
    main.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      hold();
    });
    main.addEventListener("click", () => {
      if (fired) return;
      this.onPlay(entry);
    });
    if (entry.transferredAt && entry.savedAt && entry.savedAt > entry.transferredAt) {
      const mark = document.createElement("span");
      mark.className = "rom-sync";
      mark.title = "Played since it was last sent or received: the save on your other device is behind";
      mark.innerHTML = icon("sync", 16);
      item.querySelector(".rom-name")!.append(mark);
    }
    const ask = item.querySelector<HTMLButtonElement>(".rom-ask")!;
    ask.setAttribute("aria-label", `Does this game work? ${entry.name}`);
    ask.addEventListener("click", () => this.onAsk(entry));
    this.wireDelete(item, entry, "all its saves");
    this.addSaves(item, entry);
    return item;
  }

  private addSaves(item: HTMLElement, entry: RomEntry) {
    const saves = this.saveList(entry);
    item.querySelector(".rom-delete")!.before(saves.toggle);
    item.append(saves.panel);
    item.classList.add("has-saves");
  }

  /** The PlayStation tab's own BIOS option (see `features/ps1-bios.ts`). */
  private wireBios() {
    const part = (selector: string) => this.element.querySelector<HTMLElement>(`.bios-setting ${selector}`)!;
    const show = async (error = "") => {
      const own = (await ps1Bios()) !== null;
      part("[data-bios=which]").textContent = own ? "your own file" : "Pipit's own";
      part("[data-bios=text]").textContent = own
        ? "Programs start on your own BIOS file. It stays on this device: Pipit never sends or exports it. A save state made with it can hold parts of it, and only loads while it is in use."
        : "Pipit comes with a BIOS of its own and needs no file. If you have one from your own console you can try programs with it. It stays on this device, and save states made with one BIOS do not load with the other.";
      part("[data-action=choose-bios]").textContent = own ? "Use another file…" : "Use your own BIOS file…";
      part("[data-action=remove-bios]").classList.toggle("hidden", !own);
      part("[data-error=bios]").textContent = error;
    };
    part("[data-action=choose-bios]").addEventListener("click", async () => {
      const data = await pickFile(".bin,.rom,application/octet-stream");
      if (data) await show((await setPs1Bios(data)) ?? "");
    });
    part("[data-action=remove-bios]").addEventListener("click", async () => {
      await removePs1Bios();
      await show();
      part("[data-action=choose-bios]").focus();
    });
    void show();
  }

  /** Shows whether the game works, as the published list says; nothing when it is not listed. */
  private paintLight(entry: RomEntry, main: HTMLElement) {
    main.querySelector(".rom-light")?.remove();
    const game = lightOf(this.lists, entry);
    if (!game) return;
    const { name, colour } = LIGHTS[game.light];
    const light = document.createElement("span");
    light.className = "rom-light small";
    const dot = document.createElement("span");
    dot.className = "rom-light-dot";
    dot.style.backgroundColor = colour;
    const words = document.createElement("span");
    words.textContent = name;
    light.append(dot, words);
    main.append(light);
  }

  private wireDelete(item: HTMLElement, entry: RomEntry, what: string) {
    item.querySelector(".rom-delete")!.addEventListener("click", async () => {
      if (confirm(`Remove "${entry.name}" and ${what} from this device?`)) {
        await storage.deleteRom(entry.id);
        await this.refresh();
      }
    });
  }

  /** The game's save files, unfolding under its entry. */
  private saveList(entry: RomEntry): SaveList {
    return new SaveList({
      label: entry.name,
      note:
        entry.system === "ps1"
          ? "Each save is a whole memory card. The picked one is in the console when the program starts. Picking another while the program runs counts from its next start."
          : "The picked save is the one the game loads when it starts, and saves to. Picking another while the game runs counts from its next start.",
      empty: `No save yet. The ${entry.system === "ps1" ? "program" : "game"} makes its first one when it saves.`,
      ask: (...question) => this.ask(...question),
      load: async () => {
        const saves = await storage.listSaves(entry.id);
        return {
          items: saves.map((s) => ({ id: s.saveId, name: s.name, detail: saveDetail(s), empty: s.size === 0 })),
          picked: saves.find((s) => s.active)?.saveId ?? null,
        };
      },
      pick: (saveId) => storage.setActiveSave(entry.id, saveId),
      add: async () => {
        const names = new Set((await storage.listSaves(entry.id)).map((s) => s.name));
        let n = names.size + 1;
        while (names.has(`Save ${n}`)) n++;
        return (await storage.createSave(entry.id, `Save ${n}`)).saveId;
      },
      rename: (saveId, name) => storage.renameSave(entry.id, saveId, name),
      remove: (saveId) => storage.deleteSave(entry.id, saveId),
      importInto: async (saveId) => {
        const data = await pickSaveFile(entry.system);
        if (!data) return;
        const refused = refusedSave(data, entry.system);
        if (refused) throw new Error(refused);
        const file = await storage.getSaveFile(entry.id, saveId);
        if (!file) return;
        if (file.data) {
          const yes = await this.ask(
            `Replace ${file.name}?`,
            `The file takes the place of what "${file.name}" holds now. Export it first to keep a copy.`,
            { confirm: "Replace", cancel: "Keep it" },
          );
          if (!yes) return;
        }
        await storage.putSaveFile(entry.id, saveId, data);
      },
      exportItem: async (saveId) => {
        const file = await storage.getSaveFile(entry.id, saveId);
        if (!file?.data) return;
        const several = (await storage.listSaves(entry.id)).length > 1;
        exportSave(file.data, several ? `${entry.name} - ${file.name}` : entry.name, entry.system);
      },
    });
  }
}

function sizeText(size: number): string {
  return (
    size >= 1048576 ? `${(size / 1048576).toFixed(1)} MB`
    : size >= 1024 ? `${Math.round(size / 1024)} KB`
    : `${size} bytes`
  );
}

/** "Saved 07/12/2026, 14:02 · 128 KB", or "Empty". */
function saveDetail(save: SaveInfo): string {
  if (save.size === 0) return "Empty";
  const size = sizeText(save.size);
  const when = save.updatedAt ? `Saved ${new Date(save.updatedAt).toLocaleString(undefined, { dateStyle: "short", timeStyle: "short" })}` : "Saved before dates were kept";
  return `${when} · ${size}`;
}
