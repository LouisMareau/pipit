#!/usr/bin/env node
// Writes Pipit's own PlayStation programs as files to add in the app or to run with
// `pipit exe`. They are made on the spot; none is kept in the project.
//
//   node scripts/make-ps1-programs.mjs [folder]
//
// Default folder: build/ps1-programs
// - pipit-controller-card.exe: move a square with the controller, save its place on
//   the memory card, and find it again (lib/ps1-save-demo.mjs);
// - pipit-demo.exe: a picture with a square that moves by itself (lib/ps1-demo.mjs).

import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { ps1Demo } from "./lib/ps1-demo.mjs";
import { ps1SaveDemo } from "./lib/ps1-save-demo.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const folder = resolve(process.argv[2] ?? join(root, "build", "ps1-programs"));
mkdirSync(folder, { recursive: true });
for (const [name, bytes] of [["pipit-controller-card.exe", ps1SaveDemo()], ["pipit-demo.exe", ps1Demo()]]) {
  writeFileSync(join(folder, name), bytes);
  console.log(join(folder, name));
}
