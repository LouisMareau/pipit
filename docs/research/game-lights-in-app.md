# Lights in the app and "please test again": design

Date: 2026-12-28. Card F-365. Checked by reading the code and documents. Nothing was built or run.

Updated 2026-12-28: the four choices about repaired games are answered (q_dec35d4f); contract 5 is now settled, and an agent adds the repair line with a command when a repair lands.

## Question

How the app gets the published lists, keeps them for offline use and puts a light on each library card without telling anyone which games it holds; and how Louis records that a game was repaired, and what then shows.

## Answer in one paragraph

**The app always fetches the same three files (`list/gbc.json`, `list/gba.json`, `list/nds.json`), keeps each last readable one in IndexedDB, and matches games on the device by console, name, number and file fingerprint with `groupKey`.** The web app reads them from its own site, the desktop app from the published site. No service worker change is needed. ROM hacks are already settled: the fingerprint is built into entries and lists. A repair is one line in a text file in the repository, added by the agent that lands the repair and read by the list job. A repaired game shows only "Please test again" until an answer comes from a Pipit that has the repair; older, `-dirty` and `local` answers no longer count.

## Findings

1. **A hack already has its own line.** `groupKey` is `[console, name, number, fingerprint]`; the fingerprint is the first 12 hex digits of the file's SHA-1, and a library entry's `id` is that SHA-1. Louis chose this. The card's WAITS note and `game-entries.md` ("No fingerprint field") are out of date on it. <!-- checked: 3b06d96 | web/src/features/gamelist/rules.ts, web/src/features/gamelist/identity.ts, web/src/types.ts, web/src/ui/report-dialog.ts -->
2. **What a report on a card sends** is `entry.header`'s name and number (never the file name or `title`), `fileFingerprint(rom.id)` and the console (`system`, `gba` when absent). Nothing is reportable for PlayStation, or when name and number are both empty. <!-- checked: 3b06d96 | web/src/ui/report-dialog.ts -->
3. **Plain `.gb` and homebrew are covered.** `.gb` files as `gbc` and always has a number (`H-XX` or a maker's code). DS games all named `HOMEBREW` are told apart by the fingerprint. An Advance or DS game with neither name nor number can never be on the list. <!-- checked: 3b06d96 | web/src/features/gamelist/identity.ts, web/src/platform/storage.ts -->
4. **The lists** are `{ schema: 1, console, games }`, each game `name, number, fingerprint, light, counts, answers` (at most 50, newest first). `readList(console, json)` in `page.ts` checks them, imports no DOM and nothing of the job's code, ignores unknown fields and accepts only own keys of `LIGHTS` as a light. <!-- checked: 3b06d96 | web/src/features/gamelist/list.ts, web/src/features/gamelist/page.ts, web/src/features/gamelist/rules.ts -->
5. **The lists are never stored by the service worker**: `json` is not in `globPatterns`, no runtime route matches them, and `LIST_PATH` keeps a directly opened list from being answered with the app. <!-- checked: 3b06d96 | web/vite.config.ts, web/src/features/gamelist/address.ts -->
6. **The desktop app has no lists of its own** (only a publish writes `list/`), registers no service worker, and its CSP allows `connect-src https:`. <!-- checked: 3b06d96 | desktop/src-tauri/tauri.conf.json, web/src/main.ts, web/scripts/site-list.mjs -->
7. **The publish job checks out the repository** before it runs `site-list`, on pushes and on issue events alike, so a file committed to the repository reaches the job with no new permission and no workflow change. <!-- checked: 3b06d96 | .github/workflows/deploy.yml, web/scripts/lib/lists.mjs -->
8. **GitHub Pages sends `Access-Control-Allow-Origin: *`** on static files. This is observed by users, not documented by GitHub ([community discussion 22399 and others, seen as search results only](https://github.com/orgs/community/discussions/22399)). Without it the desktop app could not read the lists.

### Differences from the card

- "A ROM hack never takes the original's light" is already met by finding 1; nothing to ask.
- F-364 was built as designed; `page.ts` (its reader) is reused as it is until contract 5 adds a field.
- "Each game's light" is each **file's** light: an update or another revision of a game has no light until it gets its own answers.
- A form filled in by hand without a fingerprint never matches a library game.

## Contracts

### 1. Where the lists are read from

One pure function beside `listAddress` in `address.ts`: the base is `import.meta.env.BASE_URL` in a browser, and `PUBLISHED_SITE = "https://louismareau.github.io/pipit/"` when `isDesktop()`.

- A browser reads its own site, so a non-root `PIPIT_BASE` and a fork work with no setting. The dev server and Cloudflare Pages have no lists: nothing shows.
- A fork's desktop app reads Louis's lists unless it changes `PUBLISHED_SITE`, as it already changes `NEW_ENTRY` in `github.ts`. Say so in `docs/deploying.md`.
- The CSP needs no change. The request is `fetch(url, { cache: "no-cache", credentials: "omit", referrerPolicy: "no-referrer" })`, with no query string.

### 2. When they are downloaded

- Once at each start of the app, and when the window becomes visible again (`visibilitychange`) more than one hour after the last attempt.
- Always all three, whatever the library holds, empty included. **Nothing about the library triggers or shapes a request**: not adding a game, not switching tabs. The loader takes no library argument, which is what makes this true by construction.
- Never awaited by startup or by drawing the library. No error, toast, spinner or console error on failure (a `console.warn` at most).

### 3. The kept copy

- IndexedDB, store `settings`, key `list:<console>`, value `{ key, text }` (the file's text as received). No `DB_VERSION` bump. Each console on its own.
- Written only when `readList` accepts the text. A 404, a network error, a refusal, HTML with status 200 or broken JSON leaves the copy as it was. A valid empty list (`games: []`) replaces it. Entries `readList` skips do not stop the rest.
- Read and painted first, then replaced by what is downloaded. It never expires. It is checked with `readList` each time it is read.
- **Service worker: change nothing.** Do not add `json` to `globPatterns` and add no runtime caching: the list page relies on never being shown an old list.

The logic goes in a pure module, `web/src/features/gamelist/keep.ts`, that is given `fetch`, `read(console)` and `write(console, text)`, so `npm test` covers it without a browser.

### 4. Matching and showing

- `lookup.ts` (pure): `lightOf(lists, entry)` returns the listed game or null. Null for `ps1`, for a missing `header`, for empty name and number, and when the list has no line with the same `groupKey([system ?? "gba", header.name, header.number, fileFingerprint(entry.id)])`. No looser match, ever: a near match is how a hack would take the original's light.
- In `library.ts`, inside `.rom-main`, under the name and details: a dot in `LIGHTS[light].colour` and `LIGHTS[light].name` as text (`textContent`), set on the dot by `style.backgroundColor` as the list page does. Nothing at all for no match. Counts, lines and names from the list are not shown on the card.
- **When lists arrive, repaint the light elements in place. Never call `refresh()`**, which would close an open save list and lose the focus.
- Fits 320 px: the name wraps, and the card's buttons stay where they are.

### 5. "Please test again"

**Decided** (q_dec35d4f, all A; answered by Claude for Louis while Louis was away, and Louis may still change it): only "Please test again", in a neutral blue, until a new answer; only answers from a Pipit with the repair count, older ones stay readable on the list page; `-dirty` and `local` answers do not count either way after a repair; a repair is one line in `repairs.txt`, and **Louis does not edit it by hand: an agent adds the line whenever a repair lands**. Keep the counting rule in `repairs.ts` and the light in `LIGHTS`, so a change of mind stays in one place.

**Recording a repair.** A file `repairs.txt` at the repository root, one repair a line: `<fingerprint> <Pipit version> anything else is a note`. Blank lines and lines starting with `#` are ignored.

```
# fingerprint  version with the repair           what it was
a9993e364706   0.1.0+20261229101500.1a2b3c4       Tobu froze on the title screen
```

- **The agent's command**, in `web/`: `npm run repaired -- <fingerprint> [--commit <rev>] <what was repaired…>`. It takes the version from the commit that holds the repair (`HEAD` by default) with `buildVersion(release, { hash, time, dirty: false }, …)`, so it is the string a clean build of that commit shows, and appends one line. It refuses anything but 12 lower-case hex digits and an unknown commit, and writes nothing then.
- **When:** after the repair is on `main`, as a small commit of its own (a commit cannot name itself). Use the commit on `main` that brought the repair in (the merge, if there was one), not an older one from a side branch: versions compare by commit time, and a build published in between would pass as repaired.
- **The fingerprint** comes from the player's report or entry (`File fingerprint`), or the game's row on the list page (`File …`). If a repair is for a game nobody reported, there is nothing to record; if the card does not say which file, ask.
- The rule for agents goes in `CONTRIBUTING.md`, beside `docs/reading-a-report.md`'s steps. The line is published at the next push. No label, no new permission.
- A line that does not parse, or whose version is `-dirty`, `local` or not a Pipit version, is skipped and its line number logged; the job goes on. Several lines for one fingerprint: the latest by `compareVersions` wins. A repair names a file, so it can never touch a hack's line. A missing file means no repairs.
- Rejected: a label on the issue (one tap on a phone, but cannot name a version) and a comment read by the job (more API calls, and a long version typed into a comment).

**The rule**, in `repairs.ts`, used by `summarise`:

- An answer is *after* the repair when its version is a clean Pipit version and `compareVersions(version, repair) >= 0`. Everything else (older, `-dirty`, `local`, typed by hand) is *before*.
- Each account's counted answer is its latest one after the repair; an account with none keeps its latest, listed but not counted. `counts` and `light` come from the counted ones only.
- No counted answer: the light is `retest`, a fifth row of `LIGHTS`: `{ name: "Please test again", colour: "#8ab4f8" }`. The first answer from a repaired build gives the normal light again.
- A repaired game stays listed even with no counted answer. A repair for a file nobody has answered about publishes nothing.

**Published.** A repaired game also has `repair: { version, before }` (`before`: accounts whose answer no longer counts). `schema` stays 1. `readList` keeps a valid `repair` and drops a malformed one; an older saved list without it reads as before. The list page shows "Repaired in <version>. n answers from before do not count." under an opened row, marks those answers "before the repair" (by the same function), and counts `before` in "Newest n of m answers". The card shows the light's name and colour like any other; its "Does this game work?" button is already there. `page.ts`, the list page and the card need no special case for the light itself.

### Where this touches the files of B-75 (the save-loss fix in work)

- `platform/storage.ts`: add two new functions, `getListCopy(console)` and `putListCopy(console, text)`, near `loadSettings`/`getFile`. Change nothing else: not `change`, `replaceRom`, `dropGame` or the save writers. B-75's `replaced:<id>` rows are in the same store under another prefix.
- `ui/app.ts`: **no change needed.** The library starts its own lights (constructor or `refresh`).
- Both slices start from the work folder after the fix has landed, or merge by keeping its version of both files and adding only the above.

## Acceptance criteria per slice

### Getting and reading the list (st_140e0d53)

`npm test`, made-up data:

- `lightOf`: each light; no match for another name, number, console or fingerprint; a hack line beside its original gives each its own; `ps1`, no header and empty name and number give nothing; a plain `.gb` and two `HOMEBREW` files match only their own lines.
- `keep`: copy painted before the download; offline with a copy and without one; 404, throw, HTML 200, broken JSON and another console's file each leave the copy; an empty list replaces it; a failed write or read does not throw.
- The three requests are identical, in address and options, for an empty and a full library; desktop and `/pipit/` bases give the right addresses.
- `npm run lint` and `npm run build` pass; `vite.config.ts` and `ui/app.ts` are unchanged.

### Lights on the cards (st_704b7ab6)

- A browser check (`scripts/game-lights-web.mjs`, muted, own build under `PIPIT_BASE=/pipit/` as `game-lists-web.mjs` does) with homebrew: lights on `gbc`, `gba` and `nds` cards, none on an unlisted or PlayStation one; every request recorded, the only list ones the three files, none holding a name, number or fingerprint; same requests with an empty library; offline with a saved copy and with none, no error shown; a hostile name in the list creates no element; 320 px has no sideways scroll; an open save list stays open when lists arrive.
- Desktop path, with a fake `window.__TAURI_INTERNALS__` and the published address answered by the script (CDP request interception): three requests to `PUBLISHED_SITE`.
- One command, `npm run preview-lights -- <rom files…>` in `web/`: builds, writes made-up issues that give the named files different lights (identity and fingerprint computed as the app does), and serves with `vite preview`. Written in `web/README.md`.
- `scripts/smoke-web.mjs` and `scripts/game-lists-web.mjs` pass. Say whether the real desktop app was run.

### "Please test again" (st_14f7b538)

As the item says, on contract 5: `npm test` for the record's parsing and every rule; `npm run repaired` (tested on a given commit: its line parses back and its version equals `buildVersion` of that commit; bad fingerprint or commit writes nothing); `list` and `site-list` take the repository's `repairs.txt`, or another file given as `--repairs <file>`; `preview-lights` passes it through so Louis can mark a made-up game by adding one line; the list page and the card show it in the browser check. `deploy.yml` is unchanged. Commit `repairs.txt` with comments only: never a made-up repair.

### Documentation (st_2b56635b) and review (st_068d981f)

As their items say. The documentation describes the repair line as the agent's job (in `CONTRIBUTING.md`: whoever lands a repair of a reported game runs `npm run repaired` and commits the line), not something Louis does by hand. `docs/legal.md` must say that the desktop app contacts Pipit's published website at start (GitHub sees the address it connects from), and that the request is the same whatever the library holds.

## Uncertainties

- Whether the site is published, and at `https://louismareau.github.io/pipit/` (inferred from the repository name; a custom domain would redirect there). Louis's published check covers it.
- Finding 8 is not from GitHub's documentation. If the desktop app shows no lights against the published site while the browser does, this is the first thing to check; the way out is a Rust command that fetches the three files.
- The real desktop app, Safari and a phone have not been tried.
- A repair's version is compared by commit time, so naming a later commit than the repair's makes answers from the builds in between count as before. Harmless, and avoided by naming the commit that brought the repair in.
- Nothing forces an agent to add the line: it rests on the rule in `CONTRIBUTING.md`. A repair without a line simply keeps the old light.

## Recommendations

1. Build the three slices in order, as above.
2. Director: a card that repairs a reported game should carry the file fingerprint and end with the repair line.
