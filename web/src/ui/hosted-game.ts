// The game screen of a hosted program (Pokémon Infinite Fusion 2): the
// desktop shell takes the game's own window into Pipit's, over the box where
// this screen leaves a transparent hole the size of a game screen. WebView2
// draws the page over the game whatever the window order, so the page must be
// clear there, and Pipit's dialogs show over the game. The game's window is in
// front while playing (it takes mouse and touch itself) and behind the page
// only while a Pipit dialog is open. Pipit's keyboard,
// controller and touch reach the game as key presses through the shell; the
// way back stops the game. Rules and mapping: features/hosted.ts.

import { fitBox, forwardsKey, hostedStatus, hostedStep, padChanges, sameRect, type HostedEvent, type HostedPhase, type Rect } from "../features/hosted";
import { programRuns } from "../features/programs";
import * as desktop from "../platform/desktop";
import type { BridgeResult } from "../platform/desktop";
import type { ProgramEntry, ResolvedTouchLayout } from "../types";
import { icon } from "./icons";
import type { Ask } from "./program-list";
import { TouchControls } from "./touch-controls";

/** Where a key press is Pipit's own business: its buttons, fields and dialogs. */
const PIPIT_TARGETS = "button, input, select, textarea, [contenteditable], .modal-backdrop";

export class HostedGame {
  readonly element: HTMLDivElement;
  readonly touch = new TouchControls();
  /** Asks before stopping; the app points it at its ConfirmDialog. */
  ask: Ask = async () => true;
  /** Called once the screen has closed, the game having exited. */
  onClose: (entry: ProgramEntry) => void = () => {};
  /** Called when the volume is changed here; the app keeps it as Pipit's volume setting. */
  onVolume: (volume: number) => void = () => {};
  /** Rebuilds Pipit and restarts it to play this game again; resolves if it did not restart. Unset: no button. */
  onRebuild: ((entry: ProgramEntry) => Promise<void>) | null = null;
  /** Whether this desktop app can rebuild itself; asked once. */
  private canRebuild: Promise<boolean> | null = null;
  private rebuildButton: HTMLButtonElement;
  private state: HostedPhase = { phase: "idle" };
  private entry: ProgramEntry | null = null;
  private box: HTMLElement;
  private hole: HTMLElement;
  private status: HTMLElement;
  /** What was last sent to the shell, so an unchanged layout is not sent again. */
  private placed: { runId: string; rect: Rect; scale: number; layer: desktop.HostLayer } | null = null;
  /** A Pipit dialog is open over the game: the page takes the mouse and touch there. */
  private asking = false;
  /** Pipit's buttons held now (controller and touch), as `Key` bits. */
  private pad = 0;
  /** Keyboard keys passed to the game and not yet released. */
  private keys = new Set<string>();
  private listening: Promise<void> | null = null;
  /** A slow re-check of the layout while hosting (see `watchScale`). */
  private recheck: number | null = null;
  /** Pipit's volume setting, which the game's own sound follows. */
  private volume = 1;
  /** Muted from this screen; for this run only. */
  private muted = false;
  private volumeInput: HTMLInputElement;
  private muteButton: HTMLButtonElement;
  /** The game-settings panel (volume, mute) under the top bar's gear. */
  private settings: HTMLElement;
  private gear: HTMLButtonElement;
  private settingsOpen = false;

  constructor() {
    this.element = document.createElement("div");
    this.element.className = "player hosted-player hidden";
    this.element.innerHTML = `
      <div class="toolbar">
        <div class="actions">
          <button class="btn btn-icon" data-action="hosted-back" title="Stop and return to the list" aria-label="Stop the game and return to the list">${icon("back")}</button>
          <span class="hosted-title"></span>
          <span class="toolbar-spacer"></span>
          <span class="toolbar-controller"></span>
          <button class="btn hidden" data-action="hosted-rebuild" title="Build Pipit from its source folder, restart into the new build and play">Rebuild and play</button>
          <button class="btn btn-icon" data-action="hosted-settings" title="Game settings" aria-label="Game settings" aria-expanded="false">${icon("gear")}</button>
          <button class="btn" data-action="hosted-fullscreen">Fullscreen</button>
        </div>
      </div>
      <div class="game-settings hidden" role="dialog" aria-label="Game settings">
        <label class="row" title="The game's volume (Pipit's volume setting)"><span>Volume</span><input type="range" min="0" max="1" step="0.05" aria-label="Game volume" /></label>
        <div class="row"><button class="btn" data-action="hosted-mute" aria-pressed="false">Mute</button></div>
      </div>
      <div class="stage">
        <div class="screen-box">
          <div class="hosted-hole" tabindex="0"></div>
          <p class="hosted-status" role="status"></p>
        </div>
      </div>`;
    this.box = this.element.querySelector(".screen-box")!;
    this.hole = this.element.querySelector(".hosted-hole")!;
    this.status = this.element.querySelector(".hosted-status")!;
    this.element.querySelector(".stage")!.append(this.touch.element);
    this.element.querySelector("[data-action=hosted-back]")!.addEventListener("click", () => void this.back());
    this.element.querySelector("[data-action=hosted-fullscreen]")!.addEventListener("click", () => {
      if (document.fullscreenElement) void document.exitFullscreen();
      else void this.element.requestFullscreen().catch(() => {});
    });
    this.element.addEventListener("contextmenu", (e) => e.preventDefault());
    this.rebuildButton = this.element.querySelector("[data-action=hosted-rebuild]")!;
    this.rebuildButton.addEventListener("click", () => void this.rebuild());
    this.settings = this.element.querySelector(".game-settings")!;
    this.gear = this.element.querySelector("[data-action=hosted-settings]")!;
    this.gear.addEventListener("click", () => this.setSettingsOpen(!this.settingsOpen));
    // A press anywhere but the panel or its gear closes the panel.
    document.addEventListener("pointerdown", (e) => {
      const target = e.target as Node;
      if (this.settingsOpen && !this.settings.contains(target) && !this.gear.contains(target)) this.setSettingsOpen(false);
    });
    this.volumeInput = this.settings.querySelector("input[type=range]")!;
    this.muteButton = this.element.querySelector("[data-action=hosted-mute]")!;
    this.volumeInput.addEventListener("input", () => {
      this.volume = Number(this.volumeInput.value);
      this.sendSound();
      this.onVolume(this.volume);
    });
    this.muteButton.addEventListener("click", () => {
      this.muted = !this.muted;
      this.showSound();
      this.sendSound();
    });

    new ResizeObserver(() => this.place()).observe(this.box);
    window.addEventListener("resize", () => this.place());
    this.watchScale();
    window.addEventListener("keydown", (e) => this.key(e, true));
    window.addEventListener("keyup", (e) => this.key(e, false));
    // Keys held when Pipit loses the keyboard would never see their release.
    window.addEventListener("blur", () => this.releaseKeys());
    this.showSound();
  }

  /** Whether the screen is shown (a hosted game is starting, playing or stopping). */
  get active(): boolean {
    return this.state.phase !== "idle";
  }

  /** The element the controller toggle sits in while this screen shows. */
  get controllerSlot(): HTMLElement {
    return this.element.querySelector(".toolbar-controller")!;
  }

  /**
   * Shows the screen and launches `entry` hosted, on save `slot` if one is
   * picked. A failed launch closes it again and is handed back, for the
   * program's card to explain.
   */
  async open(entry: ProgramEntry, slot?: string): Promise<BridgeResult<string>> {
    if (this.active) return { ok: false, code: "already_running", runId: this.runId ?? undefined };
    await this.listen();
    this.entry = entry;
    this.pad = 0;
    this.keys.clear();
    this.placed = null;
    this.asking = false;
    this.muted = false;
    this.showSound();
    this.element.querySelector(".hosted-title")!.textContent = entry.name;
    this.rebuildButton.setAttribute("aria-label", `Rebuild Pipit and play ${entry.name} again`);
    void this.showRebuild();
    this.step({ type: "launch" });
    document.documentElement.classList.add("hosting");
    this.element.classList.remove("hidden");
    this.recheck = window.setInterval(() => this.place(), 500);
    this.hole.focus();
    const result = await programRuns.launch(entry, slot, true);
    if (!result.ok) {
      this.step({ type: "launch-failed" }); // back to idle: the screen closes
      return result;
    }
    this.step({ type: "launched", runId: result.value });
    this.sendSound();
    // A run that was already going in its own window cannot be taken in.
    const placed = await this.place(true);
    if (placed && !placed.ok && placed.code === "not_hosted") {
      this.step({ type: "exited", runId: result.value });
      return { ok: false, code: "not_hosted", message: "It is already running in its own window. Close it there first." };
    }
    return result;
  }

  /** Follows Pipit's volume setting (0 to 1). */
  setVolume(volume: number) {
    if (volume === this.volume) return;
    this.volume = volume;
    this.showSound();
    this.sendSound();
  }

  /**
   * Opens or closes the settings panel. It floats over the screen box, so the
   * game's window goes behind the page meanwhile, as under a dialog.
   */
  private setSettingsOpen(open: boolean) {
    if (open === this.settingsOpen) return;
    this.settingsOpen = open;
    if (!open && this.settings.contains(document.activeElement)) this.hole.focus();
    this.settings.classList.toggle("hidden", !open);
    this.gear.setAttribute("aria-expanded", String(open));
    this.gear.classList.toggle("active", open);
    if (open) {
      // Under the gear, kept on screen.
      const right = this.element.getBoundingClientRect().right - this.gear.getBoundingClientRect().right;
      this.settings.style.right = `${Math.max(8, right)}px`;
    }
    this.place(true);
  }

  private showSound() {
    this.volumeInput.value = String(this.volume);
    this.muteButton.textContent = this.muted ? "Unmute" : "Mute";
    this.muteButton.setAttribute("aria-pressed", String(this.muted));
  }

  /** The game plays its own sound: the shell sets its audio session, once the game has one. */
  private sendSound() {
    const runId = this.runId;
    if (runId) void desktop.hostVolume(runId, this.volume, this.muted);
  }

  /** Pipit's buttons held now (controller and touch), passed on as the game's keys. */
  setPadKeys(keys: number) {
    const runId = this.runId;
    if (!runId) return;
    for (const { code, down } of padChanges(this.pad, keys)) void desktop.hostKey(runId, code, down);
    this.pad = keys;
  }

  /** Follows the app's touch layout: the stage is laid out as the player's. */
  applyLayout(layout: ResolvedTouchLayout, touchOn: boolean) {
    this.element.dataset["layout"] = layout;
    this.element.classList.toggle("touch-on", touchOn);
    requestAnimationFrame(() => {
      if (touchOn) this.touch.fit(layout, this.element.querySelector(".stage")!);
      this.place();
    });
  }

  private get runId(): string | null {
    return this.state.phase === "idle" ? null : this.state.runId;
  }

  /** Listens to the shell once for the page's life (each registration gets every event). */
  private listen(): Promise<void> {
    this.listening ??= (async () => {
      await desktop.onHosted((change) => this.step({ type: "attached", runId: change.runId, attached: change.attached }));
      await desktop.onExited((exit) => this.step({ type: "exited", runId: exit.runId }));
    })();
    return this.listening;
  }

  private step(event: HostedEvent) {
    const before = this.state;
    this.state = hostedStep(before, event);
    if (this.state === before) return;
    if (this.state.phase === "idle") {
      this.close();
      return;
    }
    const text = hostedStatus(this.state, this.entry?.name ?? "the game");
    if (this.status.textContent !== (text ?? "")) this.status.textContent = text ?? "";
    this.status.classList.toggle("hidden", text === null);
    // Until the game's window is in, the hole stays dark rather than showing the window behind the page.
    this.hole.classList.toggle("waiting", this.state.phase === "starting");
  }

  /** Sizes the hole to a game screen in the box and tells the shell, unless nothing changed. */
  private place(force = false): Promise<BridgeResult<boolean>> | null {
    if (!this.active) return null;
    const area = this.box.getBoundingClientRect();
    const rect = fitBox({ x: area.x, y: area.y, width: area.width, height: area.height });
    this.hole.style.left = `${rect.x - Math.round(area.x)}px`;
    this.hole.style.top = `${rect.y - Math.round(area.y)}px`;
    this.hole.style.width = `${rect.width}px`;
    this.hole.style.height = `${rect.height}px`;
    const runId = this.runId;
    if (!runId || rect.width === 0 || rect.height === 0) return null;
    const scale = window.devicePixelRatio || 1;
    // Over the page while playing: a window under the webview's own is fully
    // covered by it and Windows stops drawing it (the hole showed black), and
    // on top the game also gets the mouse and touch itself. Under the page
    // while a Pipit dialog or the settings panel is open, so they take the
    // clicks; the picture may go dark meanwhile.
    const layer: desktop.HostLayer = this.asking || this.settingsOpen ? "behind" : "front";
    const last = this.placed;
    if (!force && last && last.runId === runId && last.scale === scale && last.layer === layer && sameRect(last.rect, rect)) return null;
    this.placed = { runId, rect, scale, layer };
    return desktop.hostPlace(runId, rect, layer);
  }

  /**
   * Re-places the game when the page's scale changes (another monitor, or
   * zoom). Neither this nor a resize is sure to fire on every such change
   * (an emulated scale fires neither), so `recheck` also re-measures twice a
   * second; an unchanged layout is not sent.
   */
  private watchScale() {
    const query = matchMedia(`(resolution: ${window.devicePixelRatio || 1}dppx)`);
    query.addEventListener("change", () => {
      this.place();
      this.watchScale();
    }, { once: true });
  }

  private key(e: KeyboardEvent, down: boolean) {
    // Escape closes the settings panel rather than reaching the game.
    if (down && e.code === "Escape" && this.settingsOpen) {
      e.preventDefault();
      this.setSettingsOpen(false);
      return;
    }
    const runId = this.runId;
    if (!runId) return;
    if (down) {
      const target = e.target instanceof Element ? e.target : null;
      if (target?.closest(PIPIT_TARGETS) || !forwardsKey(e)) {
        // A held key still must not scroll the page or click the hole's neighbours.
        if (e.repeat && this.keys.has(e.code)) e.preventDefault();
        return;
      }
      e.preventDefault();
      this.keys.add(e.code);
      void desktop.hostKey(runId, e.code, true);
    } else if (this.keys.delete(e.code)) {
      // Only a key whose press went to the game is released there.
      e.preventDefault();
      void desktop.hostKey(runId, e.code, false);
    }
  }

  private releaseKeys() {
    const runId = this.runId;
    if (runId) for (const code of this.keys) void desktop.hostKey(runId, code, false);
    this.keys.clear();
  }

  /** Shows "Rebuild and play" once the shell says it can build. */
  private async showRebuild() {
    this.canRebuild ??= desktop.desktopBuildAvailable().then((r) => r.ok && r.value === true);
    const can = (await this.canRebuild) && !!this.onRebuild;
    this.rebuildButton.classList.toggle("hidden", !can);
  }

  /**
   * Rebuilds Pipit with its dialog over the game, which goes behind the page
   * meanwhile. On success Pipit restarts (the shell stops the game first, so
   * its saves go back); otherwise play goes on.
   */
  private async rebuild() {
    const entry = this.entry;
    if (!entry || !this.onRebuild || this.state.phase !== "playing") return;
    this.setSettingsOpen(false);
    this.releaseKeys();
    this.setPadKeys(0);
    this.asking = true;
    this.place(true);
    await this.onRebuild(entry).finally(() => {
      this.asking = false;
    });
    if (!this.active) return;
    this.place(true);
    this.hole.focus();
  }

  /** The way back: asks, then stops the game; the screen closes on its exit. */
  private async back() {
    const entry = this.entry;
    if (!entry || !this.runId || (this.state.phase !== "playing" && this.state.phase !== "starting")) return;
    this.setSettingsOpen(false);
    this.releaseKeys();
    this.setPadKeys(0);
    this.asking = true;
    this.place(true);
    const agreed = await this.ask(
      `Stop ${entry.name}?`,
      "The game closes as if you closed its window: anything you have not saved in the game is lost.",
      { confirm: "Stop", cancel: "Keep playing" },
    ).finally(() => {
      this.asking = false;
    });
    if (!agreed || !this.active) {
      this.place(true);
      this.hole.focus();
      return;
    }
    this.step({ type: "stop" });
    const result = await programRuns.stop(entry.executableId);
    if (!result.ok) {
      this.step({ type: "stop-failed" });
      this.status.textContent = "It could not be stopped. Close it from the game's own menu.";
      this.status.classList.remove("hidden");
      return;
    }
    // No run left to stop: it ended meanwhile, and its exit may have come first.
    const now = this.state as HostedPhase; // `step` changed it, which the narrowing above cannot see
    if (!result.value && now.phase === "stopping" && !programRuns.state(entry.executableId).running) {
      this.step({ type: "exited", runId: now.runId });
    }
  }

  private close() {
    const entry = this.entry;
    this.state = { phase: "idle" };
    this.entry = null;
    this.placed = null;
    this.pad = 0;
    this.keys.clear();
    this.status.textContent = "";
    this.setSettingsOpen(false);
    if (this.recheck !== null) window.clearInterval(this.recheck);
    this.recheck = null;
    if (document.fullscreenElement === this.element) void document.exitFullscreen();
    this.element.classList.add("hidden");
    document.documentElement.classList.remove("hosting");
    if (entry) this.onClose(entry);
  }
}
