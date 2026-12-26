// How a build of Pipit is named, and which of two builds is the later one:
// `<base>+<stamp>.<source>`, for example `0.1.0+20261226075436.49136f3`. No
// DOM, no network and no build-time constant, so vite.config.ts (which stamps
// the build), the app, the list pages and Node share it. The reasons are in
// docs/research/game-entries.md.

/** The commit a build is made from. */
export interface Commit {
  hash: string;
  /** Its committer time, in milliseconds. */
  time: number;
  /** Whether the source folder holds changes that are not in the commit. */
  dirty: boolean;
}

export interface Version {
  /** The release, as three numbers. */
  base: [number, number, number];
  /** UTC, `YYYYMMDDhhmmss`: when the commit was made, or when the build was if there is no clean commit. */
  stamp: string;
  /** Seven characters of the commit, with `-dirty` after them for uncommitted changes; `local` without git. */
  source: string;
}

const PATTERN = /^(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})\+(\d{14})\.([0-9a-f]{7}(?:-dirty)?|local)$/;

/**
 * The version of a build of release `base` made at `now` (milliseconds) from
 * `commit`, null without git. A clean commit always gives the same version.
 */
export function buildVersion(base: string, commit: Commit | null, now: number): string {
  const stamp = stampOf(commit && !commit.dirty ? commit.time : now);
  const source = commit ? `${commit.hash.slice(0, 7)}${commit.dirty ? "-dirty" : ""}` : "local";
  const version = `${base}+${stamp}.${source}`;
  if (!parseVersion(version)) throw new Error(`"${version}" is not a Pipit version: is "${base}" three numbers?`);
  return version;
}

/** The parts of a version; null for any other text. */
export function parseVersion(text: string): Version | null {
  const match = PATTERN.exec(text);
  if (!match) return null;
  const [, major, minor, patch, stamp, source] = match as unknown as [string, string, string, string, string, string];
  return isTime(stamp) ? { base: [Number(major), Number(minor), Number(patch)], stamp, source } : null;
}

/**
 * Below 0 when `a` is the earlier build, above 0 when it is the later one, 0
 * when neither is; "unknown" when either is not a version. The release counts
 * first, then the stamp (which semantic versioning would ignore).
 */
export function compareVersions(a: string, b: string): number | "unknown" {
  const [x, y] = [parseVersion(a), parseVersion(b)];
  if (!x || !y) return "unknown";
  for (const i of [0, 1, 2] as const) {
    if (x.base[i] !== y.base[i]) return x.base[i] - y.base[i];
  }
  return Number(x.stamp) - Number(y.stamp);
}

function stampOf(time: number): string {
  return new Date(time).toISOString().replace(/\D/g, "").slice(0, 14);
}

/** Whether a stamp is a real date and time, so a made-up one (all nines) never counts as the latest build. */
function isTime(stamp: string): boolean {
  const time = Date.parse(stamp.replace(/^(....)(..)(..)(..)(..)(..)$/, "$1-$2-$3T$4:$5:$6Z"));
  return !Number.isNaN(time) && stampOf(time) === stamp;
}
