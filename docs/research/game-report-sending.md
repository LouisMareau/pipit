# "Does this game work?" and sending through GitHub: design

Date: 2026-12-27. Status: the form, the sender, the question and its window, and the desktop command are built; the form has not been tried on GitHub. Card F-361.

## Question

What must be fixed before the question, the preview window and the sending are built: the GitHub form and its prefilled address, how a submitted entry can be read back, the replaceable sending part, how the link opens on every platform, and where the question sits.

## Answer in one paragraph

Pipit opens `https://github.com/LouisMareau/pipit/issues/new` with a form (`game-report.yml`) whose seven fields are all text fields, because GitHub documents prefilling for text fields only and players report that dropdowns ignore it. One table holds each field's id, heading and wording, and the window, the address and the later list job all use it. The longest possible entry makes an address of 2,922 characters, which fits. A `Sender` takes a finished entry, says what will be shown, and delivers it; the GitHub one calls `window.open` directly in the click, and the desktop app uses one new command that accepts nothing but Pipit's new-entry address. The question is a button on each game card and in the player's ⋯ menu, leading to one window with two steps: answer, then review. Pipit can only know that GitHub was opened, never that the entry was sent, and the wording says so.

## Findings

### What F-360 built, against `game-entries.md`

1. **The contract holds.** `parseEntry`, `cleanLine`, `CAPS` (name 16, number 8, version 48, line 200, in code points), `Entry` with `schema: 1` and the three answers are as written. A library entry's `header` is `{ rev, name, number }`. <!-- checked: 1a30842 | web/src/features/gamelist/entry.ts, web/src/features/gamelist/identity.ts, web/src/types.ts -->
2. **Differences and gaps to know:**
   - `sameGame` ignores two different `H-` numbers only when the name is not empty; section 2 of the document leaves that condition out. `docs/game-list.md` is right. It does not affect sending.
   - `header` is optional: it is absent when a game's ROM data is gone. The library card then falls back to `title` and `gameCode`. **An entry must not**: those are read from the wrong place for Game Boy games.
   - `system` is optional too (absent means `gba`), so the console is `entry.system ?? "gba"`.
   - `parseEntry` checks that `version` is printable ASCII, not that it is a Pipit version. Use `PIPIT_VERSION` from `web/src/features/pipit-version.ts`. Node tests cannot import that file (it needs Vite's define), so the pure code takes the version as an argument.
   - A missing `line` is empty, but `line: null` is malformed.
   - `cleanLine` gives the same result when run twice (200,000 random strings tried), so cleaning in the window and again in the list job is safe.
   - Findings 1, 2 and 7 of the document describe the code before F-360 and are out of date: headers are read properly, offers carry `header`, and CI runs `npm test`.
3. **ROM hacks: settled.** A hack that keeps the original's name and number could not be told apart, nor could homebrew named `HOMEBREW` with no number. Louis chose a short fingerprint of the file in every entry: contract 8.

### GitHub

4. **Which fields can be filled from the address.** GitHub's docs say query parameters can "fill custom text fields that you have defined in issue form templates", and that a field's `id` "is the canonical identifier for the field in URL query parameter prefills". Dropdowns are not mentioned as fillable. In GitHub's community discussion 5288, players say `id` works for `input` and `textarea` and that they found no way for `dropdown` or `checkboxes`, by text or by index. So: text fields only.
5. **Other parameters.** `template` picks the form, `title` sets the title. `labels` needs the permission to label, and GitHub answers an address that asks for something the visitor may not do with **404**. Never put `labels` in the address. A form's own `labels:` are added automatically, but only if the label already exists in the repository.
6. **Form rules.** The file goes in `.github/ISSUE_TEMPLATE/` on the default branch, so it cannot be tried before a push. `name`, `description` and `body` are required; `name` must be longer than 3 characters. Ids use letters, digits, `-` and `_`, and must be unique; headings (`label`) must be unique. `required` works only in public repositories. Issue forms are a public preview and may change.
7. **The body of a submitted form.** GitHub converts the answers to Markdown. The README of `issue-ops/parser`, an action that parses such bodies, shows `### <label>`, a blank line, the answer, a blank line, and `_No response_` for an empty field. GitHub's docs state the conversion but not this exact shape. Ids do not appear in the body, so headings are what the list job reads.
8. **`render: text` on a `textarea`** turns the answer into a code block, and GitHub then does not accept file attachments in that field. That suits the player's line: no `@name` that notifies a stranger, no picture, no clickable link, no attached game.
9. **Address length.** GitHub documents a 414 error past "the server limit", without a number. Measured without signing in, on GitHub's sample repository, with filler text only:

   | Address | Answer |
   |---|---|
   | up to 6,000 characters | sent on to sign-in, everything kept |
   | 7,000 and 8,000 | error 500 |
   | 8,300 and more | error 414 |
   | 5,470 characters of emoji | sent on to sign-in, **the filled-in address dropped** |

   A signed-out player goes through `/login?return_to=<the address, encoded again>`, which makes every `%` three characters. That second address was kept at 6,127 characters and dropped at roughly 9,100. The second length is therefore the tighter limit.

10. **Our longest entry** (200 emoji, a fingerprint, every other field at its cap and full of `&`): 2,922 characters, 4,823 once wrapped for sign-in. A usual entry with an ASCII line is about 500. Computed with `URLSearchParams`, which also encodes `+` in the version as `%2B`.

### Opening the link

11. **Browsers.** `window.open` returns `null` when a popup blocker stops it, but it also always returns `null` when `noopener` or `noreferrer` is asked for (MDN). To be able to notice a block, open without them and set `opened.opener = null` on the next line. It must run in the click handler with no `await` before it.
12. **Being online.** MDN calls `navigator.onLine` "inherently unreliable" and says not to disable features on it, only to hint.
13. **The desktop app cannot open a link today.** There is no opener plugin or command, and `wry` 0.57.0 marks a new-window request as handled and drops it when the app sets no handler, which Pipit does not. `window.open` and `target="_blank"` therefore do nothing in the Windows shell (read in the source, not run). <!-- checked: 1a30842 | desktop/src-tauri/src/main.rs, desktop/src-tauri/capabilities/main.json -->
14. **Opener plugin or own command.** `tauri-plugin-opener` can limit addresses with a glob pattern. A glob cannot check which parameters an address holds, and the plugin adds a dependency on both sides. The shell's convention is its own narrow commands and no plugin (`desktop-launch-bridge.md`). `ShellExecuteW` is in the `windows-sys` 0.61 already used, behind the `Win32_UI_Shell` feature.

### The app's windows and keys

15. **While a game runs, its keys are taken.** `input.ts` calls `preventDefault` on every bound key unless a text field has the focus. Enter and Space are bound by default, so they cannot press a button in a window over the game. `setKeyboardActive(false)` turns this off and releases held keys. The F1–F3 save-state keys are handled apart, in `app.ts`. <!-- checked: 1a30842 | web/src/platform/input.ts, web/src/ui/app.ts -->
16. **Fullscreen shows only the player's element**, and the player is hidden over the library. `ConfirmDialog` solves this by living in the player and moving to the root while the library uses it. The new window needs the same.
17. **`pauseForDialog` stops the whole session when playing together**, because it stops the frames the others wait for.
18. **A click on a card's main button plays, and holding it sends the game to another device.** The question must be a separate button beside it, not inside it. `.rom.has-saves` already wraps, for the save list. <!-- checked: 1a30842 | web/src/ui/library.ts, web/src/ui/styles.css -->

## Contracts

### 1. One table of fields

*Changed since (F-362):* there is an eighth field, `report` ("Pipit report", `textarea`, `render: text`, not required), between `answer` and `line`; see [game-problem-report.md](game-problem-report.md), contracts 6 and 7. The table and the form below are as first designed.

`web/src/features/gamelist/form.ts`: pure like its neighbours (no DOM, no Vite, no network, erasable TypeScript). The order is the order in the window and in the form.

| Entry field | Form id | Heading (`label`) | Type | Shown and sent as |
|---|---|---|---|---|
| `console` | `console` | Console | `input`, required | `Game Boy / Color`, `Game Boy Advance`, `DS` |
| `name` | `game-name` | Game name | `input` | the header name |
| `number` | `game-number` | Game number | `input` | the header number |
| `fingerprint` | `file-fingerprint` | File fingerprint | `input` | the fingerprint (contract 8) |
| `version` | `pipit-version` | Pipit version | `input`, required | as it is |
| `answer` | `answer` | Does it work? | `input`, required | `Yes`, `No`, `Crashed` |
| `line` | `line` | In your own words | `textarea`, `render: text` | the cleaned line |

- Ids avoid GitHub's own parameters (`title`, `body`, `labels`, `template`, `milestone`, `assignees`, `projects`).
- `line` stays **last**: see reading it back.
- `name` and `number` are not `required`, because one of them may be empty. Nor is `fingerprint`: someone filling in the form by hand does not have it.
- `schema` has no field. This form means schema 1. A later format that old readers must refuse adds a "Format" field; a body without one is schema 1.
- The wordings of `console` and `answer` are mapped both ways in this table and nowhere else.

Exports: `formFields(entry): { id, heading, value }[]` (all seven, empty values included) and `formTitle(entry)`.

**Title:** `Game report: <name> (<number>, <console id in capitals>): <answer>`, for example `Game report: TOBU (H-3F, GBC): Yes`. An empty name reads `Untitled`; an empty number is left out with its comma. The title is for people reading the page. It never holds the player's line, and nothing reads it back, since the sender can edit it.

### 2. The address

`web/src/features/gamelist/github.ts`, pure: `newEntryUrl(entry): string`.

- It runs the entry through `parseEntry` first and throws on `null`. That guarantees that only the known fields, cleaned and capped, can come out.
- Base `https://github.com/LouisMareau/pipit/issues/new`, one constant. A fork's players would send to this repository until the fork changes it.
- `URLSearchParams` with `template=game-report.yml`, `title`, then the fields that are not empty. Nothing else, and never `labels`.
- The address is at most 4,000 characters, and at most 6,000 once wrapped as `https://github.com/login?return_to=` plus `encodeURIComponent(url)`. No capped entry reaches either; a test proves it, so there is no shortening code. *Changed since (F-362):* a problem report can reach them, so its last lines are cut to fit; the other fields are never cut.

### 3. The form

`.github/ISSUE_TEMPLATE/game-report.yml`:

```yaml
name: Does this game work?
description: Tell other players whether a game works in Pipit. Pipit fills this in for you.
title: "Game report: "
labels: ["game report"]
body:
  - type: markdown
    attributes:
      value: |
        The easiest way here is from Pipit: press **Does this game work?** on a game, and this form opens filled in.

        - Sending needs a free GitHub account. **This entry and your GitHub name are public.**
        - **Entries that ask for games, or link to them, are removed.**
        - Please leave the filled-in fields as they are: they say which game and which Pipit this is about.
  - type: input
    id: console
    attributes:
      label: Console
      description: "Game Boy / Color, Game Boy Advance or DS"
    validations:
      required: true
  - type: input
    id: game-name
    attributes:
      label: Game name
      description: The name inside the game, as Pipit's library shows it. Not the file's name.
  - type: input
    id: game-number
    attributes:
      label: Game number
      description: As Pipit's library shows it, after the name. Some games have none.
  - type: input
    id: file-fingerprint
    attributes:
      label: File fingerprint
      description: "A short code Pipit works out from the game's file, to tell a ROM hack from the original. Leave it empty if Pipit did not fill it in."
  - type: input
    id: pipit-version
    attributes:
      label: Pipit version
      description: At the bottom of Pipit's library.
    validations:
      required: true
  - type: input
    id: answer
    attributes:
      label: Does it work?
      description: "Yes, No or Crashed"
    validations:
      required: true
  - type: textarea
    id: line
    attributes:
      label: In your own words
      description: Optional, one line of up to 200 characters. No links.
      render: text
```

- The label `game report` must be created once by Louis. Without it entries still arrive, unlabelled. It helps people sort the page; the list job must not depend on it.
- No `config.yml`: blank issues stay possible, as today.

### 4. Reading an entry back (for F-363)

- `account` = the issue's `user.id`, `at` = `created_at`, `seq` = `number`, all from GitHub's issue object. The form has no field for a name or account, on purpose. A missing user makes the report malformed. F-363 confirms these against GitHub's API docs.
- Turn CRLF into LF. The headings must appear as whole lines `### <heading>` in the table's order. Take the **first** match of each after the previous one. Each value is the text up to the next heading, trimmed.
- The value of `line` is **everything after its heading**. Because it is last, a player's line that imitates a heading stays text and cannot replace an earlier field.
- *Added (F-362):* `Pipit report` is looked for only between `Does it work?` and `In your own words`; an entry without it is read as before.
- `_No response_` means empty. For `line`, take off one surrounding code fence (first line starting with three or more backticks, matching last line) when there is one, and accept plain text too.
- Map `console` and `answer` back through the table, ignoring case and outer spaces; anything else is malformed. Build `{ schema: 1, … }` and give it to `parseEntry`, which has the last word.
- The sender can edit every field, before and after sending. An entry says what its account claims, nothing more.

### 5. The sender

`web/src/features/sender.ts`:

```ts
/** What the player reads before anything goes out: exactly what `send` delivers. */
export interface Preview {
  title: string | null;
  fields: { heading: string; value: string }[];
}

export type Delivery =
  /** Handed to a page where the player finishes it. `link` opens the same page. */
  | { ok: true; state: "opened"; link?: string }
  /** Delivered for good; no sender does this yet. */
  | { ok: true; state: "sent" }
  | { ok: false; reason: "blocked" | "failed"; link?: string };

export interface Sender {
  /** What the player must know before the click. */
  notice: string;
  /** The words on the button. */
  action: string;
  preview(entry: Entry): Preview;
  /** Call it straight from the click, with nothing awaited before: browsers block a page opened later. */
  send(entry: Entry): Promise<Delivery>;
}
```

- `githubSender` implements it, and one line exports the sender in use: `export const sender: Sender = githubSender`. The later database replaces that line and adds a file. The window knows nothing of GitHub: the notice, button and results come from the sender. Only the wording for the `opened` and `sent` states lives in the window.
- `preview` and `send` build from the same `formFields` and `formTitle`, so they cannot differ. Calling `preview` or building the address makes no request.
- `send` in a browser: build the address, `const page = window.open(url, "_blank")`, and `if (page) page.opener = null`, all before the first `await`. `null` gives `blocked` with the link. Do not mark the function `async` and then await something first.
- `send` in the desktop app: `isDesktop()` leads to the bridge command (contract 7). It gives `opened` without a link, or `failed` with the link.
- `opened` never becomes `sent`: Pipit cannot see what happens on GitHub, and must not say otherwise. Nothing is stored about an answer.

### 6. The question and the window

**On a library card.** `item()` in `library.ts` adds `<button class="btn rom-ask" data-action="ask-works">Does this game work?</button>` after `.rom-main` and before the save-list toggle, for every GBA, GBC and DS game (the Other tab does not use `item()`). From 560 px up it sits on the side of the card. Below that it becomes a full-width strip under the game's row (`flex: 0 0 100%` and `order`, with the save list ordered after it), because three buttons beside the name leave no room for the name. At least 44 px high. `Library` gets `onAsk: (entry: RomEntry) => void`.

**In the player.** `<button class="btn" data-action="ask-works">Does this game work?</button>` in the ⋯ menu, between the save states and "Link cable". The same menu is the drawer in the landscape touch layout, so one button serves both. `wireToolbar` closes the menu and opens the window for `this.current`. The hosted screen (Infinite Fusion 2) has its own menu and does not get it.

**The window.** `web/src/ui/report-dialog.ts`, built like the other dialogs (`.modal-backdrop`, `.modal`, `role="dialog"`, `aria-modal`, labelled by its heading), with `textContent` for every value.

Step 1, **Does this game work?**
- The game: `name · number · console` from the header, "Untitled" for an empty name. The file name is not shown, so nobody thinks it is sent.
- Three choices as radio buttons: **Yes**, **No**, **Crashed**. None is picked beforehand.
- "Anything to add? (optional)", a one-line text field with the hint "One line, up to 200 characters. Other players can read it." and a count of the cleaned line's characters. No `maxlength`, which counts an emoji as two or more: say "Only the first 200 characters are sent" when it is too long.
- Button: **Next**, inactive until an answer is picked. A ✕ in the header closes the window at every step.

Step 2, **This is what will be sent**
- `sender.preview(entry)` as a list: "Title", then each heading and value, with an empty one shown as a muted "none". Then "The file fingerprint is a short code worked out from the game's file. It tells a ROM hack from the original, and the game cannot be rebuilt from it." and "Nothing else is sent: no game, no save, no file name."
- `sender.notice`, for GitHub: "Sending opens a filled-in entry on GitHub, and you send it from there. You need a free GitHub account. The entry and your GitHub name are public."
- Offline (`!navigator.onLine`, updated by the `online` and `offline` events): "You seem to be offline. Sending needs an internet connection; everything else in Pipit works without one." The button stays usable (finding 12).
- Buttons: **Back** (keeps the answers) and `sender.action`, for GitHub **Open on GitHub**.

After the click, under the buttons, in an `aria-live="polite"` line:

| Result | Words |
|---|---|
| `opened` | "The entry should now be open in your browser. Nothing is published until you submit it there. If you had to sign in and the form came up empty, open it again from here." |
| `blocked` | "Your browser did not open the page." |
| `failed` | "Pipit could not open your browser." |
| `sent` | "Sent. Thank you!" |

When the result has a `link`: in a browser, also show a plain link "Open the entry" (`target="_blank" rel="noopener noreferrer"`), which no blocker stops. In the desktop app, where such a link does nothing (finding 13), show **Copy the link** instead. The window stays open until the player closes it.

**A game that cannot be reported:** no `header`, or both name and number empty. The window opens with "This game's file does not say its name or number, so an answer could not be matched to it." and nothing to press but the ✕.

**Behaviour**
- Opening from the player calls `pauseForDialog(true)`, but not while a session is running (finding 17), and `input.setKeyboardActive(false)`; closing undoes both. The F1–F3 handler does nothing while the window is open.
- Focus starts on the first choice (step 1) and on the heading (step 2), stays inside the window, and returns to the button that opened it, or to the ⋯ button when the menu has closed. Escape and a click on the backdrop close it.
- The element lives in the player and moves to the root while the library uses it, as `ConfirmDialog` does.
- On a narrow or short screen the window scrolls inside itself. Values wrap anywhere (`overflow-wrap: anywhere`): a line may be 200 characters without a space.
- F-362 will add "Send a report" after No or Crashed. Leave the steps easy to extend, and add nothing for it now.

### 7. The desktop command

`open_report(url: String) -> BridgeResult<bool>` in a new `desktop/src-tauri/src/report.rs`, listed in `main.rs`, in `build.rs` (`COMMANDS`) and as `allow-open-report` in `capabilities/main.json`. On the page: `openReport(url)` in `desktop.ts`, with the codes `bad_address` and `open_failed`.

`check(url) -> Result<Url, BridgeError>` parses with `tauri::Url` and accepts only when all hold:
- at most 4,000 bytes; scheme `https`; host exactly `github.com`; no user, password, port or fragment;
- path exactly `/LouisMareau/pipit/issues/new`;
- every parameter is one of `template`, `title` and the form ids (eight, with `report` since F-362), each at most once, and `template` is `game-report.yml`.

Then open the **parsed** address (`url.as_str()`, always plain ASCII), never the text received: `ShellExecuteW` with the `open` verb on Windows (more than 32 is success), `open` on macOS and `xdg-open` on Linux through `Command` with one argument. No shell, no `cmd /c start`. Run it off the main thread; Microsoft's page asks for `CoInitializeEx` with `COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE` first.

### 8. The fingerprint

- **Value:** the first 12 characters (48 bits) of the SHA-1 of the whole ROM file, in lower-case hex, for example `a9993e364706`. `fileFingerprint` in `identity.ts` makes it from the library entry's `id`, which has been that SHA-1 since the first Pipit. So nothing is read or computed when the question opens, games already in a library have one, and a large DS game costs nothing.
- **Which bytes:** all of them, unchanged, the header included. The same file gives the same value on every device and in every Pipit. The console and the file's name play no part.
- **Length:** the grouping key also holds the console, name and number, so only files that share all three could meet by chance: about one in 280 million million for a pair. SHA-1 is not safe against someone who makes two files collide on purpose, but the form can be edited anyway, so a stronger hash would protect nothing.
- **What it gives away:** which exact file the player has, to anyone who has the same file or a list of checksums. The game cannot be rebuilt from it. `docs/legal.md` says both.
- **In the entry:** `fingerprint`, optional like `line`: missing means empty, and anything but 12 lower-case hex digits makes the entry malformed. **`schema` stays 1**: no entry has been sent and nothing reads them yet, so there is no older reader to protect.
- **Grouping:** `groupKey` is `[console, name, number, fingerprint]`. Entries without a fingerprint form a line of their own, and are never added to a file's line.
- **The price:** every different file is its own line, so a game's revisions, a trimmed copy, a patched translation and each new build of a homebrew game collect their answers apart. The list page (F-363) can show lines with the same name and number together, but must not add their answers up.
- **The game must still have a name or a number.** A fingerprint alone would tell files apart, but a reader could not tell which game it is.

## Where it opens

| Platform | How | What is known |
|---|---|---|
| Desktop browsers, Safari included | new tab | MDN's rules for `window.open`; Safari itself is not tested here |
| Phone browsers | new tab, or the GitHub app if it takes the link | the GitHub app may ignore the filled-in fields: unverified, human check |
| Installed PWA, Android and iOS | the address is outside the app's `scope`, so it opens over the app or in the browser | unverified, human check; GitHub may ask to sign in again there |
| Desktop app | system browser through the command | built; the whole click through to GitHub's form is untried |

The visible link after the click is the way out on all the unverified ones.

## Acceptance criteria per slice

### Sender and issue form (st_1d17d88a)

- `npm test`, on made-up entries: the address's parameters are exactly `template`, `title` and form ids, and the ids, headings and order in `game-report.yml` equal the table's (read the file in the test, no YAML package needed). Every console and answer round-trips through its wording.
- `new URL(...).searchParams` gives back the exact values for `+ & # % ? = " ' <` and backticks, accents, a joined emoji, right-to-left text, and a line starting with `### Console`.
- The longest entry (200 emoji, other fields full of `&`) stays within 4,000 and 6,000 wrapped. Empty name, number and line are left out.
- An object with extra keys (`fileName`, `path`, `save`, `bios`, `title`) gives the same address as one without. A malformed entry throws.
- With a fake `window`: `send` calls `open` before its first `await`; `null` gives `blocked` with the link; `preview` calls nothing.
- The form states the three points: account needed, entry and name public, entries asking for or linking to games removed. `labels` is not in the address.
- Said plainly in the result: the form's look and the prefill cannot be tested before a push.

### Question and window (st_b80d99a3)

- A headless browser check (`scripts/`, `lib/cdp.mjs`, muted) with GBA, Color and DS homebrew: the button is on all three cards and in the player's menu, not in the Other tab. With the Network domain recording, opening the question and reaching step 2 make **no** request.
- Replace `window.open` with a recorder that returns a fake page, so nothing leaves. The titles and values shown equal the parameters of the recorded address, for each answer. One click gives one call, and no click gives none. With a recorder returning `null`, the link appears with the same address.
- The file name (give the test ROM an odd one) appears neither in the window nor in the address.
- Offline (`Network.emulateNetworkConditions`): the hint shows, goes when back online, and the game still runs after closing.
- In a running game: Tab, arrows, Enter, Space and Escape work in the window and do not reach the game; the game is paused and then runs on; a game paused by the player stays paused. In fullscreen the window is visible.
- At 320 px wide and in landscape at 320 px high: every control can be reached, and the page has no sideways scrolling. A game without name and number gives the explanation.
- `scripts/smoke-web.mjs` and `scripts/save-files-web.mjs` pass (they read the library's markup and wording).

### Desktop app (st_369b27a5)

- Rust tests on `check`: the page's own address passes, including the longest entry. Refused: `http:`, `file:`, another host, `github.com.example.org`, `github.com@example.org`, a port, a fragment, another repository or path, `/issues/new/`, an encoded `..`, an unknown or repeated parameter, `labels`, another `template`, 4,001 bytes.
- A test ties the Rust constants (address, ids) to the TypeScript ones, for example by checking the page's address for a made-up entry, stored as a fixture both sides read.
- With a faked bridge: `opened`, `failed` with **Copy the link**, and `not_available` (an older shell) shown as `failed`. In a browser the bridge is never called.
- **Check that a 2,900-character address survives `ShellExecuteW`.** Microsoft's page states no limit for addresses, and an old one of about 2,000 characters is often quoted. Try it with a page on `127.0.0.1` that records what arrives, in a test-only path that skips `check`; it opens a tab in the default browser. If it is cut, shorten nothing silently: refuse with `open_failed`, so the window offers the link. Done on Windows 11: 2,918 characters arrived whole (the ignored test `a_long_address_reaches_the_browser_whole` in `report.rs`).

### Documentation (st_2b2b56cf)

- `docs/legal.md`: a player may choose to send an entry to Pipit's public GitHub page; its fields are console, name, number, file fingerprint, Pipit version, answer and the player's own line; GitHub shows the account's name; games, saves and BIOS files are never part of it.
- Correct these lines, too broad once this exists: "Nothing is uploaded." in the header of `web/src/ui/library.ts`, "Nothing leaves the device." in `web/README.md` (Running notes, line 81), and "Nothing is collected or sent yet" in `docs/game-list.md`. The transfer window's "nothing is uploaded" stays true.
- `docs/game-list.md` or `architecture.md`: the sender as the replaceable part, the table of ids and headings, and that changing a heading breaks reading older entries.

### Review (st_40f2431e)

- Human checks to add: the two in the card's FOR LOUIS note, with these points: create the label `game report`; check that all seven fields and the title arrive filled in, signed in **and** signed out; look at the sent issue's text (headings, `_No response_`, the code block), since F-363 reads it; try the GitHub app on a phone.

## Uncertainties

- **The prefill was not seen working.** It needs the form on the default branch and an account. The text-field behaviour comes from GitHub's docs and discussion 5288. Prefilling a `textarea` that has `render` is assumed to work like any other; if it does not, drop `render` and have the list job do without the code block.
- The exact body of a sent form is from a third party's README, and the code fence of a `render` field is inferred from GitHub's wording. The first real entry settles both.
- The length limits are what GitHub did on 2026-12-27 for signed-out requests. They are undocumented and may change. Pipit stays well under.
- Whether the filled-in address survives creating a new account, two-factor sign-in, the GitHub app or an iOS installed app is not known. The window stays open so the player can press again.
- Discussion 5288 is from users, partly years old. Dropdowns may work by now; nothing here depends on it.
- Nothing was built or run in a browser for this note. The numbers in findings 2 and 10 come from running the F-360 code in Node.

## Recommendations

1. Build the slices in the card's order; the table in contract 1 comes first, as everything reads it.
2. Send no real entry before the fingerprint is in: entries without one cannot be split later.
3. Treat headings and ids as frozen once the first entry is sent.

## Sources

All read on 2026-12-27.

- GitHub Docs, from the source files in `github/docs`: [Creating an issue](https://docs.github.com/en/issues/tracking-your-work-with-issues/using-issues/creating-an-issue) (query parameters, 404, 414), [Syntax for issue forms](https://docs.github.com/en/communities/using-templates-to-encourage-useful-issues-and-pull-requests/syntax-for-issue-forms), [Syntax for GitHub's form schema](https://docs.github.com/en/communities/using-templates-to-encourage-useful-issues-and-pull-requests/syntax-for-githubs-form-schema), [Configuring issue templates](https://docs.github.com/en/communities/using-templates-to-encourage-useful-issues-and-pull-requests/configuring-issue-templates-for-your-repository), [Common validation errors](https://docs.github.com/en/communities/using-templates-to-encourage-useful-issues-and-pull-requests/common-validation-errors-when-creating-issue-forms).
- GitHub community, [discussion 5288](https://github.com/orgs/community/discussions/5288): prefill and dropdowns.
- [issue-ops/parser](https://github.com/issue-ops/parser), README: the body of a submitted form.
- MDN: [Window.open](https://developer.mozilla.org/en-US/docs/Web/API/Window/open), [Navigator.onLine](https://developer.mozilla.org/en-US/docs/Web/API/Navigator/onLine).
- Tauri, [Opener plugin](https://v2.tauri.app/plugin/opener/), and the source of `wry` 0.57.0 (`src/webview2/mod.rs`).
- Microsoft, [ShellExecuteW](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shellexecutew).
