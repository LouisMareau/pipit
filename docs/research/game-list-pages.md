# The public game list pages: design

Date: 2026-12-28. Card F-364. Checked by reading the code and documents. Nothing was built or run.

Updated 2026-12-28: recorded the answer on the yellow and red lights, and added the rule that they change in one place.

## Question

How a visitor without an account looks up whether a game works, reading the lists the list job publishes: what was really built, where the page lives, how it is reached, what it shows in every state, and how it is checked.

## Answer in one paragraph

**One small static page of its own, `<base>games/`, with a tab per console chosen by the address's `#gbc`, `#gba` or `#nds`.** It is a second Vite entry that imports no emulator code, registers no service worker and fetches `list/<console>.json` fresh each time, so a list is never shown from the app's cache as current. All shaping of the data (checking, search, order) is in one pure module that `npm test` covers. The app's library links to the page (not the desktop app, which cannot open it). No WebKit engine is set up in the project, so Safari is Louis's check on the published site. The yellow and red light names and colours stay as they are for now (answer to q_e13eae2b, given by Claude for Louis while Louis was away; Louis may still change them), so they must stay changeable in one place.

## Findings

### What was really built

1. **Three files, always all three, at `<base>list/gbc.json`, `list/gba.json`, `list/nds.json`.** Get the address from `listAddress(import.meta.env.BASE_URL, console)`; `base` ends with a slash. <!-- checked: 73f59ef | web/src/features/gamelist/address.ts -->
2. **Shape:** `{ schema: 1, console, games: [{ name, number, fingerprint, light, counts: { yes, no, crashed }, answers: [{ answer, at, version, line }] }] }`. The types are `GameList`, `ListedGame` and `ListedAnswer` in `list.ts`. `light` is a key of `LIGHTS`; `version` is `null` when what was sent is not a Pipit version; `name`, `number`, `fingerprint` and `line` may be empty (not both `name` and `number`); `answers` is newest first and at most 50 a game, while `counts` cover every account. No account, issue number or build time. <!-- checked: 73f59ef | web/src/features/gamelist/list.ts, web/src/features/gamelist/entry.ts -->
3. **First run.** With no entries the files hold `games: []`. Before the first publish, on Cloudflare Pages, on the dev server and after a plain `npm run build` there is no file at all: the address answers 404, or with the app's HTML where the server falls back to it. <!-- checked: 73f59ef | web/scripts/site-list.mjs, web/scripts/lib/lists.mjs, .github/workflows/deploy.yml -->
4. **Service worker.** It precaches `js,css,html,wasm,png,svg,woff2`, so no JSON, and `navigateFallbackDenylist: [LIST_PATH]` stops a directly opened list from being answered with the app. There is no runtime caching. <!-- checked: 73f59ef | web/vite.config.ts -->
5. **The lights** are `works` (Works in Pipit, `#5fd38a`), `second` (Needs a second player, `#f2c94c`), `mixed` (Mixed answers, `#f2c94c`) and `problems` (Has problems, `#ff7b7b`). The two yellow ones differ only by name. "Works in Pipit" being green is settled; the yellow and red rows are kept for now and may still change. <!-- checked: 73f59ef | web/src/features/gamelist/rules.ts, docs/game-list.md -->
6. **The problem report (F-362) does not reach the lists.** An entry may hold a `report`; the job reads past it and publishes the same four answer fields. <!-- checked: 73f59ef | web/src/features/gamelist/list.ts, docs/game-list.md -->
7. **One line per file, not per game.** Answers are grouped by console, name, number and fingerprint, so one game can have several lines, and many DS homebrew games share the name `HOMEBREW` with no number. <!-- checked: 73f59ef | web/src/features/gamelist/rules.ts, docs/game-list.md -->
8. **No PlayStation yet, on purpose.** `ListedSystem` excludes `ps1` because its programs have no name or number to tell them apart. <!-- checked: 73f59ef | web/src/features/gamelist/entry.ts, web/src/features/gamelist/identity.ts -->
9. **The desktop shell opens only the report form's address** in the player's browser. <!-- checked: 73f59ef | desktop/src-tauri/src/report.rs -->

### Differences from the card

- The card's WAITS note is out of date: the job and its files are in the project. `docs/research/game-entries.md` is there too. Whether a publish has run on GitHub is not known; the page does not depend on it (finding 3).
- "Each game's light" is really each **file's** light (finding 7).
- "What they wrote": only the 50 newest answers of a line are published (finding 2).
- "Adding a console should be a small change" holds for the page. It is **not** true yet for PlayStation as a whole: F-358 has to decide how a PlayStation program is named and add it to the entry, the form and the job first (finding 8).

## Design

### A page of its own

`web/games/index.html`, a second input of the Vite build (`build.rollupOptions.input`: the app and `games`). Its script and styles are in `web/src/ui/game-lists/`; the pure part is `web/src/features/gamelist/page.ts`. Address: `<PIPIT_BASE>games/`, then `#gbc`, `#gba` or `#nds`; no hash or an unknown one shows `gba`, the app's first tab. No query strings. The folder must not be `list/`, which every publish replaces.

A view inside the app was rejected: opening it would start the app (settings, storage, library) and install a service worker that stores the whole app, WebAssembly included, for someone who only wanted to read a list.

**Clear of the emulator:** the page imports only `page.ts`, `form.ts` (its words), `address.ts`, `rules.ts` (and through it `entry.ts`, `identity.ts`), `version.ts` if needed, and **types only** (`import type`) from `list.ts`, whose code belongs to the job. No `platform/`, no `@wasm`, no worker, no `registerSW`, no IndexedDB. It must not import `styles.css`, which locks scrolling behaviour for the player; move the `:root` colour block into `ui/tokens.css`, imported by both. Its viewport tag allows zoom (no `user-scalable=no`).

### Reaching it

- **App:** a plain link "Which games work?" in the library header, to `${import.meta.env.BASE_URL}games/#<the open tab's console>` (`#gba` on the PS1 and Other tabs). It is a normal page change in the same window, which also works in the installed app. The page has a link back, "Open Pipit" (to the base itself, so it also works from `<base>games` without a slash).
- **Desktop app:** no link. The bundled copy has no list, and the shell opens no other web address (finding 9). Lights inside the app are F-365's work; a way to open this page from the desktop would be a shell change on its own card.
- **Website and README:** the website is the app, so the library link is the way in. Give the full address, `https://<user>.github.io/<repo>/games/`, in the README.

### Service worker

The built page is HTML, script and CSS, so it joins the precache and opens offline once the app has been visited. Add one more entry to `navigateFallbackDenylist`, anchored to the base (escaped): `^<base>games(?:/|/index\.html)?(?:\?|$)`. Without it, `<base>games` with no slash would be answered with the app. The precache is expected to answer `<base>games/` before the fallback rule is asked (from memory of Workbox, not read; the browser check proves it). Offline, `<base>games` with no slash matches no stored page, so a small route in the service worker redirects it to `games/` (*added while building*). Do **not** add `json` to `globPatterns` and add no runtime caching for the lists. Fetch with `cache: "no-cache"`, so the browser asks the server again instead of using a copy it holds: offline then shows "cannot load", never an old list.

### Reading the list (pure)

`page.ts` takes the console asked for and the parsed JSON (`unknown`) and returns either `unreadable` or `{ games, skipped }` (`readList`), each game with `shared: true` when another file has its name and number; a failed fetch is the page's own `unreachable`.

- **Unreadable:** not an object, `schema` not `1`, `console` not the one asked for, `games` not a list, or a list that is not empty with no readable game in it.
- **Empty:** `games` is `[]`.
- **A game is skipped** (and counted) when `name`, `number` or `fingerprint` is not a string, both `name` and `number` are empty, `light` is not an **own** key of `LIGHTS` (`Object.hasOwn`, so `toString` and `__proto__` are not lights), a count is not a whole number of 0 or more, or `answers` is not a list.
- **An answer is skipped** when `answer` is not `yes`, `no` or `crashed`, `at` is not a date, `line` is not a string, or `version` is neither a string nor `null`. The game stays, even with none left.
- **Unknown fields** are ignored. Text is passed on unchanged: no cutting, no escaping, no links.
- Reuse the types (`ListedGame`, `ListedAnswer`, `Light`, `LIGHTS`, `ListedSystem`, `CONSOLES`); do not copy them.

**The one per-console table** is `CONSOLE_WORDS` in `form.ts`, which already holds `Game Boy / Color`, `Game Boy Advance`, `DS` (and `ANSWER_WORDS` holds Yes, No, Crashed), shown in `CONSOLES` order. *Changed while building: the design first asked for a second table, `CONSOLE_TITLES`, with the same words.* The `Record` type makes the compiler ask for the new row when a console is added; tabs, addresses, messages and checks all come from it.

**Search** covers the selected console: lower-case the query, split it at spaces, and keep a game when every word is found in its name or its number (lower-cased). It does not search players' lines or fingerprints. An empty query keeps everything.

**Order:** games by name ignoring case, then number, then fingerprint, with nameless games last. Answers newest first by `at`.

### What the page shows

- A heading, one sentence ("What players answered when asked whether a game works in Pipit."), the three console tabs (links to the hashes), a labelled search field and the number of games shown.
- **A game's row** (closed): name (`Untitled` if empty), number if any, a dot in the light's colour **with its name in text**, and `Yes n · No n · Crashed n`.
- **Opened** (`<details>`, its answers built on first opening): each answer's Yes / No / Crashed, date (the visitor's locale, medium style), version (`version unknown` for `null`) and line if any; then "Newest n of m answers" when the counts add up to more than are listed, and the file's fingerprint.
- **Several files of one name and number:** each keeps its own row and light, side by side by the order above, and each closed row then also says `File <fingerprint>` (`File unknown` when empty). Their counts are never added up.

| State | Shown |
|---|---|
| Loading | "Loading the list…" |
| Empty | "No answers yet for <console>. In Pipit, choose *Does this game work?* on a game to add the first." |
| Unreachable (fetch failed or status not OK) | "The list could not be loaded. Check your connection and try again." and a **Try again** button |
| Unreadable | "The list could not be read. Reload the page, or try again later." and **Try again** |
| Some games skipped | the readable ones, then "n entries could not be shown." |
| No search match | "No game matches your search in <console>." |

The search field stays usable and keeps its text across tab changes. A slow answer for a tab the visitor has left is discarded.

### Plain text, phones, Safari

- Entry text is set with `textContent` only. Never `innerHTML`, never an attribute, class, style, URL or `id` built from it. No links, covers or pictures. The light's colour comes from `LIGHTS`, never from the file.
- **One place to change a light:** `LIGHTS` in `rules.ts`. The page code, its styles, the tests and the check script read names and colours from it and never repeat them (no per-light CSS rule or colour variable, no name typed into an expected string). The two documents that quote them (`docs/game-list.md`, `docs/research/game-entries.md`) are updated by hand when Louis changes one.
- Name and line elements have `dir="auto"` and `unicode-bidi: isolate`, so right-to-left text stays inside its own line; `overflow-wrap: anywhere` and `min-width: 0` on every flexible parent, so a 16-character name, a 200-character word or a long version wraps.
- Works at 320 px with no sideways scroll. Do not set `overflow-x: hidden` on the page, which would hide a failure. The search field's text is at least 16 px (iPhones zoom in otherwise). Respect the safe-area insets.
- Lay out a `div` inside `<summary>` instead of making `summary` itself a flex box (older Safari), and use nothing newer than the build's `es2022` target without checking Safari support.

### WebKit

None is set up: no Playwright or WebKit package in `web/package-lock.json`, and the browser checks drive Chrome or Edge only (`scripts/lib/cdp.mjs`, which speaks Chrome's protocol and cannot drive WebKit). Looking outside the project for an installed copy was not permitted in this run. **Recommendation: do not add one for this card.** It would be a new dependency and a browser download, and WebKit on Windows is still not Safari on an iPhone. The check script says "Safari was not tested", and Louis checks Safari on the published site.

### Preview on a computer and a phone

One npm script in `web/`, for example `preview-lists`: `npm run build && npm run site-list -- tests/fixtures/issues.json ../build/web && vite preview --host`. Open the "Network" address it prints, followed by `games/`, on the phone. Over plain `http` on the network the list page works; the app's offline support does not, and Windows may ask to allow the connection.

## Acceptance criteria per slice

### Reading the list (st_243a5c92)

`npm test`, made-up data only:

- Each of the four lights, with its name and colour taken from `LIGHTS`.
- Every unreadable case above; empty told apart from unreadable; every skip rule, with the good games and answers around it kept; `light: "toString"` and `"__proto__"` skipped.
- Unknown fields ignored; `version: null` kept.
- Search: other case, number only, two words, empty query, no match.
- Order: mixed case, shared names, nameless last; answers newest first.
- Hostile strings (tags, `javascript:`, `${{ }}`, right-to-left, 10,000 characters) come out identical.
- A list made by `buildLists` from `tests/fixtures/issues.json` reads with nothing skipped.
- The module imports no DOM, `node:` or `list.ts` code.

### The pages (st_281637c9)

- `npm run lint` and `npm run build` pass; `build/web/games/index.html` exists.
- With the sample lists, all three tabs show their games, search works, rows open.
- Each row of the states table can be produced; the page shows no cover, picture from data or link from data.
- The page loads no `.wasm` and no worker, and registers no service worker.
- The preview command works and is written in `web/README.md`.

### Links, offline and browser check (st_7ebd70db)

`scripts/game-lists-web.mjs` (named like the other browser checks). It makes its own build with `PIPIT_BASE=/pipit/` in `build/game-lists/web`, so `build/web` is left alone, and serves it under `/pipit/` itself so it can change the list answers, Chrome muted:

- All three consoles and search; hostile text read back from the page equals what was sent, no element it names exists, and no dialog or console error appears.
- Empty list, 404, broken JSON, HTML with status 200.
- At 360 px and 320 px, rows open: `document.documentElement.scrollWidth <= innerWidth`.
- The library link goes to the open tab's console and the back link returns.
- After visiting the app and with the server stopped: the app opens; `games`, `games/` and `games/#nds` open the list page, not the app, and say the list cannot be loaded. With the server back, a changed list shows on reload.
- `scripts/smoke-web.mjs` still passes. The script's output says Safari was not tested.

### Documentation (st_b5a11855)

The card item as written, plus: update the first paragraph of `docs/game-list.md` ("has no list pages"); say that a console's page needs one row in `CONSOLE_WORDS` (`form.ts`) but that the entry, form and job come first. `docs/legal.md` already says the lists repeat names and lines; check that it names the page and stays true.

### Review (st_9c7b2fd8)

The card item as written, plus: check that offline never shows a list as current, and that the desktop app shows no link.

## Uncertainties

- The service worker's order (precache before fallback) and `cache: "no-cache"` behaviour are from memory, not read; the browser check settles them in Chrome.
- That `vite-plugin-pwa` adds its manifest tag to the second page, and no registration script of its own, was not checked. If it injects one, set `injectRegister: false` (the app already registers from `main.ts`).
- Nothing has been checked in Safari, and no published list from GitHub has been seen here.

## Recommendations

1. Build the three slices in order, as above.
2. Build with the current light names and colours. If Louis changes one later, only `LIGHTS`, `docs/game-list.md` and `docs/research/game-entries.md` change.
3. F-358: decide how a PlayStation program is named before promising it a list.
