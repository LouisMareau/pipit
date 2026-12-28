// Prints each game's counts and light from a file of reports (a JSON array of
// `Report`, src/features/gamelist/rules.ts), to try the rules on made-up ones:
//
//   npm run lights -- tests/fixtures/reports.json
//
// Reads that one file and nothing else. Needs Node 22.18 or later.
import { readFileSync } from "node:fs";
import { LIGHTS, summarise } from "../src/features/gamelist/rules.ts";
import { SYSTEM_NAMES } from "../src/types.ts";

const path = process.argv[2];
if (!path) fail("Usage: npm run lights -- <reports.json>");

let reports;
try {
  reports = JSON.parse(readFileSync(path, "utf8"));
} catch (error) {
  fail(`Cannot read ${path}: ${error.message}`);
}
if (!Array.isArray(reports)) fail(`${path} is not a list of reports.`);

const { games, skipped } = summarise(reports);
const table = [["Console", "Name", "Number", "Fingerprint", "Yes", "No", "Crashed", "Light"]];
for (const { console: system, name, number, fingerprint, counts, light } of games) {
  table.push([
    SYSTEM_NAMES[system],
    name || "Untitled",
    number || "-",
    fingerprint || "-",
    String(counts.yes),
    String(counts.no),
    String(counts.crashed),
    LIGHTS[light].name,
  ]);
}
const widths = table[0].map((_, column) => Math.max(...table.map((row) => row[column].length)));
for (const row of table) console.log(row.map((cell, column) => cell.padEnd(widths[column])).join("  ").trimEnd());
console.log(`\nSkipped reports (malformed): ${skipped}`);

function fail(message) {
  console.error(message);
  process.exit(1);
}
