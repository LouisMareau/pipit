// The lights of the library's games: getting and keeping the published lists
// (src/features/gamelist/keep.ts) and finding a game in them (lookup.ts), on
// made-up lists. Run with `npm test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { listSite, PUBLISHED_SITE } from "../src/features/gamelist/address.ts";
import { CONSOLES } from "../src/features/gamelist/entry.ts";
import { ASK_AGAIN_MS, ListKeeper } from "../src/features/gamelist/keep.ts";
import { indexList, lightOf } from "../src/features/gamelist/lookup.ts";
import { readList } from "../src/features/gamelist/page.ts";
import { LIGHTS } from "../src/features/gamelist/rules.ts";

const SITE = "https://pipit.example/";

/** A file's SHA-1 that starts with `start`. */
const sha1 = (start) => start.padEnd(40, "0");

const ORIGINAL = "20a1c5e80b97";
const HACK = "77d0c5e80b97";

const game = (more = {}) => ({
  name: "MADEUP RACER",
  number: "ZZTE",
  fingerprint: ORIGINAL,
  light: "works",
  counts: { yes: 2, no: 0, crashed: 0 },
  answers: [],
  ...more,
});

const file = (console, games) => ({ schema: 1, console, games });

/** A game in the library. */
const owned = ({ fingerprint = ORIGINAL, name = "MADEUP RACER", number = "ZZTE", ...more } = {}) => ({
  id: sha1(fingerprint),
  system: "gba",
  header: { rev: 1, name, number },
  ...more,
});

const indexed = (console, games) => ({ [console]: indexList(console, readList(console, file(console, games))) });

test("a game on the list has its light, whichever it is", () => {
  for (const light of Object.keys(LIGHTS)) {
    assert.equal(lightOf(indexed("gba", [game({ light })]), owned())?.light, light);
  }
});

test("each console's games are looked up in its own list", () => {
  for (const console of CONSOLES) {
    const lists = indexed(console, [game()]);
    for (const system of CONSOLES) {
      assert.equal(lightOf(lists, owned({ system }))?.light, system === console ? "works" : undefined, `${system} in ${console}`);
    }
  }
});

test("a game from before consoles were noted is an Advance game", () => {
  const { system: _, ...old } = owned();
  assert.equal(lightOf(indexed("gba", [game()]), old)?.light, "works");
});

test("anything but the same name, number and file is no match", () => {
  const lists = indexed("gba", [game()]);
  for (const other of [{ name: "MADEUP RACER 2" }, { name: "madeup racer" }, { name: "" }, { number: "ZZTP" }, { number: "" }, { fingerprint: HACK }]) {
    assert.equal(lightOf(lists, owned(other)), null, JSON.stringify(other));
  }
});

test("without a list there is no light", () => {
  assert.equal(lightOf({}, owned()), null);
  assert.equal(lightOf(indexed("gba", []), owned()), null);
});

test("a ROM hack and its original each have their own line", () => {
  const both = indexed("gba", [game(), game({ fingerprint: HACK, light: "problems" })]);
  assert.equal(lightOf(both, owned())?.light, "works");
  assert.equal(lightOf(both, owned({ fingerprint: HACK }))?.light, "problems");
  // With only one of them listed, the other has no light.
  assert.equal(lightOf(indexed("gba", [game()]), owned({ fingerprint: HACK })), null);
  assert.equal(lightOf(indexed("gba", [game({ fingerprint: HACK })]), owned()), null);
});

test("a line without a fingerprint matches no game", () => {
  assert.equal(lightOf(indexed("gba", [game({ fingerprint: "" })]), owned()), null);
});

test("PlayStation programs and games that cannot be told apart have no light", () => {
  const lists = indexed("gba", [game()]);
  assert.equal(lightOf(lists, owned({ system: "ps1" })), null);
  assert.equal(lightOf(lists, owned({ header: undefined })), null);
  assert.equal(lightOf(lists, owned({ name: "", number: "" })), null);
});

test("a plain Game Boy game and two homebrew DS games match only their own lines", () => {
  const gameBoy = { name: "TEST QUEST", number: "H-3C" };
  assert.equal(lightOf(indexed("gbc", [game(gameBoy)]), owned({ ...gameBoy, system: "gbc" }))?.light, "works");

  const homebrew = { name: "HOMEBREW", number: "" };
  const lists = indexed("nds", [game({ ...homebrew, light: "second" }), game({ ...homebrew, fingerprint: HACK, light: "mixed" })]);
  assert.equal(lightOf(lists, owned({ ...homebrew, system: "nds" }))?.light, "second");
  assert.equal(lightOf(lists, owned({ ...homebrew, system: "nds", fingerprint: HACK }))?.light, "mixed");
  assert.equal(lightOf(lists, owned({ ...homebrew, system: "nds", fingerprint: "000000000001" })), null);
});

const offline = async () => {
  throw new TypeError("Failed to fetch");
};
const answering = (body, ok = true) => async () => ({ ok, text: async () => body });
/** A site with a list for every console, `games` on the Advance's. */
const publishing = (games) => async (url) => {
  const console = CONSOLES.find((c) => url.endsWith(`/${c}.json`));
  return { ok: true, text: async () => JSON.stringify(file(console, console === "gba" ? games : [])) };
};

/** A keeper over `copies` (a Map), with what it asked for and the light it gave the Advance game each time. */
function keeper({ fetch = offline, copies = new Map(), site = SITE, ...more } = {}) {
  const seen = { copies, requests: [], lights: [], time: 0 };
  seen.keeper = new ListKeeper(
    {
      site,
      fetch: (url, init) => {
        seen.requests.push([url, init]);
        return fetch(url);
      },
      read: async (console) => copies.get(console) ?? null,
      write: async (console, text) => void copies.set(console, text),
      now: () => seen.time,
      ...more,
    },
    (lists) => seen.lights.push(lightOf(lists, owned())?.light ?? null),
  );
  return seen;
}

const kept = (light) => new Map([["gba", JSON.stringify(file("gba", [game({ light })]))]]);

test("what is downloaded shows and is kept as it came", async () => {
  const run = keeper({ fetch: publishing([game()]) });
  await run.keeper.start();
  assert.equal(run.lights.at(-1), "works");
  assert.deepEqual([...run.copies.keys()].sort(), [...CONSOLES].sort());
  assert.equal(run.copies.get("gba"), JSON.stringify(file("gba", [game()])));
});

test("the kept copy shows before the download, which then replaces it", async () => {
  let release;
  const waiting = new Promise((resolve) => (release = resolve));
  const publish = publishing([game({ light: "works" })]);
  const run = keeper({ copies: kept("problems"), fetch: (url) => waiting.then(() => publish(url)) });
  const started = run.keeper.start();
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(run.lights, ["problems"]);
  release();
  await started;
  assert.equal(run.lights.at(-1), "works");
  assert.equal(run.copies.get("gba"), JSON.stringify(file("gba", [game()])));
});

test("offline, the kept copy shows; without one nothing does, and nothing fails", async () => {
  const withCopy = keeper({ copies: kept("mixed") });
  await withCopy.keeper.start();
  assert.deepEqual(withCopy.lights, ["mixed"]);

  const without = keeper();
  await without.keeper.start();
  assert.deepEqual(without.lights, []);
  assert.equal(without.copies.size, 0);
});

test("a broken download leaves the copy and the light as they were", async () => {
  const good = JSON.stringify(file("gba", [game()]));
  const broken = {
    "no connection": offline,
    "404": answering("Not found", false),
    "a refusal with a list in it": answering(good, false),
    "the app instead of a list": answering("<!doctype html><title>Pipit</title>"),
    "half a file": answering(good.slice(0, -5)),
    "nothing": answering(""),
    "another console's list": answering(JSON.stringify(file("nds", [game()]))),
    "a list from a later Pipit": answering(JSON.stringify({ ...file("gba", [game()]), schema: 2 })),
    "only games that cannot be read": answering(JSON.stringify(file("gba", [{}]))),
    "cut off while reading": async () => ({ ok: true, text: offline }),
  };
  for (const [label, fetch] of Object.entries(broken)) {
    const copies = kept("mixed");
    const before = copies.get("gba");
    // The other consoles' files are missing, so only the Advance's is tried.
    const run = keeper({ copies, fetch: (url) => (url.endsWith("/gba.json") ? fetch() : offline()) });
    await run.keeper.start();
    assert.deepEqual(run.lights, ["mixed"], label);
    assert.deepEqual([...copies], [["gba", before]], label);
  }
});

test("one console's broken file does not hold back the others", async () => {
  const publish = publishing([game()]);
  const run = keeper({ fetch: (url) => (url.endsWith("/nds.json") ? offline() : publish(url)) });
  await run.keeper.start();
  assert.equal(run.lights.at(-1), "works");
  assert.deepEqual([...run.copies.keys()].sort(), ["gba", "gbc"]);
});

test("an empty list replaces the copy", async () => {
  const run = keeper({ copies: kept("works"), fetch: publishing([]) });
  await run.keeper.start();
  assert.equal(run.lights.at(-1), null);
  assert.equal(run.copies.get("gba"), JSON.stringify(file("gba", [])));
});

test("a game that cannot be read does not stop the rest of its list", async () => {
  const run = keeper({ fetch: publishing([null, game()]) });
  await run.keeper.start();
  assert.equal(run.lights.at(-1), "works");
});

test("a broken copy shows nothing and is replaced", async () => {
  const copies = new Map([["gba", "{"]]);
  const away = keeper({ copies });
  await away.keeper.start();
  assert.deepEqual(away.lights, []);

  const back = keeper({ copies, fetch: publishing([game()]) });
  await back.keeper.start();
  assert.equal(copies.get("gba"), JSON.stringify(file("gba", [game()])));
});

test("storage that fails does not stop the lists", async () => {
  const fail = async () => {
    throw new Error("The disk is full");
  };
  const run = keeper({ fetch: publishing([game()]), read: fail, write: fail });
  await run.keeper.start();
  assert.equal(run.lights.at(-1), "works");
});

test("the same three files are asked for, whatever is in the library", async () => {
  const asked = [];
  for (const library of [[], [owned()], [owned({ system: "nds", name: "HOMEBREW", number: "" }), owned({ fingerprint: HACK })]]) {
    const run = keeper({ fetch: publishing([game()]) });
    await run.keeper.start();
    asked.push(run.requests);
    const sent = JSON.stringify(run.requests);
    for (const { id, header } of library) {
      for (const text of [id.slice(0, 12), header.name, header.number]) assert.ok(!text || !sent.includes(text), text);
    }
  }
  const init = { cache: "no-cache", credentials: "omit", referrerPolicy: "no-referrer" };
  const expected = CONSOLES.map((console) => [`${SITE}list/${console}.json`, init]);
  for (const requests of asked) assert.deepEqual(requests, expected);
});

test("coming back asks again only after an hour, whether or not the last time worked", async () => {
  const run = keeper();
  await run.keeper.start();
  run.time = ASK_AGAIN_MS;
  await run.keeper.shown();
  assert.equal(run.requests.length, 3);
  run.time = ASK_AGAIN_MS + 1;
  await run.keeper.shown();
  assert.equal(run.requests.length, 6);
  await run.keeper.shown();
  assert.equal(run.requests.length, 6);
  assert.deepEqual(run.requests.slice(3), run.requests.slice(0, 3));
});

test("a browser reads its own site's lists, the desktop app the published ones", async () => {
  assert.equal(listSite(false, "/"), "/");
  assert.equal(listSite(false, "/pipit/"), "/pipit/");
  assert.equal(listSite(true, "/"), PUBLISHED_SITE);

  for (const [site, first] of [
    ["/pipit/", "/pipit/list/gbc.json"],
    [PUBLISHED_SITE, "https://louismareau.github.io/pipit/list/gbc.json"],
  ]) {
    const run = keeper({ site });
    await run.keeper.start();
    assert.equal(run.requests[0][0], first);
  }
});
