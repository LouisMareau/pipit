// Adding or editing a program of the Other tab (desktop app only): its folder,
// picked through the shell's native picker, the program's file in it, a name
// and optional arguments. The shell checks the file and hands back the ids the
// entry keeps; the page never holds a path it could launch (design:
// docs/research/saved-programs.md). The bridge cannot list a folder's files
// yet, so the file name is typed and checked on save.

import { folderTakenBy } from "../features/programs";
import { checkExecutable, pickFolder, type BridgeCode, type PickedFolder } from "../platform/desktop";
import * as storage from "../platform/storage";
import { programKind, type ProgramEntry } from "../types";
import { icon } from "./icons";

/** The longest name a card shows. */
const NAME_MAX = 60;

/**
 * A bridge refusal in plain words; `fileName` is the program the user typed,
 * `message` the shell's own text (which names the folders for `game_ambiguous`).
 * The cards' re-pick and the Infinite Fusion add use it too.
 */
export function explain(code: BridgeCode, fileName: string, message?: string): string {
  switch (code) {
    case "not_the_game":
      return "That folder does not look like Pokémon Infinite Fusion 2. Pick the folder that holds the game's Game.ini, its Data folder and its .exe (usually named InfiniteFusion2), or the folder that contains it.";
    case "game_no_program":
      return "This looks like Pokémon Infinite Fusion 2, but its game program (InfiniteFusion2.exe or Game.exe) is not in the folder. Pipit does not start launchers.";
    case "game_ambiguous":
      return message ?? "More than one Pokémon Infinite Fusion 2 was found in that folder. Pick the one you want to play.";
    case "folder_too_broad":
      return "Choose the program's own folder, not a whole drive.";
    case "folder_unreadable":
      return "Pipit cannot read that folder. Check that it still exists and that you can open it.";
    case "dialog_failed":
      return "The folder picker did not open. Try again.";
    case "unknown_folder":
      return "That folder is no longer known. Choose it again.";
    case "bad_file_name":
      return "Type only the program's file name, such as Game.exe, without a folder in front.";
    case "not_found":
      return `There is no ${fileName} in that folder.`;
    case "not_a_file":
      return `${fileName} is a folder, not a program.`;
    case "outside_folder":
      return `${fileName} leads outside the folder. Choose the folder the program really sits in.`;
    case "unsupported_type":
      return `${fileName} is not a program Pipit can start. On Windows, use the .exe file.`;
    case "not_available":
      return "The desktop app could not be reached. Restart Pipit and try again.";
    default:
      return `That did not work (${code}).`;
  }
}

/** "Game.exe" → "Game", as the name proposed until the user types one. */
const nameFromFile = (fileName: string) => fileName.replace(/\.exe$/i, "").trim().slice(0, NAME_MAX);

export class ProgramDialog {
  readonly element: HTMLDivElement;
  private resolve: ((entry: ProgramEntry | null) => void) | null = null;
  /** The entry being edited; null while adding. */
  private editing: ProgramEntry | null = null;
  /** The folder the entry will keep: the edited entry's, or a newly picked one. */
  private folder: PickedFolder | null = null;
  /** The name follows the file name until the user types their own. */
  private nameTouched = false;
  /** Where focus goes back to when the dialog closes. */
  private opener: HTMLElement | null = null;
  private busy = false;

  constructor() {
    this.element = document.createElement("div");
    this.element.className = "modal-backdrop hidden";
    this.element.innerHTML = `
      <div class="modal program-dialog" role="dialog" aria-modal="true" aria-labelledby="program-title" aria-describedby="program-intro">
        <header class="modal-header">
          <h2 id="program-title"></h2>
          <button type="button" class="btn btn-icon" data-action="close" aria-label="Close">${icon("close")}</button>
        </header>
        <p class="muted small" id="program-intro">A program installed on this computer. Pipit starts it from its folder; removing it from the list later never touches its files.</p>
        <form novalidate>
          <div class="row program-folder">
            <span id="program-folder-label">Folder</span>
            <span class="program-folder-path" id="program-folder-path"></span>
            <button type="button" class="btn" data-action="pick" aria-describedby="program-folder-label program-folder-path"></button>
          </div>
          <label class="row"><span>Program file</span><input type="text" name="file" autocomplete="off" spellcheck="false" placeholder="Game.exe" aria-describedby="program-file-hint" /></label>
          <p class="muted small program-hint" id="program-file-hint">The program's file name in that folder, such as Game.exe.</p>
          <label class="row"><span>Name</span><input type="text" name="name" autocomplete="off" maxlength="${NAME_MAX}" /></label>
          <label class="row"><span>Arguments</span><input type="text" name="args" autocomplete="off" spellcheck="false" placeholder="Optional" aria-describedby="program-args-hint" /></label>
          <p class="muted small program-hint" id="program-args-hint">Passed to the program as typed. Put quotes around one that has spaces.</p>
          <p class="program-error" role="alert"></p>
          <footer class="modal-footer">
            <button type="button" class="btn" data-action="close">Cancel</button>
            <button type="submit" class="btn btn-primary" data-action="save"></button>
          </footer>
        </form>
      </div>`;

    const form = this.element.querySelector("form")!;
    form.addEventListener("submit", (e) => {
      e.preventDefault();
      void this.save();
    });
    this.input("file").addEventListener("input", () => {
      if (!this.nameTouched) this.input("name").value = nameFromFile(this.fileName());
    });
    this.input("name").addEventListener("input", () => {
      this.nameTouched = this.input("name").value.trim() !== "";
    });
    this.element.addEventListener("click", (e) => {
      const target = e.target as HTMLElement;
      if (target === this.element) {
        this.finish(null);
        return;
      }
      const action = target.closest<HTMLElement>("[data-action]")?.dataset["action"];
      if (action === "close") this.finish(null);
      else if (action === "pick") void this.pick();
    });
    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && this.resolve) this.finish(null);
    });
  }

  /**
   * Opens the dialog to add a program (no `entry`) or to edit one; resolves with
   * the entry to save, or null when cancelled. Nothing is stored here.
   */
  open(entry?: ProgramEntry): Promise<ProgramEntry | null> {
    this.finish(null);
    this.opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    this.editing = entry ?? null;
    this.folder = entry ? { folderId: entry.folderId, displayPath: entry.folderPath } : null;
    this.nameTouched = !!entry;
    // A game Pipit found by itself keeps the folder and program it found: the
    // card's re-pick runs the detection again instead.
    const found = !!entry && programKind(entry) !== "generic";
    this.element.querySelector<HTMLButtonElement>("[data-action=pick]")!.classList.toggle("hidden", found);
    this.input("file").readOnly = found;
    this.element.querySelector("#program-file-hint")!.textContent = found
      ? "Found by Pipit in the game's folder."
      : "The program's file name in that folder, such as Game.exe.";
    this.input("file").value = entry?.fileName ?? "";
    this.input("name").value = entry?.name ?? "";
    this.input("args").value = entry?.args ?? "";
    this.element.querySelector("#program-title")!.textContent = entry ? `Edit ${entry.name}` : "Add a program";
    this.element.querySelector("[data-action=save]")!.textContent = entry ? "Save" : "Add";
    this.setError("");
    this.showFolder();
    this.element.classList.remove("hidden");
    // Adding starts with the folder; editing with the name, the likeliest change.
    (entry ? this.input("name") : this.element.querySelector<HTMLButtonElement>("[data-action=pick]")!).focus();
    return new Promise((resolve) => {
      this.resolve = resolve;
    });
  }

  private input(name: "file" | "name" | "args"): HTMLInputElement {
    return this.element.querySelector<HTMLInputElement>(`input[name=${name}]`)!;
  }

  private fileName(): string {
    return this.input("file").value.trim();
  }

  private showFolder() {
    const path = this.element.querySelector<HTMLElement>(".program-folder-path")!;
    path.textContent = this.folder?.displayPath ?? "None chosen yet";
    path.classList.toggle("muted", !this.folder);
    path.title = this.folder?.displayPath ?? "";
    this.element.querySelector("[data-action=pick]")!.textContent = this.folder
      ? this.editing
        ? "Pick the folder again…"
        : "Change…"
      : "Choose…";
  }

  private setError(text: string) {
    this.element.querySelector(".program-error")!.textContent = text;
  }

  private async pick() {
    if (this.busy) return;
    this.busy = true;
    this.setError("");
    const picked = await pickFolder();
    this.busy = false;
    if (!this.resolve) return; // closed meanwhile
    if (!picked.ok) {
      this.setError(explain(picked.code, this.fileName()));
      return;
    }
    if (!picked.value) return; // cancelled: keep what was there
    this.folder = picked.value;
    this.showFolder();
    // Next step: the file, unless one is typed already.
    (this.fileName() ? this.element.querySelector<HTMLButtonElement>("[data-action=pick]")! : this.input("file")).focus();
  }

  private async save() {
    if (this.busy) return;
    const fileName = this.fileName();
    if (!this.folder) {
      this.setError("Choose the folder the program is installed in.");
      this.element.querySelector<HTMLButtonElement>("[data-action=pick]")!.focus();
      return;
    }
    if (!fileName) {
      this.setError("Type the program's file name, such as Game.exe.");
      this.input("file").focus();
      return;
    }
    const name = (this.input("name").value.trim() || nameFromFile(fileName)).slice(0, NAME_MAX);
    if (!name) {
      this.setError("Give the program a name.");
      this.input("name").focus();
      return;
    }
    const old = this.editing;
    let ids = old ? { folderId: old.folderId, folderPath: old.folderPath, fileName: old.fileName, executableId: old.executableId } : null;
    // Only a new folder or file is checked: renaming an entry whose folder has
    // gone missing must still work (the card offers the re-pick for that).
    if (!ids || ids.folderId !== this.folder.folderId || ids.fileName !== fileName) {
      this.busy = true;
      this.setError("");
      const checked = await checkExecutable(this.folder.folderId, fileName);
      this.busy = false;
      if (!this.resolve) return;
      if (!checked.ok) {
        this.setError(explain(checked.code, fileName));
        (checked.code === "unknown_folder" ? this.element.querySelector<HTMLButtonElement>("[data-action=pick]")! : this.input("file")).focus();
        return;
      }
      ids = {
        folderId: checked.value.folderId,
        folderPath: this.folder.displayPath,
        fileName: checked.value.fileName,
        executableId: checked.value.executableId,
      };
    }
    // A folder is in the list once. An entry keeping its own folder is not
    // checked, so one that shared it before this rule can still be renamed.
    if (ids.folderId !== old?.folderId) {
      const taken = folderTakenBy(await storage.listPrograms(), ids.folderId, old?.id);
      if (!this.resolve) return;
      if (taken) {
        this.setError(`That folder is already in the list, as "${taken.name}".`);
        this.element.querySelector<HTMLButtonElement>("[data-action=pick]")!.focus();
        return;
      }
    }
    this.finish({
      id: old?.id ?? crypto.randomUUID(),
      kind: old?.kind ?? "generic",
      addedAt: old?.addedAt ?? Date.now(),
      name,
      args: this.input("args").value,
      ...ids,
      ...(old?.saveSlot ? { saveSlot: old.saveSlot } : {}),
    });
  }

  private finish(entry: ProgramEntry | null) {
    const resolve = this.resolve;
    if (!resolve) return;
    this.resolve = null;
    this.busy = false;
    this.element.classList.add("hidden");
    if (this.opener?.isConnected) this.opener.focus();
    this.opener = null;
    resolve(entry);
  }
}
