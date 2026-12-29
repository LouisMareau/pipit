// Games repaired since players answered about them: which repairs are recorded
// (repairs.txt at the root of the repository) and which answers still count
// after one. No DOM and no network, so the list job, the list pages and the
// app share it. The rules and their reasons are in
// docs/research/game-lights-in-app.md, contract 5.

import { compareVersions, parseVersion } from "../version";
import { FINGERPRINT_LENGTH } from "./identity";

/** For each repaired file's fingerprint, the first Pipit version that has its latest repair. */
export type Repairs = ReadonlyMap<string, string>;

export interface RepairRecord {
  repairs: Repairs;
  /** The numbers of the lines that could not be read, from 1. */
  skipped: number[];
}

export const REPAIRED_FILE = new RegExp(`^[0-9a-f]{${FINGERPRINT_LENGTH}}$`);

/**
 * The repairs in the text of repairs.txt: `<fingerprint> <Pipit version> <note>`
 * a line. A line that cannot be read never stops the others.
 */
export function parseRepairs(text: string): RepairRecord {
  const repairs = new Map<string, string>();
  const skipped: number[] = [];
  for (const [index, line] of text.split("\n").entries()) {
    // Trimming also takes off the mark some editors put at the start of a file.
    const [fingerprint = "", version = ""] = line.trim().split(/\s+/);
    if (!fingerprint || fingerprint.startsWith("#")) continue;
    if (!REPAIRED_FILE.test(fingerprint) || !isCleanVersion(version)) {
      skipped.push(index + 1);
      continue;
    }
    const other = repairs.get(fingerprint);
    if (other === undefined || hasRepair(version, other)) repairs.set(fingerprint, version);
  }
  return { repairs, skipped };
}

/**
 * Whether an answer given in `version` is about a Pipit that has the repair
 * made in `repair`. Only a clean build can be placed before or after it: one
 * with uncommitted changes, or made without git, is stamped with the time it
 * was built, whatever is in it.
 */
export function hasRepair(version: string | null, repair: string): boolean {
  if (version === null || !isCleanVersion(version)) return false;
  const order = compareVersions(version, repair);
  return order !== "unknown" && order >= 0;
}

/** Whether `text` is the version of a build of a commit, as it was committed. */
export function isCleanVersion(text: string): boolean {
  return /^[0-9a-f]{7}$/.test(parseVersion(text)?.source ?? "");
}
