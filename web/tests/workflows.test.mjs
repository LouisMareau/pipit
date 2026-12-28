// What the workflows in .github/workflows/ must hold to: no stranger's text in
// them, and in the one that publishes, the fewest permissions and actions
// named by their commit. Reads them as text, since no YAML reader is at hand;
// whether GitHub accepts them shows only once they are pushed. Run with `npm test`.

import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

const folder = new URL("../../.github/workflows/", import.meta.url);
/** A workflow's lines without comments. */
const read = (file) => readFileSync(new URL(file, folder), "utf8").replace(/(^|\s)#.*$/gm, "");
const workflows = readdirSync(folder).filter((file) => /\.ya?ml$/.test(file));

// An issue's title, text, labels and account, and a branch's name, are typed
// by strangers. GitHub pastes `${{ }}` into a script before it runs, so all of
// the event is refused but the repository's name.
const UNSAFE = [
  /github\s*\.\s*event(?!_name\b)(?!\.repository\.name\b)/i,
  /github\s*\[/i,
  /\(\s*github\s*[,)]/i,
  /github\s*\.\s*(?:head_ref|actor|triggering_actor)\b/i,
  /GITHUB_(?:EVENT_PATH|HEAD_REF|ACTOR|TRIGGERING_ACTOR)/,
];
const unsafe = (text) => UNSAFE.some((pattern) => pattern.test(text));

/** The commands of every `run:`, those over several lines included. */
function commands(text) {
  const found = [];
  let inside = -1;
  for (const line of text.split("\n")) {
    const indent = line.search(/\S/);
    if (inside >= 0 && (indent < 0 || indent > inside)) {
      found[found.length - 1] += `\n${line}`;
      continue;
    }
    const start = /^(\s*(?:- )?)run:(.*)$/.exec(line);
    inside = start ? start[1].length : -1;
    if (start) found.push(start[2]);
  }
  return found;
}

test("no workflow uses what strangers type, nor puts an expression into a command", () => {
  assert.ok(workflows.includes("deploy.yml"));
  for (const file of workflows) {
    const text = read(file);
    assert.ok(!unsafe(text), file);
    assert.ok(commands(text).length > 0, file);
    for (const command of commands(text)) assert.ok(!command.includes("${{"), `${file}: ${command}`);
  }
});

test("the check above catches each way in", () => {
  for (const bad of [
    "${{ github.event.issue.title }}",
    "${{ GitHub.Event.Issue.body }}",
    "${{ github.event.label.name == 'x' }}",
    "${{ github.event.comment.body }}",
    "${{ github.event.sender.login }}",
    "${{ github.event['issue'].title }}",
    "${{ github['event'].issue.title }}",
    "${{ toJSON(github.event) }}",
    "${{ toJSON(github) }}",
    "${{ github.actor }}",
    'cat "$GITHUB_EVENT_PATH"',
  ]) assert.ok(unsafe(bad), bad);
  for (const good of ["${{ github.event_name == 'issues' }}", "/${{ github.event.repository.name }}/", "${{ github.token }}"]) {
    assert.ok(!unsafe(good), good);
  }
  const steps = "steps:\n  - run: one ${{ a }}\n    env:\n      B: ${{ b }}\n  - name: x\n    run: |\n      two\n\n      three\n  - uses: y";
  assert.deepEqual(commands(steps).map((command) => command.split(/\s+/).join(" ").trim()), ["one ${{ a }}", "| two three"]);
});

const deploy = read("deploy.yml");
/** Each job's text, by its name. */
const jobs = Object.fromEntries(
  deploy
    .slice(deploy.indexOf("\njobs:\n") + 7)
    .split(/^(?= {2}\S)/m)
    .filter((part) => part.trim())
    .map((part) => [part.match(/^ {2}([\w-]+):/)[1], part]),
);
/** The `key: value` lines under `heading` in a job, as an object. */
function block(job, heading) {
  const lines = new RegExp(`^ {4}${heading}:\\n((?: {6}.*\\n)+)`, "m").exec(jobs[job])?.[1] ?? "";
  return Object.fromEntries(lines.trim().split("\n").map((line) => line.trim().split(/: +/)));
}

test("each job that publishes has only the permissions it needs", () => {
  assert.match(deploy, /^permissions: \{\}$/m);
  assert.deepEqual(Object.keys(jobs), ["check", "build", "publish"]);
  assert.deepEqual(block("check", "permissions"), { contents: "read", actions: "read" });
  assert.deepEqual(block("build", "permissions"), { contents: "read" });
  assert.deepEqual(block("publish", "permissions"), { contents: "read", issues: "read", actions: "read", pages: "write", "id-token": "write" });
});

test("every event that changes the list starts it, and one publish never cuts off another", () => {
  assert.match(deploy, /^ {2}issues:\n {4}types: \[opened, edited, deleted, transferred, labeled, unlabeled\]$/m);
  assert.match(deploy, /^ {2}push:\n {4}branches: \[main\]$/m);
  assert.match(deploy, /^ {2}workflow_dispatch:$/m);
  // None for the whole workflow: an entry would then cut off an app's build.
  assert.doesNotMatch(deploy, /^concurrency:/m);
  assert.deepEqual(block("publish", "concurrency"), { group: "pages", "cancel-in-progress": "false" });
  assert.deepEqual(block("build", "concurrency"), { group: "pages-build", "cancel-in-progress": "${{ github.event_name != 'issues' }}" });
  assert.equal(deploy.match(/actions\/deploy-pages@/g).length, 1);
});

test("every action that has a hand in publishing is named by its commit", () => {
  const actions = [...deploy.matchAll(/uses: *(\S+)/g)].map(([, action]) => action);
  assert.ok(actions.length > 0);
  for (const action of actions) assert.match(action, /^[\w-]+\/[\w-]+@[0-9a-f]{40}$/);
});
