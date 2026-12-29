// What the running PlayStation program asked of the BIOS that Pipit does not know,
// to read and to copy into a report. Opened from the player menu.

import { icon } from "./icons";

export class RequestLog {
  readonly element: HTMLDivElement;
  onCopy: (text: string) => void = () => {};
  onClose: () => void = () => {};
  private text = "";

  constructor() {
    this.element = document.createElement("div");
    this.element.className = "modal-backdrop hidden";
    this.element.innerHTML = `
      <div class="modal request-log" role="dialog" aria-modal="true" aria-labelledby="request-log-title">
        <header class="modal-header">
          <h2 id="request-log-title">Unknown BIOS requests</h2>
          <button class="btn btn-icon" data-action="close" aria-label="Close">${icon("close")}</button>
        </header>
        <p class="muted small"></p>
        <pre tabindex="0"></pre>
        <footer class="modal-footer">
          <button class="btn" data-action="copy">Copy</button>
          <button class="btn btn-primary" data-action="close">Done</button>
        </footer>
      </div>`;
    this.element.addEventListener("click", (e) => {
      const target = e.target as HTMLElement;
      const action = target === this.element ? "close" : target.closest<HTMLElement>("[data-action]")?.dataset["action"];
      if (action === "close") this.close();
      else if (action === "copy") this.onCopy(this.text);
    });
    document.addEventListener("keydown", (e) => {
      if (e.code === "Escape") this.close();
    });
  }

  /** Shows the log; `text` is empty when the program asked for nothing unknown. */
  open(program: string, text: string) {
    this.text = `Program: ${program}\n${text}`;
    const list = this.element.querySelector("pre")!;
    list.textContent = text;
    list.classList.toggle("hidden", !text);
    this.element.querySelector("[data-action=copy]")!.classList.toggle("hidden", !text);
    this.element.querySelector("p")!.textContent = text
      ? "What this program asked for that Pipit does not know yet, since it started. Copy it into a report when a program goes wrong."
      : "Nothing so far: Pipit knew everything this program asked for since it started.";
    this.element.classList.remove("hidden");
    this.element.querySelector<HTMLElement>(".btn-primary")!.focus();
  }

  close() {
    if (this.element.classList.contains("hidden")) return;
    this.element.classList.add("hidden");
    this.onClose();
  }
}
