// Builds the app and serves it on this computer with made-up game lists, in
// which the given files have a light each, to see the lights on the library's
// cards:
//
//   npm run preview-lights -- [--repairs <file>] <game file> [<game file> ...]
//
// The games in the record of repairs show "Please test again": the one given,
// or the repository's repairs.txt. The files are only read. Needs Node 22.18 or later.
import { execSync, spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { basename, resolve } from "node:path";
import { LIST_FOLDER } from "../src/features/gamelist/address.ts";
import { CONSOLES } from "../src/features/gamelist/entry.ts";
import { buildLists } from "../src/features/gamelist/list.ts";
import { fileFingerprint } from "../src/features/gamelist/identity.ts";
import { indexList, lightOf } from "../src/features/gamelist/lookup.ts";
import { readList } from "../src/features/gamelist/page.ts";
import { LIGHTS } from "../src/features/gamelist/rules.ts";
import { codeOf, Failure, main } from "./lib/github.mjs";
import { readRepairs, takeOption, writeLists } from "./lib/lists.mjs";
import { libraryEntry, MADE_UP_LIGHTS, madeUpIssues } from "./lib/made-up.mjs";

await main(async () => {
  // npm runs this in web/; the paths are from where the player typed them.
  const from = (path) => resolve(process.env.INIT_CWD ?? ".", path);
  const paths = process.argv.slice(2);
  const record = takeOption(paths, "--repairs");
  if (paths.length === 0) throw new Failure("Usage: npm run preview-lights -- [--repairs <file>] <game file> [<game file> ...]");
  const games = paths.map((path, i) => {
    const file = basename(path);
    if (!/\.(gbc?|gba|nds)$/i.test(file)) throw new Failure(`${file} is not a .gb, .gbc, .gba or .nds file.`);
    try {
      const bytes = readFileSync(from(path));
      return { file, entry: libraryEntry(file, bytes), light: MADE_UP_LIGHTS[i % MADE_UP_LIGHTS.length] };
    } catch (error) {
      throw new Failure(`Cannot read ${file} (${codeOf(error)}).`);
    }
  });
  const { lists } = buildLists(madeUpIssues(games), readRepairs(record && from(record)));

  execSync("npm run build", { stdio: "inherit" });
  writeLists(lists, `../build/web/${LIST_FOLDER}`, { replace: true });

  // Looked up as the app does, so this says what the cards will show.
  const indexes = Object.fromEntries(CONSOLES.map((console) => [console, indexList(console, readList(console, lists[console]))]));
  console.log("\nAdd these files to the library at the address below:");
  for (const { file, entry } of games) {
    const game = lightOf(indexes, entry);
    console.log(`  ${file} (file fingerprint ${fileFingerprint(entry.id)}): ${game ? LIGHTS[game.light].name : "no light, as the list cannot hold its name and number"}`);
  }
  process.exitCode = spawnSync(process.execPath, ["node_modules/vite/bin/vite.js", "preview"], { stdio: "inherit" }).status ?? 0;
});
