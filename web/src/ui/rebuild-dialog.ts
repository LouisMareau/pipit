// "Rebuild and play": the modal that follows Pipit rebuilding itself (a
// desktop build made from a source checkout). The shell runs the build and
// streams its output; this shows the last lines and the time taken, offers
// Cancel, and on success asks the shell to restart into the new build, which
// then starts the game. A failed or cancelled build changes nothing: the
// running Pipit stays as it was. A restart the shell refuses for now (a game
// in its own window, a build running) can be tried again without rebuilding.

import * as desktop from "../platform/desktop";
import type { BridgeCode, BridgeResult, BuildEvent } from "../platform/desktop";

/** How many of the build's last lines are shown. */
const TAIL = 12;

type Phase = "idle" | "running" | "cancelling" | "restarting" | "refused" | "failed";

/** Restart refusals that pass once the user acts: the build stays on disk, so Restart now retries without rebuilding. */
const RETRYABLE: BridgeCode[] = ["game_running", "busy"];

/** Minutes and seconds, as 1:05. */
function elapsedText(ms: number): string {
  const s = Math.floor(ms / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** Why the build could not start or Pipit could not restart, in words. */
function failureText(result: BridgeResult<unknown>): string {
  if (result.ok) return "";
  switch (result.code) {
    case "busy":
      return "A build is already running.";
    case "not_built":
      return "The new build is not ready, so Pipit was not restarted.";
    case "game_running":
      return "A game is running in its own window. Close it, then press Restart now.";
    case "not_available":
      return "The desktop app could not be reached.";
    default:
      return result.message ?? `It did not work (${result.code}).`;
  }
}

export class RebuildDialog {
  readonly element: HTMLDivElement;
  private phase: Phase = "idle";
  private executableId = "";
  private lines: string[] = [];
  private started = 0;
  private timer: number | null = null;
  private listening: Promise<unknown> | null = null;
  private opener: HTMLElement | null = null;
  private resolve: (() => void) | null = null;
  private title: HTMLElement;
  private status: HTMLElement;
  private log: HTMLElement;
  private time: HTMLElement;
  private cancelButton: HTMLButtonElement;
  private closeButton: HTMLButtonElement;
  private retryButton: HTMLButtonElement;

  constructor() {
    this.element = document.createElement("div");
    this.element.className = "modal-backdrop hidden";
    this.element.innerHTML = `
      <div class="modal rebuild-dialog" role="dialog" aria-modal="true" aria-labelledby="rebuild-title" aria-describedby="rebuild-status">
        <header class="modal-header">
          <h2 id="rebuild-title"></h2>
          <span class="muted small rebuild-time" aria-label="Time taken"></span>
        </header>
        <p id="rebuild-status" class="rebuild-status" role="status"></p>
        <pre class="rebuild-log" tabindex="0" aria-label="The build's last lines"></pre>
        <footer class="modal-footer">
          <span></span>
          <button class="btn" data-action="rebuild-cancel">Cancel</button>
          <button class="btn hidden" data-action="rebuild-close">Close</button>
          <button class="btn btn-primary hidden" data-action="rebuild-retry">Restart now</button>
        </footer>
      </div>`;
    this.title = this.element.querySelector("#rebuild-title")!;
    this.status = this.element.querySelector(".rebuild-status")!;
    this.log = this.element.querySelector(".rebuild-log")!;
    this.time = this.element.querySelector(".rebuild-time")!;
    this.cancelButton = this.element.querySelector("[data-action=rebuild-cancel]")!;
    this.closeButton = this.element.querySelector("[data-action=rebuild-close]")!;
    this.cancelButton.addEventListener("click", () => void this.cancel());
    this.closeButton.addEventListener("click", () => this.close());
    this.retryButton = this.element.querySelector("[data-action=rebuild-retry]")!;
    this.retryButton.addEventListener("click", () => void this.restart());
    // Escape cancels a build under way, or closes a failed or refused one. A click on the
    // backdrop does nothing: a build is not something to drop by accident.
    document.addEventListener("keydown", (e) => {
      if (e.key !== "Escape" || this.phase === "idle") return;
      e.preventDefault();
      e.stopPropagation();
      if (this.phase === "running") void this.cancel();
      else if (this.phase === "failed" || this.phase === "refused") this.close();
    });
  }

  /** Whether the dialog is showing. */
  get open(): boolean {
    return this.phase !== "idle";
  }

  /**
   * Builds Pipit and, on success, restarts it to play `executableId`.
   * Resolves when the dialog closes (a failure or a cancel); on success the
   * app closes before that.
   */
  run(executableId: string): Promise<void> {
    if (this.open) return Promise.resolve();
    this.executableId = executableId;
    this.opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    this.lines = [];
    this.log.textContent = "";
    this.started = Date.now();
    this.tick();
    this.timer = window.setInterval(() => this.tick(), 1000);
    this.show("running", "Rebuilding Pipit", "Building the desktop app from its source folder. Pipit restarts into the new build when it is done.");
    this.element.classList.remove("hidden");
    this.cancelButton.focus();
    const closed = new Promise<void>((resolve) => {
      this.resolve = resolve;
    });
    void this.begin();
    return closed;
  }

  private async begin() {
    // Listen before starting, so no line is missed.
    this.listening ??= desktop.onDesktopBuild((event) => this.event(event));
    const listened = (await this.listening) as BridgeResult<unknown>;
    if (!listened.ok) return this.fail(failureText(listened));
    const started = await desktop.desktopBuildStart();
    if (!started.ok && this.phase === "running") this.fail(failureText(started));
  }

  private event(event: BuildEvent) {
    if (this.phase === "idle") return;
    if ("line" in event) {
      // npm prints blank lines between its steps; they would crowd the tail.
      if (!event.line.trim()) return;
      this.lines.push(event.line);
      if (this.lines.length > TAIL) this.lines.splice(0, this.lines.length - TAIL);
      this.log.textContent = this.lines.join("\n");
      return;
    }
    if (this.phase === "cancelling") {
      this.close();
      return;
    }
    if (event.ok) void this.restart();
    else this.fail(`The build failed${event.code === null ? "" : ` (exit code ${event.code})`}. Pipit stays as it was.`);
  }

  /** Restarts into the new build; also Restart now after a refusal, which builds nothing again. */
  private async restart() {
    if (this.phase !== "running" && this.phase !== "refused") return;
    this.stopTimer();
    this.show("restarting", "Restarting Pipit", "The build is done. Pipit closes and opens again on the new build, then starts the game.");
    this.cancelButton.classList.add("hidden");
    this.closeButton.classList.add("hidden");
    this.retryButton.classList.add("hidden");
    const result = await desktop.desktopBuildRestart(this.executableId);
    if (result.ok) return;
    if (RETRYABLE.includes(result.code)) this.refuse(failureText(result));
    else this.fail(failureText(result));
  }

  /** The build is done but the restart must wait: Restart now tries again, Close keeps this Pipit. */
  private refuse(text: string) {
    this.show("refused", "Restart waiting", text);
    this.closeButton.classList.remove("hidden", "btn-primary");
    this.retryButton.classList.remove("hidden");
    this.retryButton.focus();
  }

  private async cancel() {
    if (this.phase !== "running") return;
    this.show("cancelling", "Rebuilding Pipit", "Stopping the build…");
    this.cancelButton.setAttribute("aria-disabled", "true");
    const result = await desktop.desktopBuildCancel();
    // The build's end follows a cancel; without a build there is nothing to wait for.
    if (!result.ok || !result.value) this.close();
  }

  private fail(text: string) {
    this.stopTimer();
    this.show("failed", "Rebuild failed", text);
    this.cancelButton.classList.add("hidden");
    this.retryButton.classList.add("hidden");
    this.closeButton.classList.remove("hidden");
    this.closeButton.classList.add("btn-primary");
    this.closeButton.focus();
  }

  private show(phase: Phase, title: string, status: string) {
    this.phase = phase;
    this.element.dataset["phase"] = phase;
    this.title.textContent = title;
    this.status.textContent = status;
  }

  private tick() {
    this.time.textContent = elapsedText(Date.now() - this.started);
  }

  private stopTimer() {
    if (this.timer !== null) window.clearInterval(this.timer);
    this.timer = null;
  }

  private close() {
    this.stopTimer();
    this.phase = "idle";
    delete this.element.dataset["phase"];
    this.element.classList.add("hidden");
    this.cancelButton.classList.remove("hidden");
    this.cancelButton.removeAttribute("aria-disabled");
    this.closeButton.classList.add("hidden");
    this.retryButton.classList.add("hidden");
    if (this.opener?.isConnected) this.opener.focus();
    this.opener = null;
    const resolve = this.resolve;
    this.resolve = null;
    resolve?.();
  }
}
