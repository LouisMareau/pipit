// Reading issues and writing the game lists, for game-list.mjs and
// site-list.mjs. Entry text goes into the JSON files and nowhere else: the log
// holds counts and issue numbers.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { CONSOLES } from "../../src/features/gamelist/entry.ts";
import { DROP_REASONS } from "../../src/features/gamelist/issue.ts";
import { buildLists } from "../../src/features/gamelist/list.ts";
import { parseRepairs } from "../../src/features/gamelist/repairs.ts";
import { codeOf, Failure, parseJson, readPages } from "./github.mjs";

/** The source that means GitHub, instead of a file. */
export const GITHUB = "--github";

/** The record of repaired games, at the root of the repository. */
export const REPAIRS = fileURLToPath(new URL("../../../repairs.txt", import.meta.url));

/** Takes `name` and the word after it out of `args`, and gives that word; undefined when `name` is not there. */
export function takeOption(args, name) {
  const at = args.indexOf(name);
  if (at < 0) return undefined;
  const [, value] = args.splice(at, 2);
  if (!value) throw new Failure(`${name} needs a value after it.`);
  return value;
}

/** The repairs in the file at `path`; without one, in the repository's own, which may be missing. */
export function readRepairs(path) {
  let text = "";
  try {
    text = readFileSync(path ?? REPAIRS, "utf8");
  } catch (error) {
    // Any other failure stops the job: without its repairs, a list would bring old lights back.
    if (path !== undefined || error.code !== "ENOENT") throw new Failure(`Cannot read the file of repairs (${codeOf(error)}).`);
  }
  const { repairs, skipped } = parseRepairs(text);
  console.log(`Repaired games: ${repairs.size}`);
  if (skipped.length) console.log(`Repairs left out, broken: line ${skipped.join(", ")}`);
  return repairs;
}

/**
 * The lists from `source`: GITHUB, or the path of a JSON file of issues.
 * `repairs` is the path of another record than the repository's. Throws unless
 * all of it was read.
 */
export async function readLists(source, repairs) {
  const issues = source === GITHUB ? await fetchIssues() : issuesInFile(source);
  const result = buildLists(issues, readRepairs(repairs));
  console.log(`Issues read: ${issues.length}`);
  for (const system of CONSOLES) console.log(`${system}.json: games ${result.lists[system].games.length}`);
  for (const reason of DROP_REASONS) {
    const numbers = result.dropped[reason];
    const which = numbers.length ? ` (${numbers.map((number) => `#${number ?? "?"}`).join(", ")})` : "";
    console.log(`Left out, ${reason}: ${numbers.length}${which}`);
  }
  return result.lists;
}

/** Makes `folder` hold the lists. `replace` removes it first, for a folder that is only theirs. */
export function writeLists(lists, folder, { replace = false } = {}) {
  const files = CONSOLES.map((system) => [join(folder, `${system}.json`), `${JSON.stringify(lists[system])}\n`]);
  try {
    if (replace) rmSync(folder, { recursive: true, force: true });
    mkdirSync(folder, { recursive: true });
    for (const [path, text] of files) writeFileSync(path, text);
  } catch (error) {
    throw new Failure(`Cannot write the lists (${codeOf(error)}). They may be incomplete.`);
  }
}

/** Every issue of the repository, open or closed. */
async function fetchIssues() {
  const issues = await readPages("issues?state=all&sort=created&direction=asc&per_page=100", (page) => page);
  if (!issues) console.log("Issues are switched off in this repository: the lists are empty.");
  return issues ?? [];
}

function issuesInFile(path) {
  let text;
  try {
    text = readFileSync(path, "utf8");
  } catch (error) {
    throw new Failure(`Cannot read the file of issues (${codeOf(error)}).`);
  }
  const issues = parseJson(text);
  if (!Array.isArray(issues)) throw new Failure("The file is not a JSON list of issues.");
  return issues;
}
