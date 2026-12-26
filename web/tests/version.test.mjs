// How builds are named and ordered (src/features/version.ts). Run with `npm test`.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { CAPS } from "../src/features/gamelist/entry.ts";
import { buildVersion, compareVersions, parseVersion } from "../src/features/version.ts";

const at = (iso) => Date.parse(iso);
const NOW = at("2027-01-02T03:04:05.678Z");
const commit = (hash, iso, dirty = false) => ({ hash: hash.repeat(40).slice(0, 40), time: at(iso), dirty });

test("a clean commit gives its own time and hash, whenever it is built", () => {
  const a = commit("49136f3", "2026-12-26T07:54:36Z");
  assert.equal(buildVersion("0.1.0", a, NOW), "0.1.0+20261226075436.49136f3");
  assert.equal(buildVersion("0.1.0", a, NOW + 1e9), buildVersion("0.1.0", a, NOW));
});

test("uncommitted changes and builds without git give the build's time", () => {
  assert.equal(buildVersion("0.1.0", commit("49136f3", "2026-12-26T07:54:36Z", true), NOW), "0.1.0+20270102030405.49136f3-dirty");
  assert.equal(buildVersion("0.1.0", null, NOW), "0.1.0+20270102030405.local");
});

test("a release that is not three numbers stops the build", () => {
  for (const base of ["", "0.1", "1.0.0-beta", "v1.0.0", "01.0.0"]) assert.throws(() => buildVersion(base, null, NOW), /three numbers/);
});

test("web/package.json holds a release that can be stamped, within an entry's cap", () => {
  const { version } = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));
  const longest = buildVersion(version, commit("49136f3", "2026-12-26T07:54:36Z", true), NOW);
  assert.ok(longest.length <= CAPS.version, longest);
});

test("parseVersion reads clean, dirty and local versions", () => {
  assert.deepEqual(parseVersion("1.20.3+20261226075436.49136f3"), { base: [1, 20, 3], stamp: "20261226075436", source: "49136f3" });
  assert.equal(parseVersion("0.1.0+20261226075436.49136f3-dirty")?.source, "49136f3-dirty");
  assert.equal(parseVersion("0.1.0+20261226075436.local")?.source, "local");
});

const junk = [
  "", "0.1.0", "latest", "0.1.0+20261226075436", "0.1.0+20261226075436.", "0.1.0+2026122607543.49136f3",
  "0.1.0+20261226075436.49136F3", "0.1.0+20261226075436.local-dirty", " 0.1.0+20261226075436.local", "0.1.0+20261226075436.local\n",
  "0.1+20261226075436.local", "0.1.0+99999999999999.local", "0.1.0+20260230000000.local",
];

test("anything else is no version, and its order is unknown", () => {
  const good = "0.1.0+20261226075436.49136f3";
  for (const text of junk) {
    assert.equal(parseVersion(text), null, JSON.stringify(text));
    assert.equal(compareVersions(text, good), "unknown");
    assert.equal(compareVersions(good, text), "unknown");
  }
});

test("versions order by release, then by stamp, not as text", () => {
  const order = [
    "0.1.0+20261226075436.fffffff",
    "0.1.0+20261226075437.0000000",
    "0.1.0+20270101000000.49136f3-dirty",
    "0.1.0+20270101000001.local",
    "0.2.0+20250101000000.49136f3",
    "0.10.0+20250101000000.49136f3",
    "1.0.0+20250101000000.49136f3",
  ];
  for (const [i, a] of order.entries()) {
    for (const [j, b] of order.entries()) assert.equal(Math.sign(compareVersions(a, b)), Math.sign(i - j), `${a} and ${b}`);
  }
  assert.equal(compareVersions("0.1.0+20261226075436.fffffff", "0.1.0+20261226075436.0000000"), 0);
});
