# Game identity, entry format and rules for the lights

Date: 2026-12-26. Since then, entries have a fingerprint of the game's file, which is part of the grouping key: see [game-report-sending.md](game-report-sending.md), contract 8. What this page says about having none is out of date.

## Question

What must be fixed before "Works in Pipit" is built: how a game is named and numbered from its header, how existing libraries and transfers survive that, how Pipit's version is written, what one entry holds, how entries become lights, and where that code lives.

## Answer in one paragraph

Keep the library's `title` and `gameCode` exactly as they are (they are now only the old transfer-matching values) and add a new `header { rev, name, number }` to each entry, filled from the stored ROM. Game Boy names come from 0x134 with the length set by the CGB flag, and the number is the 4-letter manufacturer code when there is one, else `H-` plus the header checksum computed from the header. The version is `0.1.0+YYYYMMDDhhmmss.<hash7>[-dirty]`, which needs no git history beyond the HEAD commit. Entries and rules are pure TypeScript in `web/src/features/gamelist/`, run by Node 22 for the command and the future GitHub job, and bundled by Vite for the pages and the app. Account and time come from GitHub, never from the entry text. No fingerprint field is added, so a ROM hack that keeps the header cannot yet be told apart.

## Findings

1. `addRom` reads A0h/ACh for every console except DS, so Game Boy entries hold whatever bytes sit there. `.gb` and `.gbc` both file as `gbc`. The same function throws on a file shorter than the offset (`new Uint8Array(data, offset, …)`). <!-- checked: 49136f3 | web/src/platform/storage.ts -->
2. Transfer matching compares `system`, `gameCode` and `title` of local entries with the offer's. The offer is JSON, so an older receiver ignores extra fields; `VERSION` must stay 1, or old and new builds refuse each other. <!-- checked: 49136f3 | web/src/ui/app.ts, web/src/platform/transfer.ts -->
3. `replaceRom` copies every field of the old entry over the new one except `id`, `title`, `gameCode`, `size` and `activeSave`. A new identity field must join that exclusion list, or an update keeps the old build's name and number. `updateRom` reads and writes in two transactions, so it can lose a concurrent change to the entry. <!-- checked: 49136f3 | web/src/platform/storage.ts -->
4. `Gbc::title()` (bytes 0x134–0x142, to the first NUL) tags Game Boy save states; it must not change. The cores need no change for this card. <!-- checked: 49136f3 | crates/gbc/src/lib.rs, crates/gbc/src/cartridge.rs -->
5. Game Boy header (Pan Docs, <https://gbdev.io/pandocs/The_Cartridge_Header.html>): title 0x134–0x143, upper-case ASCII padded with 00; later cartridges cut it to 15 or 11 bytes; manufacturer code 0x13F–0x142, "in newer cartridges", purpose unknown; CGB flag 0x143 (`$80` or `$C0`); old licensee 0x14B, `$33` meaning "use the new one"; version 0x14C; header checksum 0x14D = `x = x - byte - 1` over 0x134–0x14C; global checksum 0x14E–0x14F over the whole ROM. The page gives no test for whether a manufacturer code is present.
6. GBA and DS headers (GBATEK, <https://problemkaputt.de/gbatek-gba-cartridge-header.htm>, <https://problemkaputt.de/gbatek-ds-cartridge-header.htm>): GBA title A0h (12, upper-case ASCII), game code ACh (4). DS title 000h (12), game code 00Ch (4), "0=homebrew". Neither page lists an exact character set.
7. CI never runs `npm test`, although `web/package.json` has it and `web/tests/hosted.test.mjs` uses it. `web/tests/resolve-ts.mjs` already lets Node load the app's extensionless TypeScript. <!-- checked: 49136f3 | .github/workflows/ci.yml, web/package.json, web/tests/resolve-ts.mjs -->
8. Node 22 strips types by default from 22.18.0 and has `module.registerHooks` from 22.15.0; enums, runtime namespaces, parameter properties and import aliases are not supported (<https://nodejs.org/docs/latest-v22.x/api/typescript.html>, <https://nodejs.org/docs/latest-v22.x/api/module.html>).
9. `actions/checkout` fetches one commit by default (`fetch-depth: 1`), so a commit count is wrong in CI but HEAD's hash and date are there (<https://raw.githubusercontent.com/actions/checkout/main/README.md>). Desktop builds run the web build first (`beforeBuildCommand`), so Rebuild and play restamps without any shell change. `build/` and `node_modules/` are ignored by git. <!-- checked: 49136f3 | desktop/src-tauri/tauri.conf.json, desktop/src-tauri/src/self_build.rs, .gitignore -->

## Contracts

### 1. Name and number

One pure function, `headerIdentity(system, bytes): { name, number }`, in `web/src/features/gamelist/identity.ts`. It never sees the file name and never throws; bytes past the end of the file read as 00.

Text cleaning for header names: take the field up to the first 00, keep only bytes 0x20–0x7E (drop the others), collapse runs of spaces, trim. Lower case is kept (homebrew).

| Console | Name | Number |
|---|---|---|
| `gbc` (includes `.gb`) with a manufacturer code | 0x134, 11 bytes | the 4 characters at 0x13F |
| `gbc`, CGB flag bit 7 set, no code | 0x134, 15 bytes | `H-XX` |
| `gbc`, flag clear | 0x134, 16 bytes | `H-XX` |
| `gba` | A0h, 12 bytes | ACh if all four are `A-Z0-9`, else empty |
| `nds` | 000h, 12 bytes | 00Ch if all four are `A-Z0-9`, else empty (`####` and zeros are empty) |

A manufacturer code is taken to be present only when all of these hold: CGB flag bit 7 set, byte 0x14B is `$33`, the four bytes at 0x13F are all `A-Z0-9`, and the 11 bytes before are not blank. This is a heuristic (the spec gives none). A 15-letter title on a `$33` cartridge without a code would be split in two; every copy splits the same way, so grouping still works.

`XX` is the header checksum computed from bytes 0x134–0x14C (not the stored byte, which junk homebrew may get wrong), two upper-case hex digits. It is a header value, not a content fingerprint: it separates destinations, revisions and many same-named homebrew, and collides freely across different names. The global checksum was rejected: it changes with any byte of the ROM, which would pre-decide the open ROM-hack question and split revisions.

Blank or junk headers: name may be empty (shown as "Untitled"), GBA/DS number may be empty (shown as nothing, not `????`). A game with both empty cannot be told from another: it is not reportable and never matches in a transfer.

### 2. Libraries and transfer

- `RomEntry` gains `header?: { rev: 1; name: string; number: string }`. `title` and `gameCode` are written exactly as today, by the same code, for every console. Do not rewrite or delete them; a comment should say they exist only to match older senders.
- `addRom` fills `header`. A backfill, run before the library is first drawn (and again if `rev` is raised), reads `romData` for each entry without a current `header` and writes it with get and put in one `roms` readwrite transaction. No `DB_VERSION` bump, no write to saves, states or settings. An entry whose ROM data is missing is left as it is. Entries load one at a time (a DS ROM can be hundreds of MB, and this happens once).
- `replaceRom` adds `header` to the fields taken from the new entry (finding 3).
- `RomOffer` gains optional `header?: { name, number }`; `title` and `gameCode` on the wire stay the old values. So old sender to new receiver and new to old behave as today. The receiver cleans the sender's `header` with the same rules before using it (cap 16 and 8), and ignores a malformed one.
- Candidate match, a pure `sameGame(local, offer)`: same console; if both have a `header`, names equal, not both name and number empty, and numbers equal, except that two `H-` numbers are ignored (a new homebrew build may change its header version). Otherwise the old rule: `gameCode` and `title` equal.

### 3. Version

`<base>+<stamp>.<source>`, for example `0.1.0+20261226075436.49136f3`.

- `base`: `version` in `web/package.json`. Raising a release is editing that line (the Cargo and Tauri versions may follow by hand; nothing reads them).
- `stamp`: 14 digits, UTC. Clean tree: HEAD's committer time. Dirty tree or no git: build time.
- `source`: first 7 characters of HEAD's hash, with `-dirty` when `git status --porcelain --untracked-files=no` prints anything (Louis's folder always holds untracked notes, which are not in the build; a new source file is only once a tracked file uses it), or `local` when git is missing or fails.
- Order: `base` as three integers, then `stamp`. SemVer ignores `+…`, so Pipit needs its own `compareVersions`, which returns "unknown" for text that does not parse.
- Formatting, parsing and comparison are pure functions in `web/src/features/version.ts`. The git calls are in `web/vite.config.ts` (`execFileSync`, no shell, inside try/catch), injected with `define`, and exposed as one constant `PIPIT_VERSION` from a separate small module, so Node tests never touch the define. Import no `.mjs` from `vite.config.ts`: it is type-checked and `allowJs` is off.
- CI and deploy need no change: depth 1 is enough.
- Limit: a dirty build says when it was built, not what is in it. A dirty build of an old commit ranks above an older clean one. Whether dirty or `local` versions count for "please test again" is F-365's question.

### 4. Entry

```ts
type Entry = { schema: 1; console: "gbc" | "gba" | "nds"; name: string; number: string; version: string; answer: "yes" | "no" | "crashed"; line: string };
type Report = { account: number; at: string; seq: number; entry: unknown };
```

`Entry` is what the player sends and reads. `account` (GitHub numeric user id), `at` (issue creation time) and `seq` (issue number) come from GitHub, never from text the player types.

- Caps, in code points: `name` 16, `number` 8, `version` 48, `line` 200.
- `name` and `number`: printable ASCII only, trimmed. `version`: non-empty printable ASCII. Over the cap or outside the set: the entry is malformed (these are machine-filled).
- `line`: NFC; lone surrogates and control characters (C0, C1, DEL, U+2028, U+2029) become spaces; bidirectional controls (U+061C, U+200E, U+200F, U+202A–U+202E, U+2066–U+2069), U+200B and U+FEFF are removed; keep U+200D (emoji); collapse spaces, trim, then cut at 200 code points (`[...s]`, never `slice` on UTF-16 units).
- Missing `line` means empty. Unknown `console`, `answer` or `schema`, a missing field or a wrong type: malformed. `name` and `number` both empty: malformed.
- Entry text is data: consumers set it with `textContent` or escape it, never as HTML or Markdown. Removing entries that ask for games is moderation (F-361/F-363), not parsing.
- Room for the fingerprint: `parseEntry` ignores unknown keys, and the grouping key is built in one function from the entry, so a later optional field is added in one place (with `schema` raised only if old readers must not accept it). No fingerprint field, placeholder or hashing now.

### 5. Rules

- Grouping key: `JSON.stringify([console, name, number])`, exact and case-sensitive, after cleaning. Version is not part of it.
- One account per key: the report with the latest `at` wins; equal `at`, the higher `seq`. Creation time, not update time, because labels and moderation bump the update time.
- Malformed reports (bad entry, account not a positive integer, unparsable `at`, `seq` not an integer) are skipped and counted, never thrown. A newer malformed report does not cancel the same account's older valid one.
- Counts are `yes`, `no`, `crashed` over the winning reports:

| Condition | Light |
|---|---|
| yes ≥ 2, no + crashed = 0 | Works in Pipit (green) |
| yes = 1, no + crashed = 0 | Needs a second player (yellow) |
| yes ≥ 1, no + crashed ≥ 1 | Mixed answers (yellow) |
| yes = 0, no + crashed ≥ 1 | Has problems (red) |

No valid report means no line at all. Names and colours live in one table, `LIGHTS`, and the rest of the code uses its keys (`works`, `second`, `mixed`, `problems`).

A hack with its own name or number gets its own line. A hack that keeps both shares the original's line until Louis answers: the card's "never counts for the original" is only partly met, and the docs must say so.

### 6. Where it lives

- `web/src/features/gamelist/`: `identity.ts`, `entry.ts` (`parseEntry`, `cleanLine`), `rules.ts` (`groupKey`, `summarise(reports)`, `LIGHTS`). No DOM, no Vite features, no network, no `node:` imports, erasable TypeScript only.
- The command: `web/scripts/game-lights.mjs`, npm script `lights`: `node --import ./tests/resolve-ts.mjs scripts/game-lights.mjs <reports.json>` (a JSON array of `Report`). It prints one line per game (console, name, number, yes/no/crashed, light) and the number of skipped reports, and exits non-zero only for an unreadable file or non-array. Made-up sample: `web/tests/fixtures/reports.json`. Run it from `web/`: `npm run lights -- tests/fixtures/reports.json`.
- Tests: `web/tests/*.test.mjs`, `node --test`, run by `npm test`. Add `- run: npm test` to the CI web job.
- The later GitHub job (F-363) imports the same modules the same way; pages and app import them through Vite.

## Acceptance criteria per slice

### Identity (st_6c9117fc)

- Node tests with headers built in code (no ROM files): each row of the table; a code and no-code pair; 16-character Game Boy title; lower case; blank, all-FF and truncated files; no throw.
- `sameGame`: new/new, old offer/new entry, `H-` numbers, empty identity.
- In a browser: an entry written without `header` gets it on load and keeps `title`, `gameCode`, `activeSave`, saves and states; updating a game through transfer keeps the new build's `header`.
- Library card shows header name and number. A homebrew Game Boy Color game shows a number.
- `Gbc::title()` and `crates/` untouched; `scripts/smoke-web.mjs` and `npm test` pass.

### Version (st_a3569cbb)

- Tests: order by base, then stamp; `-dirty` and `local` parse; junk is "unknown".
- The built app shows the string; two builds of different commits order correctly; a build with git unavailable succeeds with `local`; a desktop release build shows the same form.

### Entry and rules (st_35917e57)

- A test for every row of the light table, no report, repeat account (later wins, `seq` tie, out-of-order input), newer malformed report, two games differing only in number or console, every cap (with an emoji on the boundary), control and bidirectional characters, wrong types, `null`, unknown keys ignored.
- The command prints all four lights from the sample file; `npm test` runs in CI; `npm run lint` passes.

## Uncertainties

- The retail header layouts used to check the heuristic (Gold `POKEMON_GLD` + `AAUE`, Crystal `PM_CRYSTAL` + `BYTE`, Yellow `POKEMON YELLOW` with no code) are from my memory, not from a source read here. Louis can confirm by adding their own copies and reading the card.
- Which title length applies when is my inference from Pan Docs' wording (15 and 11 are stated; the conditions are not).
- Nothing was run: no build, test or `git status` (this role has no shell). The local Node version is unknown; it needs 22.18 or later for the command and tests.
- Whether `hosted.test.mjs` passes on Ubuntu is unknown until CI runs it.
- A GitHub numeric user id staying the same across renames is from GitHub's users API documentation as surfaced by search, not read in full; F-363 should confirm it.

## Recommendations

1. Build identity and entry/rules as written; they share only the `gamelist` folder and the console ids.
2. F-363: take `account`, `at`, `seq` from the issue object, not the body.
3. F-365: decide with Louis whether `-dirty` and `local` versions count.
4. Ask Louis the ROM-hack question before entries are first sent (F-361): entries sent without a fingerprint cannot be split later.
