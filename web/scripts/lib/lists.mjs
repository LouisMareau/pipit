// Reading issues and writing the game lists, for game-list.mjs and
// site-list.mjs. Entry text goes into the JSON files and nowhere else: the log
// holds counts and issue numbers.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { CONSOLES } from "../../src/features/gamelist/entry.ts";
import { DROP_REASONS } from "../../src/features/gamelist/issue.ts";
import { buildLists } from "../../src/features/gamelist/list.ts";
import { codeOf, Failure, parseJson, readPages } from "./github.mjs";

/** The source that means GitHub, instead of a file. */
export const GITHUB = "--github";

/** The lists from `source`: GITHUB, or the path of a JSON file of issues. Throws unless all of it was read. */
export async function readLists(source) {
  const issues = source === GITHUB ? await fetchIssues() : issuesInFile(source);
  const result = buildLists(issues);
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
