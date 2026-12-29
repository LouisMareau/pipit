// Joins the app and the game lists into the site that is published: takes the
// folder of a built app and puts fresh lists in its `list` folder. Every
// publish does this (.github/workflows/deploy.yml), whether a new app or a new
// entry started it, so neither wipes the other.
//
//   npm run site-list -- --github ../build/web
//   npm run site-list -- tests/fixtures/issues.json ../build/web
//
// `--repairs <file>` takes another record of repaired games than the
// repository's repairs.txt. A folder without a built app, or issues that
// cannot all be read, fail and leave the folder as it was. Needs Node 22.18 or
// later.
import { existsSync } from "node:fs";
import { join } from "node:path";
import { LIST_FOLDER } from "../src/features/gamelist/address.ts";
import { Failure, main } from "./lib/github.mjs";
import { GITHUB, readLists, takeOption, writeLists } from "./lib/lists.mjs";

await main(async () => {
  const args = process.argv.slice(2);
  const repairs = takeOption(args, "--repairs");
  const [source, site, ...rest] = args;
  if (!source || !site || rest.length > 0 || (source.startsWith("--") && source !== GITHUB)) {
    throw new Failure("Usage: npm run site-list -- <issues.json> <site>, or npm run site-list -- --github <site>");
  }
  // Publishing replaces the whole site: without this, a list alone would take the app's place.
  if (!existsSync(join(site, "index.html"))) throw new Failure("There is no built app in that folder: no index.html.");
  writeLists(await readLists(source, repairs), join(site, LIST_FOLDER), { replace: true });
});
