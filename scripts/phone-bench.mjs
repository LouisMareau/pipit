#!/usr/bin/env node
// Puts the built web app into a folder from which a phone in the same Wi-Fi can
// open the speed page before anything is published:
//
//   (cd web && npm run build) && node scripts/phone-bench.mjs [folder]
//
// Default: build/phone-speed-check. Then double-click its start.cmd, or run
// `node server.mjs web` in it. If the free 3D demo was built
// (scripts/build-ps1-demo.sh), it comes along as web/demos/spinning-cube.psexe.

import { copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const repo = resolve(fileURLToPath(new URL("..", import.meta.url)));
const out = resolve(process.argv[2] ?? join(repo, "build", "phone-speed-check"));
const built = join(repo, "build", "web");
if (!existsSync(join(built, "bench.html"))) {
  console.error(`no built app in ${built}: run npm run build in web/ first`);
  process.exit(2);
}
// Only a folder this script made is emptied.
if (existsSync(out) && readdirSync(out).length > 0 && !existsSync(join(out, "server.mjs"))) {
  console.error(`${out} holds something else; name another folder`);
  process.exit(2);
}
rmSync(join(out, "web"), { recursive: true, force: true });
mkdirSync(out, { recursive: true });
cpSync(built, join(out, "web"), { recursive: true });
copyFileSync(join(repo, "scripts", "lib", "serve-folder.mjs"), join(out, "server.mjs"));
writeFileSync(
  join(out, "start.cmd"),
  ["@echo off", "title Pipit speed check", "where node >nul 2>nul || (echo Node.js is not installed on this PC. & pause & exit /b 1)", 'node "%~dp0server.mjs" "%~dp0web"', "pause", ""].join("\r\n"),
);
const demo = join(repo, "tests", "roms", "ps1", "demo");
if (existsSync(join(demo, "spinning-cube.ps-exe"))) {
  mkdirSync(join(out, "web", "demos"), { recursive: true });
  copyFileSync(join(demo, "spinning-cube.ps-exe"), join(out, "web", "demos", "spinning-cube.psexe"));
  copyFileSync(join(demo, "LICENSE-ps1-bare-metal"), join(out, "web", "demos", "LICENSE-spinning-cube.txt"));
}
console.log(`Ready: ${join(out, "start.cmd")}`);
