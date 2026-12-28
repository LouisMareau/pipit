// The problem report a player may add after "No" or "Crashed": what Pipit
// noted about one run of a game, as text. No DOM and no network. The wording,
// the order and the reasons are in docs/research/game-problem-report.md.
//
// It is built from numbers, the words below and a checked place in Pipit's own
// source, so nothing of the game, its file, a save or a BIOS can be in it.

import { CAPS } from "./entry";
import { isSourcePlace, type Run, type Stop, type UnansweredRequest } from "./run";

interface Kind {
  name: string;
  /** Lower ones tell more, come first and are cut last. */
  rank: number;
  /** The number says nothing (it is always 0), so it is not shown. */
  bare?: true;
}

/** The codes of `crates/common/src/unanswered.rs`. A new console adds its own here. */
const KINDS: Readonly<Record<number, Kind>> = {
  5: { name: "cartridge", rank: 0 },
  1: { name: "bios-call", rank: 1 },
  2: { name: "undefined-arm", rank: 2, bare: true },
  3: { name: "undefined-thumb", rank: 2, bare: true },
  4: { name: "illegal-instruction", rank: 2, bare: true },
  8: { name: "card-command", rank: 3 },
  7: { name: "save-command", rank: 4 },
  10: { name: "3d-command", rank: 5 },
  9: { name: "firmware-command", rank: 6 },
  6: { name: "register", rank: 7 },
  11: { name: "microphone", rank: 8 },
};

/** The processors of a console that has several, by the record's unit. */
const UNITS: Readonly<Record<string, readonly string[]>> = { nds: ["ARM9", "ARM7"] };

const FIRST_LINE = "Pipit report 1";

/** The lines before the first request: these are never cut. */
const HEAD_LINES = 4;

/**
 * The report on `run`, for any console, also one the game list does not know;
 * null when no run of the game was kept. Never longer than an entry may hold.
 */
export function problemReport(console: string, run: Run | null): string {
  if (!run) return `${FIRST_LINE}\nNo record: the game has not been played since Pipit started keeping one.`;
  const lines = [
    FIRST_LINE,
    `Stopped: ${stopWords(run.stop)}`,
    `Played: ${run.linked ? "linked" : "alone"}`,
    `Unanswered requests: ${run.requests.length || "none"}`,
    ...[...run.requests].sort(mostUsefulFirst).map((request) => requestLine(console, request)),
  ];
  if (run.more > 0) lines.push(`(${whole(run.more)} more did not fit the record)`);
  return fitReport(lines.join("\n"), (text) => text.length <= CAPS.report);
}

/**
 * `report`, without as many of its last requests as it takes to satisfy
 * `fits`, and saying how many are missing. Empty when even its first lines do
 * not fit, which no report written here comes near.
 */
export function fitReport(report: string, fits: (report: string) => boolean): string {
  if (!report || fits(report)) return report;
  const lines = report.split("\n");
  const head = lines.slice(0, HEAD_LINES);
  const requests: string[] = [];
  const notes: string[] = [];
  // It may have been cut before, to another limit.
  let missing = 0;
  for (const line of lines.slice(HEAD_LINES)) {
    const cut = /^\((\d+) lines? left out to fit the address\)$/.exec(line);
    if (cut) missing += Number(cut[1]);
    else if (/^\(\d+ more did not fit the record\)$/.test(line)) notes.push(line);
    else requests.push(line);
  }
  while (requests.length > 0) {
    requests.pop();
    missing++;
    const leftOut = `(${missing} ${missing === 1 ? "line" : "lines"} left out to fit the address)`;
    const shorter = [...head, ...requests, ...notes, leftOut].join("\n");
    if (fits(shorter)) return shorter;
  }
  return "";
}

function stopWords(stop: Stop | null): string {
  if (!stop) return "no, Pipit kept running";
  if (stop.how === "froze") return "Pipit stopped answering";
  if (stop.at === null) return "Pipit crashed, place unknown";
  // Checked again, as a kept run comes from the browser's storage.
  return isSourcePlace(stop.at) ? `Pipit crashed at ${stop.at}` : "Pipit crashed outside its own code";
}

function requestLine(console: string, { kind, unit, number, count }: UnansweredRequest): string {
  const known = KINDS[kind];
  const parts = [known?.name ?? `kind-${whole(kind)}`];
  if (!known?.bare) parts.push(`0x${whole(number).toString(16).toUpperCase().padStart(2, "0")}`);
  const processor = UNITS[console]?.[unit] ?? (whole(unit) > 0 ? `unit ${whole(unit)}` : "");
  if (processor) parts.push(`(${processor})`);
  parts.push(`x${whole(count)}`);
  return parts.join(" ");
}

/** Kinds without a name come last: nobody has said yet what they are worth. */
function mostUsefulFirst(a: UnansweredRequest, b: UnansweredRequest): number {
  const rank = ({ kind }: UnansweredRequest) => KINDS[kind]?.rank ?? 100;
  return rank(a) - rank(b) || b.count - a.count || a.kind - b.kind || a.number - b.number || a.unit - b.unit;
}

/** As the core holds it, a 32-bit number, whatever the browser's storage gave back. */
function whole(value: number): number {
  return value >>> 0;
}
