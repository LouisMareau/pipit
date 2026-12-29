#!/usr/bin/env node
// Runs only the PlayStation part of the web check, in under a minute, against a
// running app (`npm run preview` in web/). It needs no ROM: the programs are made on
// the spot. smoke-web.mjs, and so CI, does the same among everything else.
//
//   node scripts/ps1-web.mjs [url] [folder for files and screenshots]

import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { launch, sleep } from "./lib/cdp.mjs";
import { checkPs1 } from "./lib/ps1-web-check.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const [url = "http://localhost:4173", folder = join(root, "build", "smoke-ps1")] = process.argv.slice(2);
const page = await launch(url, { mute: true });
await sleep(1500);
const wrong = await checkPs1(page, resolve(folder));
const logged = page.logs.filter((line) => /^(error|exception)/.test(line));
for (const line of logged) console.log(line);
page.close();
console.log(wrong.length || logged.length ? `WRONG: ${wrong.length} checks, ${logged.length} errors in the console` : "All right.");
process.exit(wrong.length || logged.length ? 1 : 0);
