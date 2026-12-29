#!/usr/bin/env node
// Writes the heavy 3D scene (lib/ps1-scene.mjs) as a program file for
// `pipit bench`:
//
//   node scripts/ps1-scene.mjs build/ps1-scene.ps-exe

import { writeFileSync } from "node:fs";
import { ps1Scene, SCENE } from "./lib/ps1-scene.mjs";

const [out] = process.argv.slice(2);
if (!out) {
  console.error("usage: node scripts/ps1-scene.mjs <out.ps-exe>");
  process.exit(2);
}
const program = ps1Scene();
writeFileSync(out, program);
console.log(`${SCENE.name}, version ${SCENE.version}: ${program.length} bytes in ${out}`);
