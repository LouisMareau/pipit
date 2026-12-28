// "Does this game work?": the player answers, reads exactly what would be sent,
// and sends it if they choose. Where it goes is the sender's business (see
// `features/sender.ts`). Opening the window and reading it make no request,
// and an answer is not kept. After "No" or "Crashed" they can add Pipit's report
// on the game (`features/gamelist/report.ts`), read and sent the same way. The
// wording and its reasons are in docs/research/game-report-sending.md and
// game-problem-report.md.

import { CAPS, cleanLine, lineLength, type Answer, type Entry } from "../features/gamelist/entry";
import { fileFingerprint } from "../features/gamelist/identity";
import { ANSWER_WORDS, CONSOLE_WORDS } from "../features/gamelist/form";
import { problemReport } from "../features/gamelist/report";
import type { Run } from "../features/gamelist/run";
import { PIPIT_VERSION } from "../features/pipit-version";
import { sender, type Delivery } from "../features/sender";
import { isDesktop } from "../platform/desktop";
import type { RomEntry } from "../types";

type Step = "ask" | "review" | "unknown";

const HEADINGS: Record<Step, string> = {
  ask: "Does this game work?",
  review: "This is what will be sent",
  unknown: "Does this game work?",
};

export class ReportDialog {
  readonly element: HTMLDivElement;
  /** The window has closed, however it was. */
  onClose: () => void = () => {};
  private game: Pick<Entry, "console" | "name" | "number" | "fingerprint"> | null = null;
  /** What the review step shows, and so what is sent. */
  private entry: Entry | null = null;
  /** The run of the game asked about that a report after `answer` is on; null when none was kept. */
  private runFor: (answer: Answer) => Promise<Run | null> = async () => null;
  private sending = false;
  /** Raised when the step changes, so a late result is not told in the wrong place. */
  private shown = 0;

  constructor() {
    this.element = document.createElement("div");
    this.element.className = "modal-backdrop report-dialog hidden";
    const choices = (Object.keys(ANSWER_WORDS) as Answer[])
      .map((answer) => `<label class="report-choice"><input type="radio" name="report-answer" value="${answer}" /><span>${ANSWER_WORDS[answer]}</span></label>`)
      .join("");
    this.element.innerHTML = `
      <div class="modal" role="dialog" aria-modal="true" aria-labelledby="report-heading">
        <header class="modal-header">
          <h2 id="report-heading" tabindex="-1"></h2>
          <button type="button" class="btn btn-icon" data-action="close" title="Close" aria-label="Close">&#10005;</button>
        </header>
        <form data-step="ask">
          <p class="report-game muted"></p>
          <div class="report-choices" role="radiogroup" aria-labelledby="report-heading">${choices}</div>
          <label class="report-line"><span>Anything to add? (optional)</span>
            <input type="text" autocomplete="off" aria-describedby="report-hint" />
          </label>
          <p class="report-hint muted small"><span id="report-hint">One line, up to ${CAPS.line} characters. Other players can read it.</span> <span class="report-count"></span></p>
          <p class="report-long small" role="status"></p>
          <footer class="modal-footer">
            <button type="button" class="btn" data-action="report">Send a report</button>
            <button type="submit" class="btn btn-primary">Next</button>
          </footer>
        </form>
        <div data-step="review">
          <p class="report-about"></p>
          <dl class="report-fields"></dl>
          <p class="muted small">The file fingerprint is a short code worked out from the game's file. It tells a ROM hack from the original, and the game cannot be rebuilt from it.</p>
          <p class="muted small">Nothing else is sent: no game, no save, no file name.</p>
          <p class="report-notice"></p>
          <p class="report-offline" role="status"></p>
          <footer class="modal-footer">
            <button type="button" class="btn" data-action="back">Back</button>
            <button type="button" class="btn btn-primary" data-action="send"></button>
          </footer>
          <p class="report-result" role="status"></p>
          <p class="report-way-out"></p>
        </div>
        <div data-step="unknown">
          <p>This game&#8217;s file does not say its name or number, so an answer could not be matched to it.</p>
        </div>
      </div>`;
    this.find(".report-notice").textContent = sender.notice;
    this.find('[data-action="send"]').textContent = sender.action;

    this.find("form").addEventListener("submit", (e) => {
      e.preventDefault();
      this.review();
    });
    this.find("form").addEventListener("input", () => this.update());
    this.element.addEventListener("click", (e) => {
      const target = e.target as HTMLElement;
      if (target === this.element) {
        this.close();
        return;
      }
      switch (target.closest<HTMLElement>("[data-action]")?.dataset["action"]) {
        case "close":
          this.close();
          break;
        case "back":
          this.show("ask");
          break;
        case "report":
          void this.reviewWithReport();
          break;
        case "send":
          this.send();
          break;
      }
    });
    document.addEventListener("keydown", (e) => {
      if (!this.isOpen) return;
      if (e.key === "Escape") this.close();
      else if (e.key === "Tab") this.keepFocus(e);
    });
    for (const type of ["online", "offline"]) window.addEventListener(type, () => this.updateOffline());
  }

  get isOpen(): boolean {
    return !this.element.classList.contains("hidden");
  }

  /** Asks about `rom`. Its header and its file's fingerprint say which game it is: never the file's name, nor the older `title`. */
  open(rom: RomEntry, runFor: (answer: Answer) => Promise<Run | null>) {
    this.runFor = runFor;
    const { name = "", number = "" } = rom.header ?? {};
    const system = rom.system ?? "gba";
    this.game = system !== "ps1" && (name || number) ? { console: system, name, number, fingerprint: fileFingerprint(rom.id) } : null;
    this.find<HTMLFormElement>("form").reset();
    this.element.classList.remove("hidden");
    if (this.game) {
      this.find(".report-game").textContent = [name || "Untitled", number, CONSOLE_WORDS[this.game.console]].filter(Boolean).join(" · ");
    }
    this.show(this.game ? "ask" : "unknown");
  }

  close() {
    this.shown++;
    this.element.classList.add("hidden");
    this.onClose();
  }

  private show(step: Step) {
    this.shown++;
    this.sending = false;
    for (const part of this.element.querySelectorAll<HTMLElement>("[data-step]")) {
      part.classList.toggle("hidden", part.dataset["step"] !== step);
    }
    const heading = this.find("#report-heading");
    heading.textContent = HEADINGS[step];
    this.find(".report-result").textContent = "";
    this.find(".report-way-out").replaceChildren();
    this.update();
    this.updateOffline();
    this.find(".modal").scrollTop = 0;
    if (step === "ask") (this.answerInput() ?? this.find<HTMLInputElement>("input[type=radio]")).focus();
    else heading.focus();
  }

  private get answer(): Answer | undefined {
    return this.answerInput()?.value as Answer | undefined;
  }

  private answerInput() {
    return this.element.querySelector<HTMLInputElement>("input[type=radio]:checked");
  }

  /** The first step's buttons and the count of its line. */
  private update() {
    const answer = this.answer;
    this.find<HTMLButtonElement>("[type=submit]").disabled = !answer;
    this.find('[data-action="report"]').classList.toggle("hidden", !answer || answer === "yes");
    const length = lineLength(this.find<HTMLInputElement>("input[type=text]").value);
    this.find(".report-count").textContent = `${length} / ${CAPS.line}`;
    this.find(".report-long").textContent = length > CAPS.line ? `Only the first ${CAPS.line} characters are sent.` : "";
  }

  /** A hint only: browsers can be wrong about being offline, so sending stays possible. */
  private updateOffline() {
    this.find(".report-offline").textContent = navigator.onLine
      ? ""
      : "You seem to be offline. Sending needs an internet connection; everything else in Pipit works without one.";
  }

  private async reviewWithReport() {
    const { answer, shown } = this;
    if (!answer || answer === "yes") return;
    const run = await this.runFor(answer);
    // The window was closed or the answer changed meanwhile.
    if (shown === this.shown && answer === this.answer) this.review({ run });
  }

  /** Shows what would be sent: the answer, and Pipit's report on a run when `about` is given. */
  private review(about?: { run: Run | null }) {
    const answer = this.answer;
    if (!this.game || !answer) return;
    const line = cleanLine(this.find<HTMLInputElement>("input[type=text]").value);
    this.entry = { schema: 1, ...this.game, version: about?.run?.version ?? PIPIT_VERSION, answer, line };
    if (about) this.entry.report = problemReport(this.game.console, about.run);
    this.find(".report-about").textContent = about ? `${aboutReport(about.run)} The report holds no part of the game or your save.` : "";
    const { title, fields } = sender.preview(this.entry);
    const rows = title === null ? fields : [{ heading: "Title", value: title }, ...fields];
    this.find(".report-fields").replaceChildren(
      ...rows.flatMap(({ heading, value }) => {
        const term = document.createElement("dt");
        term.textContent = heading;
        const text = document.createElement("dd");
        text.textContent = value || "none";
        text.classList.toggle("muted", !value);
        return [term, text];
      }),
    );
    this.show("review");
  }

  /** Runs in the click itself: `sender.send` must be called before anything is awaited. */
  private send() {
    if (!this.entry || this.sending) return;
    this.sending = true;
    const shown = this.shown;
    sender
      .send(this.entry)
      .catch((error): Delivery => {
        console.warn("could not send an entry", error);
        return { ok: false, reason: "failed" };
      })
      .then((delivery) => {
        if (shown !== this.shown) return;
        this.sending = false;
        this.tell(delivery);
      });
  }

  private tell(delivery: Delivery) {
    this.find(".report-result").textContent = resultText(delivery);
    const link = "link" in delivery ? delivery.link : undefined;
    const wayOut = link === undefined ? [] : [isDesktop() ? this.copyButton(link) : plainLink(link)];
    this.find(".report-way-out").replaceChildren(...wayOut);
    this.find(".report-way-out").scrollIntoView({ block: "nearest" });
  }

  /** For the desktop app, whose window opens no links. */
  private copyButton(link: string): HTMLElement {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "btn";
    button.textContent = "Copy the link";
    button.addEventListener("click", async () => {
      const copied = await navigator.clipboard.writeText(link).then(
        () => true,
        () => false,
      );
      button.textContent = copied ? "Copied: paste it in your browser" : "The link could not be copied";
    });
    return button;
  }

  /** Tab goes round inside the window. */
  private keepFocus(e: KeyboardEvent) {
    const isAnswer = (el: Element | null) => el instanceof HTMLInputElement && el.type === "radio";
    // The answers are one stop, the first one: arrows move between them.
    const answer = this.answerInput() ?? this.find("input[type=radio]");
    const stops = Array.from(this.element.querySelectorAll<HTMLElement>("button:not(:disabled), input, a[href]")).filter(
      (el) => el.getClientRects().length > 0 && (!isAnswer(el) || el === answer),
    );
    const first = stops[0]!;
    const last = stops[stops.length - 1]!;
    const at = document.activeElement;
    const inside = this.element.contains(at);
    const atStart = at === first || at === this.find("#report-heading");
    if (e.shiftKey ? !inside || atStart : !inside || at === last) {
      e.preventDefault();
      (e.shiftKey ? last : first).focus();
    }
  }

  private find<T extends HTMLElement = HTMLElement>(selector: string): T {
    return this.element.querySelector<T>(selector)!;
  }
}

/** What the report comes down to, for someone who does not read its codes. */
function aboutReport(run: Run | null): string {
  if (!run) return "Pipit has kept no record of this game yet, and the report says so.";
  if (!run.stop && run.requests.length === 0) return "Pipit noted nothing that it could not do, and the report says so.";
  return "The Pipit report says what Pipit could not do.";
}

function resultText(delivery: Delivery): string {
  if (!delivery.ok) {
    return delivery.reason === "blocked" ? "Your browser did not open the page." : "Pipit could not open your browser.";
  }
  if (delivery.state === "sent") return "Sent. Thank you!";
  return "The entry should now be open in your browser. Nothing is published until you submit it there. If you had to sign in and the form came up empty, open it again from here.";
}

/** No popup blocker stops a plain link. */
function plainLink(link: string): HTMLElement {
  const anchor = document.createElement("a");
  anchor.href = link;
  anchor.target = "_blank";
  anchor.rel = "noopener noreferrer";
  anchor.textContent = "Open the entry";
  return anchor;
}
