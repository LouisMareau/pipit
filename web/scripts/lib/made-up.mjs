// Made-up answers about real files, to try the lights on the library's cards:
// for preview-lights.mjs and scripts/game-lights-web.mjs. Nothing is sent.
import { createHash } from "node:crypto";
import { formFields } from "../../src/features/gamelist/form.ts";
import { fileFingerprint, headerIdentity } from "../../src/features/gamelist/identity.ts";

/** The answers that give each light, one per player. */
const ANSWERS_FOR = {
  works: ["yes", "yes"],
  second: ["yes"],
  mixed: ["yes", "no"],
  problems: ["crashed"],
};

/** The lights that answers alone can give: "Please test again" also takes a repair. */
export const MADE_UP_LIGHTS = Object.keys(ANSWERS_FOR);

/** The Pipit the answers are from, unless a game says otherwise. */
export const MADE_UP_VERSION = "0.1.0+20261226075436.49136f3";

/** What the library knows of a game file: the fields of an entry that `lightOf` looks at. */
export function libraryEntry(fileName, bytes) {
  // As `systemOf` in platform/storage.ts.
  const system = /\.gbc?$/i.test(fileName) ? "gbc" : /\.nds$/i.test(fileName) ? "nds" : "gba";
  return { id: createHash("sha1").update(bytes).digest("hex"), system, header: headerIdentity(system, bytes) };
}

/** Issues as GitHub's API gives them, whose answers, from Pipit `version`, give each game its light. */
export function madeUpIssues(games) {
  const sent = games.flatMap(({ entry, light, version = MADE_UP_VERSION }) => ANSWERS_FOR[light].map((answer) => ({ entry, version, answer })));
  return sent.map(({ entry: { id, system, header }, version, answer }, i) => {
    const fields = formFields({
      schema: 1,
      console: system,
      name: header.name,
      number: header.number,
      fingerprint: fileFingerprint(id),
      version,
      answer,
      line: "A made-up answer.",
    });
    return {
      number: i + 1,
      title: "Made-up issue",
      state: "open",
      created_at: "2026-12-28T10:00:00Z",
      user: { id: 101 + i, login: `made-up-${101 + i}` },
      labels: [],
      body: fields.map(({ heading, value }) => `### ${heading}\n\n${value || "_No response_"}`).join("\n\n"),
    };
  });
}
