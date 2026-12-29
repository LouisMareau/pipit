// The public game list page (games/index.html): what players answered about
// each console's games. A page of its own, so reading it starts no emulator and
// installs no service worker: import nothing from platform/ or the app here.
//
// Names, numbers, fingerprints, versions and lines are what strangers sent.
// They only ever go in through `element`, as text: never as HTML, in an
// attribute or in a link. The design is in docs/research/game-list-pages.md.

import { listAddress } from "../../features/gamelist/address";
import { ANSWERS, CONSOLES, type ListedSystem } from "../../features/gamelist/entry";
import { ANSWER_WORDS, CONSOLE_WORDS } from "../../features/gamelist/form";
import type { ListedAnswer } from "../../features/gamelist/list";
import { readList, searchGames, type PageGame, type PageList } from "../../features/gamelist/page";
import { hasRepair } from "../../features/gamelist/repairs";
import { LIGHTS, type GameRepair } from "../../features/gamelist/rules";
import "./styles.css";

/** What came of asking for a list: "unreachable" is no answer or a refusal, "unreadable" an answer that is no list. */
type Result = PageList | "unreachable" | "unreadable";

const FAILURES = {
  unreachable: "The list could not be loaded. Check your connection and try again.",
  unreadable: "The list could not be read. Reload the page, or try again later.",
};

const consoles = byId("consoles");
const search = byId("search") as HTMLInputElement;
const status = byId("status");
const retry = byId("retry");
const list = byId("games");
const skipped = byId("skipped");

const dates = new Intl.DateTimeFormat(undefined, { dateStyle: "medium" });

/** The console shown, its list once there is one, and each game's row, kept so a search does not close it. */
let shown: ListedSystem = "gba";
let result: Result | null = null;
let rows = new Map<PageGame, HTMLElement>();
let request = new AbortController();

const tabs = CONSOLES.map((console) => {
  const tab = element("a", "tab", CONSOLE_WORDS[console]);
  tab.href = `#${console}`;
  consoles.append(tab);
  return { console, tab };
});

search.addEventListener("input", render);
retry.addEventListener("click", () => void load());
window.addEventListener("hashchange", open);
open();

/** Shows the console the address names; the app's first tab when it names none. */
function open(): void {
  const wanted = location.hash.slice(1);
  shown = CONSOLES.find((console) => console === wanted) ?? "gba";
  for (const { console, tab } of tabs) {
    if (console === shown) tab.setAttribute("aria-current", "page");
    else tab.removeAttribute("aria-current");
  }
  document.title = `Which ${CONSOLE_WORDS[shown]} games work? · Pipit`;
  void load();
}

async function load(): Promise<void> {
  request.abort();
  const { signal } = (request = new AbortController());
  result = null;
  rows = new Map();
  render();
  const answer = await fetchList(shown, signal);
  // The visitor may have gone to another console meanwhile.
  if (signal.aborted) return;
  result = answer;
  if (typeof answer !== "string") rows = new Map(answer.games.map((game) => [game, gameRow(game)]));
  render();
}

async function fetchList(console: ListedSystem, signal: AbortSignal): Promise<Result> {
  let text: string;
  try {
    // "no-cache" asks the server even when the browser holds a copy, so an old list never passes for the current one.
    const response = await fetch(listAddress(import.meta.env.BASE_URL, console), { cache: "no-cache", signal });
    if (!response.ok) return "unreachable";
    text = await response.text();
  } catch {
    return "unreachable";
  }
  try {
    return readList(console, JSON.parse(text));
  } catch {
    return "unreadable";
  }
}

function render(): void {
  const failed = typeof result === "string";
  const games = result === null || typeof result === "string" ? [] : result.games;
  const found = searchGames(games, search.value);
  const left = result === null || typeof result === "string" ? 0 : result.skipped;
  status.textContent = statusText(games.length, found.length);
  retry.hidden = !failed;
  list.replaceChildren(...found.flatMap((game) => rows.get(game) ?? []));
  skipped.hidden = left === 0;
  skipped.textContent = left === 1 ? "1 entry could not be shown." : `${left} entries could not be shown.`;
}

function statusText(all: number, found: number): string {
  const console = CONSOLE_WORDS[shown];
  if (result === null) return "Loading the list…";
  if (typeof result === "string") return FAILURES[result];
  if (all === 0) return `No answers yet for ${console}. In Pipit, choose “Does this game work?” on a game to add the first.`;
  if (found === 0) return `No game matches your search in ${console}.`;
  const total = all === 1 ? "1 game" : `${all} games`;
  return found === all ? total : `${found} of ${total}`;
}

function gameRow(game: PageGame): HTMLElement {
  const { name, number, fingerprint, light, counts, shared } = game;
  const file = fingerprint ? `File ${fingerprint}` : "File unknown";

  const title = element("div", "title");
  title.append(element("span", "name sent", name || "Untitled"));
  if (number) title.append(element("span", "number sent muted", number));

  const dot = element("span", "dot");
  dot.style.backgroundColor = LIGHTS[light].colour;
  const lightLine = element("div", "light");
  lightLine.append(dot, element("span", "", LIGHTS[light].name));

  // Laid out inside a block: older Safari does not lay out a summary itself.
  const closed = element("div", "closed");
  closed.append(title, lightLine, element("div", "muted", ANSWERS.map((answer) => `${ANSWER_WORDS[answer]} ${counts[answer]}`).join(" · ")));
  if (shared) closed.append(element("div", "sent muted", file));
  const summary = element("summary");
  summary.append(closed);

  const details = element("details");
  details.append(summary);
  details.addEventListener("toggle", () => details.append(...opened(game, file)), { once: true });
  const row = element("li");
  row.append(details);
  return row;
}

/** What a row shows once opened. */
function opened({ answers, counts, repair }: PageGame, file: string): HTMLElement[] {
  const answerList = element("ul", "answers");
  answerList.append(...answers.map((answer) => answerRow(answer, repair)));
  const total = ANSWERS.reduce((sum, answer) => sum + counts[answer], repair?.before ?? 0);
  const parts: HTMLElement[] = [answerList];
  if (repair) parts.unshift(element("p", "muted", repairText(repair)));
  if (total > answers.length) parts.push(element("p", "muted", `Newest ${answers.length} of ${total} answers`));
  parts.push(element("p", "sent muted", file));
  return parts;
}

function repairText({ version, before }: GameRepair): string {
  const left = before === 0 ? "" : before === 1 ? " 1 answer from before does not count." : ` ${before} answers from before do not count.`;
  return `Repaired in ${version}.${left}`;
}

function answerRow({ answer, at, version, line }: ListedAnswer, repair: GameRepair | undefined): HTMLElement {
  const about = element("div", "about muted");
  about.append(
    element("strong", "", ANSWER_WORDS[answer]),
    element("span", "", dates.format(new Date(at))),
    element("span", "sent", version ?? "version unknown"),
  );
  if (repair && !hasRepair(version, repair.version)) about.append(element("span", "", "before the repair"));
  const row = element("li");
  row.append(about);
  if (line) row.append(element("p", "line sent", line));
  return row;
}

/** An element holding `text` as plain text. Class `sent` marks what strangers wrote: it may run right to left. */
function element<K extends keyof HTMLElementTagNameMap>(tag: K, className = "", text = ""): HTMLElementTagNameMap[K] {
  const made = document.createElement(tag);
  if (className) made.className = className;
  if (text) made.textContent = text;
  if (made.classList.contains("sent")) made.dir = "auto";
  return made;
}

function byId(id: string): HTMLElement {
  const found = document.getElementById(id);
  if (!found) throw new Error(`missing #${id}`);
  return found;
}
