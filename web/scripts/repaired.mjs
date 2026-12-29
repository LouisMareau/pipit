// Records that a game was repaired, as one line in repairs.txt, so that its
// light becomes "Please test again" at the next publish:
//
//   npm run repaired -- <fingerprint> [--commit <rev>] [--repairs <file>] <what was repaired>
//
// Run it once the repair is on main, and commit the line by itself. <rev> is
// the commit on main that brought the repair in (the merge, if there was one);
// without it, HEAD. --repairs writes to another file, to try it out. It only
// changes that file. Needs Node 22.18 or later.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { REPAIRED_FILE } from "../src/features/gamelist/repairs.ts";
import { buildVersion } from "../src/features/version.ts";
import { codeOf, Failure, main } from "./lib/github.mjs";
import { REPAIRS, takeOption } from "./lib/lists.mjs";

const USAGE = "Usage: npm run repaired -- <fingerprint> [--commit <rev>] [--repairs <file>] <what was repaired>";

await main(async () => {
  const args = process.argv.slice(2);
  const rev = takeOption(args, "--commit") ?? "HEAD";
  const file = takeOption(args, "--repairs");
  const [fingerprint = "", ...words] = args;
  const note = words.join(" ").replace(/\s+/g, " ").trim();
  if (!note || words.some((word) => word.startsWith("--"))) throw new Failure(USAGE);
  if (!REPAIRED_FILE.test(fingerprint)) {
    throw new Failure('The first word must be the "File fingerprint" of the report: 12 digits and small letters from a to f.');
  }

  const line = `${fingerprint}  ${versionOf(rev)}  ${note}`;
  // npm runs this in web/; a file given is named from where the command was typed.
  const path = file === undefined ? REPAIRS : resolve(process.env.INIT_CWD ?? ".", file);
  try {
    const before = existsSync(path) ? readFileSync(path, "utf8") : "";
    writeFileSync(path, `${before}${before === "" || before.endsWith("\n") ? "" : "\n"}${line}\n`);
  } catch (error) {
    throw new Failure(`Cannot write the repair (${codeOf(error)}).`);
  }
  console.log(`Added to ${path}:\n${line}`);
});

/** What a clean build of the commit is called; its release is the one it had then. */
function versionOf(rev) {
  const git = (...args) => execFileSync("git", args, { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
  try {
    const hash = git("rev-parse", "--verify", "--end-of-options", `${rev}^{commit}`);
    const time = Number(git("log", "-1", "--no-show-signature", "--format=%ct", hash)) * 1000;
    const { version } = JSON.parse(git("show", `${hash}:web/package.json`));
    return buildVersion(version, { hash, time, dirty: false }, time);
  } catch {
    throw new Failure(`"${rev}" is not a commit of Pipit in this repository.`);
  }
}
