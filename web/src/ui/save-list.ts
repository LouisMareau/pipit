// A list of save files that unfolds under an entry: a console game's battery
// saves in the library, and the Other tab's games. It is generic: it shows the
// items it is given, marks the picked one and offers only the actions it has a
// callback for; reading and writing the saves is the caller's. The API is in
// the vault note "Knowledge/Save-file list component".

import { chevron } from "./icons";
import type { Ask } from "./program-list";

export interface SaveListItem {
  id: string;
  name: string;
  /** One line under the name, e.g. when it was last saved and its size. */
  detail: string;
  /** Nothing in it yet: Export is not offered. */
  empty?: boolean;
}

export interface SaveListContents {
  items: SaveListItem[];
  /** The id of the picked item; null when there are none. */
  picked: string | null;
}

export interface SaveListOptions {
  /** The entry's name, for labels and questions ("Saves of …"). */
  label: string;
  /** Reads the items; called on unfolding and after every action. */
  load: () => Promise<SaveListContents>;
  /** Asks before an item is deleted (the app's ConfirmDialog). */
  ask: Ask;
  /** A line above the list, e.g. when a pick takes effect. */
  note?: string;
  /** What the list says when there are no items. */
  empty?: string;
  // The actions. Each one left out is not offered.
  pick?: (id: string) => Promise<void>;
  /** Adds an item and returns its id; its name is then offered for editing. */
  add?: () => Promise<string>;
  /** The button's text for `add`. */
  addLabel?: string;
  rename?: (id: string, name: string) => Promise<void>;
  /** Deletes an item, after the list asked. */
  remove?: (id: string) => Promise<void>;
  /** Fills an item from a file; the callback picks the file (and asks before overwriting). */
  importInto?: (id: string) => Promise<void>;
  exportItem?: (id: string) => Promise<void>;
}

let lists = 0;

export class SaveList {
  /** The fold control; the caller puts it on the entry. */
  readonly toggle: HTMLButtonElement;
  /** The list itself; the caller puts it under the entry. Hidden while folded. */
  readonly panel: HTMLDivElement;
  private readonly items: HTMLUListElement;
  private readonly error: HTMLParagraphElement;
  private contents: SaveListContents = { items: [], picked: null };
  private busy = false;

  constructor(private readonly options: SaveListOptions) {
    const id = `save-list-${++lists}`;
    this.toggle = document.createElement("button");
    this.toggle.type = "button";
    this.toggle.className = "btn btn-icon save-list-toggle";
    this.toggle.setAttribute("aria-expanded", "false");
    this.toggle.setAttribute("aria-controls", id);
    this.toggle.setAttribute("aria-label", `Saves of ${options.label}`);
    this.toggle.title = "Save files";
    this.toggle.innerHTML = chevron("down");
    this.toggle.addEventListener("click", () => void this.setOpen(!this.open));

    this.panel = document.createElement("div");
    this.panel.className = "save-list hidden";
    this.panel.id = id;
    this.panel.setAttribute("role", "group");
    this.panel.setAttribute("aria-label", `Saves of ${options.label}`);
    this.panel.innerHTML = `
      <p class="save-list-note muted small"></p>
      <ul class="save-list-items"></ul>
      <div class="save-list-footer"><button type="button" class="btn" data-action="add"></button></div>
      <p class="save-list-error small" role="alert"></p>`;
    const note = this.panel.querySelector<HTMLElement>(".save-list-note")!;
    note.textContent = options.note ?? "";
    note.classList.toggle("hidden", !options.note);
    const add = this.panel.querySelector<HTMLButtonElement>("[data-action=add]")!;
    add.textContent = options.addLabel ?? "New empty save";
    add.classList.toggle("hidden", !options.add);
    add.addEventListener("click", () => void this.addItem());
    this.items = this.panel.querySelector(".save-list-items")!;
    this.error = this.panel.querySelector(".save-list-error")!;
    // Clicks inside the list are not the entry's (a game's entry plays on a click).
    this.panel.addEventListener("click", (e) => e.stopPropagation());
  }

  get open(): boolean {
    return this.toggle.getAttribute("aria-expanded") === "true";
  }

  async setOpen(open: boolean) {
    this.toggle.setAttribute("aria-expanded", String(open));
    this.toggle.innerHTML = chevron(open ? "up" : "down");
    this.panel.classList.toggle("hidden", !open);
    if (open) await this.reload();
  }

  /** Reads the items again and redraws them, keeping the focus on the same button. */
  async reload() {
    this.contents = await this.options.load();
    const focused = document.activeElement as HTMLElement | null;
    const row = focused?.closest<HTMLElement>("[data-save]");
    const again = row && this.items.contains(row) ? { id: row.dataset["save"]!, action: focused!.dataset["action"] } : null;
    this.render();
    if (again) this.button(again.id, again.action)?.focus();
  }

  private button(id: string, action?: string): HTMLElement | null {
    return this.items.querySelector<HTMLElement>(`[data-save="${CSS.escape(id)}"] [data-action="${action ?? "pick"}"]`);
  }

  private render() {
    const { items, picked } = this.contents;
    const o = this.options;
    this.items.replaceChildren();
    if (items.length === 0) {
      const empty = document.createElement("li");
      empty.className = "save-list-empty muted small";
      empty.textContent = o.empty ?? "No saves yet.";
      this.items.append(empty);
      return;
    }
    for (const item of items) {
      const on = item.id === picked;
      const row = document.createElement("li");
      row.className = `save-item${on ? " picked" : ""}`;
      row.dataset["save"] = item.id;
      const tag = o.pick ? "button" : "div";
      row.innerHTML = `
        <${tag} class="save-pick"${o.pick ? ` type="button" data-action="pick" aria-pressed="${on}"` : ""}>
          <span class="save-mark" aria-hidden="true"></span>
          <span class="save-text">
            <span class="save-name"></span>
            <span class="save-detail muted small"></span>
          </span>
        </${tag}>
        <div class="save-actions">
          ${o.rename ? `<button type="button" class="btn btn-icon" data-action="rename" title="Rename">&#9998;</button>` : ""}
          ${o.importInto ? `<button type="button" class="btn small" data-action="import">Import…</button>` : ""}
          ${o.exportItem && !item.empty ? `<button type="button" class="btn small" data-action="export">Export</button>` : ""}
          ${o.remove ? `<button type="button" class="btn btn-icon rom-delete" data-action="delete" title="Delete">&#10005;</button>` : ""}
        </div>`;
      row.querySelector(".save-name")!.textContent = item.name;
      row.querySelector(".save-detail")!.textContent = on ? `${item.detail} · Picked` : item.detail;
      const pick = row.querySelector<HTMLElement>(".save-pick")!;
      if (o.pick) pick.title = on ? "The picked save" : `Pick ${item.name}`;
      row.querySelector("[data-action=rename]")?.setAttribute("aria-label", `Rename ${item.name}`);
      row.querySelector("[data-action=import]")?.setAttribute("aria-label", `Import a file into ${item.name}`);
      row.querySelector("[data-action=export]")?.setAttribute("aria-label", `Export ${item.name}`);
      row.querySelector("[data-action=delete]")?.setAttribute("aria-label", `Delete ${item.name}`);
      pick.addEventListener("click", () => {
        if (!on) void this.run(() => o.pick!(item.id));
      });
      row.querySelector("[data-action=rename]")?.addEventListener("click", () => this.startRename(item));
      row.querySelector("[data-action=import]")?.addEventListener("click", () => void this.run(() => o.importInto!(item.id)));
      row.querySelector("[data-action=export]")?.addEventListener("click", () => void this.run(() => o.exportItem!(item.id)));
      row.querySelector("[data-action=delete]")?.addEventListener("click", () => void this.deleteItem(item));
      this.items.append(row);
    }
  }

  /** Runs an action, then shows the list as it is now; a failure is told under the list. */
  private async run(action: () => Promise<unknown>) {
    if (this.busy) return;
    this.busy = true;
    this.error.textContent = "";
    try {
      await action();
    } catch (error) {
      this.error.textContent = `That did not work: ${error instanceof Error ? error.message : String(error)}`;
    } finally {
      this.busy = false;
    }
    await this.reload();
  }

  private async addItem() {
    const added: string[] = [];
    await this.run(async () => added.push(await this.options.add!()));
    const item = this.contents.items.find((i) => i.id === added[0]);
    if (!item) return;
    if (this.options.rename) this.startRename(item);
    else this.button(item.id)?.focus();
  }

  private async deleteItem(item: SaveListItem) {
    const yes = await this.options.ask(
      `Delete ${item.name}?`,
      `The save "${item.name}" of ${this.options.label} is deleted from this device for good. Export it first to keep a copy.`,
      { confirm: "Delete", cancel: "Keep it" },
    );
    if (yes) await this.run(() => this.options.remove!(item.id));
    // The row has gone: the focus goes to the list's add button or its first row.
    if (yes && !this.items.contains(document.activeElement)) {
      const add = this.panel.querySelector<HTMLElement>("[data-action=add]:not(.hidden)");
      (this.items.querySelector<HTMLElement>("[data-action=pick]") ?? add ?? this.toggle).focus();
    }
  }

  /** Swaps the item's name for a text field: Enter or leaving it keeps the name, Escape drops it. */
  private startRename(item: SaveListItem) {
    const row = this.items.querySelector<HTMLElement>(`[data-save="${CSS.escape(item.id)}"]`);
    if (!row) return;
    const form = document.createElement("form");
    form.className = "save-rename";
    form.innerHTML = `
      <input type="text" maxlength="60" required />
      <button type="submit" class="btn small">Save</button>`;
    const input = form.querySelector("input")!;
    input.value = item.name;
    input.setAttribute("aria-label", `New name for ${item.name}`);
    row.replaceChildren(form);
    input.focus();
    input.select();
    let done = false;
    const finish = async (keep: boolean) => {
      if (done) return;
      done = true;
      const name = input.value.trim();
      if (keep && name && name !== item.name) await this.run(() => this.options.rename!(item.id, name));
      else await this.reload();
      this.button(item.id, "rename")?.focus();
    };
    form.addEventListener("submit", (e) => {
      e.preventDefault();
      void finish(true);
    });
    input.addEventListener("keydown", (e) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      void finish(false);
    });
    // Leaving the field keeps the name, unless the focus went to its own Save button.
    form.addEventListener("focusout", (e) => {
      if (!form.contains(e.relatedTarget as Node | null)) void finish(true);
    });
  }
}
