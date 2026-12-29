#!/usr/bin/env node
// Checks the speed page (web/bench.html) of a built web app: one press gives a
// whole result, the scene is as heavy as it has to be, and all of it works over
// plain http, where a phone in the home network has to manage without what
// browsers keep for safe addresses. For that the page is opened under a made-up
// name that only leads this browser to this PC.
//
//   node scripts/bench-web.mjs [runs] [web dir]
//
// Default: one run, build/web (npm run build in web/). With more runs it also
// checks that their means agree within 10 %. The figures are this computer's.

import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { launch, sleep } from "./lib/cdp.mjs";
import { FLOORS } from "./lib/ps1-scene.mjs";
import { serve } from "./lib/serve-folder.mjs";

const NAME = "pipit-speed.test";
const repo = resolve(fileURLToPath(new URL("..", import.meta.url)));
const [runs = "1", web = join(repo, "build", "web")] = process.argv.slice(2);
const out = join(repo, "build", "bench");
mkdirSync(out, { recursive: true });

const server = await serve(web, 0, "127.0.0.1");
const page = await launch(`http://${NAME}:${server.address().port}/bench.html`, { width: 390, height: 844, mute: true, hosts: [`MAP ${NAME} 127.0.0.1`] });
const { send, evaluate, logs, close } = page;
await sleep(500);

const wrong = [];
const check = (name, ok, seen = "") => {
  console.log(`${ok ? "ok" : "WRONG"}: ${name} ${seen}`);
  if (!ok) wrong.push(name);
};
check("the address is one a browser does not call safe", (await evaluate("isSecureContext")) === false);

const means = [];
for (let run = 1; run <= Number(runs); run++) {
  await evaluate("document.querySelector('#start').click(); true");
  // A slow computer without a graphics card, as in CI, may need minutes.
  for (let i = 0; i < 1200 && (await evaluate("document.querySelector('#start').disabled")); i++) await sleep(250);
  const result = await evaluate("document.querySelector('#done').hidden ? '' : document.querySelector('#result').value");
  const status = await evaluate("document.querySelector('#status').textContent");
  console.log(`\nrun ${run}: ${status}\n${result}\n`);
  writeFileSync(join(out, `run-${run}.txt`), result);
  if (!result) {
    check("a result", false, status);
    break;
  }
  const number = (pattern) => Number.parseFloat((pattern.exec(result)?.[1] ?? "NaN").replaceAll(",", ""));
  means.push([number(/^Flat out: .* mean ([\d.]+) ms$/m), number(/^Paced .* mean ([\d.]+) ms$/m)]);
  if (run > 1) continue;
  const work = { instructions: / ([\d,]+) instructions/, commands: / ([\d,]+) 3D commands/, triangles: / ([\d,]+) triangles/, pixels: / ([\d,]+) pixels/ };
  for (const [name, floor] of Object.entries(FLOORS)) check(`at least ${floor} ${name} a frame`, number(work[name]) >= floor, number(work[name]));
  check("times of both ways", means[0].every((mean) => mean > 0), means[0].join(" and "));
  check("the same scene as everywhere, and seen all the time", !/NOT THE SAME|DOES NOT COUNT/.test(result));
  check("browser, cores, version and date", ["Browser: Mozilla", "Processor cores: ", "Pipit: ", "Date: 20"].every((part) => result.includes(part)));
  // A real press: a browser lets nothing else copy.
  const [x, y] = await evaluate("(() => { const e = document.querySelector('#copy'); e.scrollIntoView(); const b = e.getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()");
  for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
  await sleep(300);
  const copied = await evaluate("({ label: document.querySelector('#copy').textContent, selected: getSelection().toString().length, overflow: document.documentElement.scrollWidth - innerWidth })");
  check("the result can be copied, and the page fits a phone", copied.label === "Copied" && copied.selected === result.length && copied.overflow <= 0, JSON.stringify(copied));
  writeFileSync(join(out, "bench.png"), Buffer.from((await send("Page.captureScreenshot", { format: "png" })).data, "base64"));
}
if (means.length > 1) {
  for (const [i, way] of ["flat out", "paced"].entries()) {
    const all = means.map((mean) => mean[i]);
    check(`${way}: the means agree within 10 %`, Math.max(...all) <= Math.min(...all) * 1.1, all.join(", "));
  }
}
const errors = logs.filter((line) => /^(error|exception)/.test(line));
check("no errors on the page", errors.length === 0, errors.join("\n"));
await close();
server.close();
console.log(wrong.length ? `SPEED PAGE CHECK FAILED: ${wrong.join("; ")}` : "SPEED PAGE CHECK PASSED");
process.exit(wrong.length ? 1 : 0);
