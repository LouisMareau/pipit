// Finds the newest app build that .github/workflows/deploy.yml kept, so a new
// entry can be published without building the app again. Writes the number of
// the run that holds it as `run_id` to GITHUB_OUTPUT, empty when there is none:
//
//   node scripts/kept-build.mjs             none is fine
//   node scripts/kept-build.mjs --required  none is a failure
//
// Only reads from GitHub; what it needs is in lib/github.mjs.
import { appendFileSync } from "node:fs";
import { Failure, main, readPages } from "./lib/github.mjs";

/** The artifact's name and the branch it is built from, as in deploy.yml. */
const NAME = "pipit-app";
const BRANCH = "main";

await main(async () => {
  const args = process.argv.slice(2);
  const required = args[0] === "--required";
  if (args.length > (required ? 1 : 0)) throw new Failure("Usage: node scripts/kept-build.mjs [--required]");
  const { GITHUB_OUTPUT: output } = process.env;
  if (!output) throw new Failure("GITHUB_OUTPUT is not set.");

  const artifacts = (await readPages(`actions/artifacts?name=${NAME}&per_page=100`, (page) => page?.artifacts)) ?? [];
  // GitHub does not document their order.
  const newest = artifacts.filter(isOurs).reduce((a, b) => (a && madeAt(a) >= madeAt(b) ? a : b), null);
  if (!newest && required) throw new Failure("No app build is kept. Run this workflow by hand to build one.");
  const run = newest ? String(newest.workflow_run.id) : "";
  appendFileSync(output, `run_id=${run}\n`);
  console.log(run ? `Newest kept app build: run ${run}` : "No app build is kept.");
});

/** A pull request from a fork can upload an artifact of this name too, even from its own `main`: it must never be published. */
function isOurs(artifact) {
  const { name, expired, workflow_run: run } = artifact ?? {};
  return (
    name === NAME &&
    expired === false &&
    run?.head_branch === BRANCH &&
    Number.isSafeInteger(run.id) &&
    Number.isSafeInteger(run.repository_id) &&
    run.head_repository_id === run.repository_id &&
    !Number.isNaN(madeAt(artifact))
  );
}

function madeAt({ created_at: at }) {
  return Date.parse(at);
}
