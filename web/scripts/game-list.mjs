// Writes the published game lists (gbc.json, gba.json and nds.json) into a
// folder, from a file of made-up issues or from GitHub's:
//
//   npm run list -- tests/fixtures/issues.json ../build/list
//   npm run list -- --github <folder>
//
// The second only reads; what it needs is in lib/github.mjs. Everything is
// read before anything is written, so a failed read leaves the lists that are
// there alone. Needs Node 22.18 or later.
import { Failure, main } from "./lib/github.mjs";
import { GITHUB, readLists, writeLists } from "./lib/lists.mjs";

await main(async () => {
  const [source, folder, ...rest] = process.argv.slice(2);
  if (!source || !folder || rest.length > 0 || (source.startsWith("--") && source !== GITHUB)) {
    throw new Failure("Usage: npm run list -- <issues.json> <folder>, or npm run list -- --github <folder>");
  }
  writeLists(await readLists(source), folder);
});
