// What Pipit remembers about one run of a game, for a problem report: the requests
// it could not answer and how the run ended (docs/research/game-problem-report.md).
// Numbers and a place in Pipit's own source only: nothing here may come from the
// game's file, its memory or a save.

/** One kind of request; the codes are listed in `crates/common/src/unanswered.rs`. */
export interface UnansweredRequest {
  kind: number;
  /** Which processor asked, on a console with several. */
  unit: number;
  number: number;
  count: number;
}

export interface Unanswered {
  requests: UnansweredRequest[];
  /** Requests that came once the core's list was full. */
  more: number;
}

/**
 * How a run ended early. A crash's `at` is a line of Pipit's source, such as
 * "crates/gba/src/dma.rs:120"; "outside" is code that is not Pipit's own, and
 * null means the crash did not say (as when memory runs out).
 */
export type Stop = { how: "crashed"; at: string | null } | { how: "froze" };

export interface Run extends Unanswered {
  /** Null while the game runs, and after it was left in the ordinary way. */
  stop: Stop | null;
  /** The Pipit version that ran it. */
  version: string;
  /** Played together with others. */
  linked: boolean;
}

/** Words before the first request, and words per request, in the core's list. */
const HEAD = 2;
const ENTRY = 3;

/** Reads the core's list from its words in WebAssembly memory. */
export function readUnanswered(words: ArrayLike<number>): Unanswered {
  const used = Math.min(words[0] ?? 0, Math.max(0, Math.floor((words.length - HEAD) / ENTRY)));
  const requests = Array.from({ length: used }, (_, i) => {
    const at = HEAD + i * ENTRY;
    return { kind: words[at]! & 0xff, unit: (words[at]! >>> 8) & 0xff, number: words[at + 1]!, count: words[at + 2]! };
  });
  return { requests, more: words[1] ?? 0 };
}

/**
 * Where a panic happened, as a report may say it. Only a file of Pipit's own
 * source is named: a library's path holds the folders of the machine that built it.
 */
export function sourcePlace(file: string, line: number): string {
  const place = `${file.replaceAll("\\", "/")}:${line}`;
  return isSourcePlace(place) ? place : "outside";
}

/** Whether `text` is a line of Pipit's own source, such as "crates/gba/src/dma.rs:120", and nothing more. */
export function isSourcePlace(text: string): boolean {
  return text.length <= 100 && /^crates\/[a-z0-9_-]+\/src\/([a-z0-9_]+\/)*[a-z0-9_]+\.rs:\d+$/.test(text);
}
