# Game names, versions and lights

This is "Works in Pipit": telling players whether a game works, from other players' answers. A player sends an answer to GitHub, and a job there turns the answers into one public list per console, published beside the app. Anyone can read them on [the list page](#the-list-page), and the app shows each game's light on its card in [the library](#lights-in-the-library). A game that was repaired since asks to be [tested again](#please-test-again).

The reasons behind these choices are in [research/game-entries.md](research/game-entries.md), [research/game-report-sending.md](research/game-report-sending.md) and [research/game-list-job.md](research/game-list-job.md). This page says what the code does. Setting the job up and running it is in [deploying.md](deploying.md#the-game-lists).

**To take an entry off the lists**, see [Removing an entry](#removing-an-entry).

## Name and number

A game's name and number are read from its header, never from the file name. The file's extension still decides the console, and `.gb` files stay with Game Boy Color. The library card shows `name · number · size` under the file name, with "Untitled" for an empty name and nothing for an empty number. The code is `web/src/features/gamelist/identity.ts`.

| Console | Name | Number |
|---------|------|--------|
| Game Boy (Color) with a manufacturer code | 11 bytes at `0x134` | the 4-character code at `0x13F` |
| Game Boy Color without one | 15 bytes at `0x134` | `H-XX` |
| Game Boy | 16 bytes at `0x134` | `H-XX` |
| Game Boy Advance | 12 bytes at `0xA0` | the game code at `0xAC` |
| DS | 12 bytes at `0x000` | the game code at `0x00C` |

- **Names** stop at the first zero byte. Only printable ASCII is kept, repeated spaces become one, and the ends are trimmed. Lower case stays.
- **Game codes** count only when all four characters are capital letters or digits. Otherwise the number is empty, as for most homebrew.
- **Manufacturer code.** The header does not say whether it has one. Pipit takes it to be there when the game is a Color game, the licensee byte at `0x14B` is `0x33`, the four bytes at `0x13F` are capital letters or digits, and the 11 bytes before them hold a name. This is a guess that works out the same for every copy of a game.
- **`H-XX`** is the header checksum, computed from bytes `0x134`–`0x14C`. It separates many games that share a name, but games with different names can have the same one. It is not the fingerprint of the file, which is below.

### Games already in a library

When Pipit opens, it reads the header of each stored game that has no name and number yet. Only the entry's `header` field is written: saves, save states and settings are not touched. A game whose ROM cannot be read is left as it was. If the rules above change, raise `HEADER_REV` and libraries are read again.

The older `title` and `gameCode` fields are still written the way they always were. They exist only to match games with an older Pipit. The emulator cores did not change, so save states load as before.

### Sending a game between devices

The receiving device decides whether it already has the game:

- When both sides know the header, the console and name must match, and so must the number. Two `H-` numbers may differ when the name is not empty, so a new homebrew build still matches. The file's fingerprint (below) plays no part. A game with neither name nor number never matches.
- When either side is an older Pipit, it matches on `gameCode` and `title`, as before.

## Pipit's version

The version is shown at the bottom of the library, for example `0.1.0+20261226075436.49136f3`. The browser and desktop builds of the same clean commit show the same one.

| Part | Meaning |
|------|---------|
| `0.1.0` | The release: `version` in `web/package.json` |
| `20261226075436` | A UTC date and time: the commit's, or the build's when there are uncommitted changes or no git |
| `49136f3` | The commit. `-dirty` follows it when tracked files have uncommitted changes; `local` replaces it when there is no git |

- **To raise a release**, change `version` in `web/package.json` to three numbers and commit. The versions in the Cargo and Tauri files are not read for this.
- **Which build is later** is decided by the release first, then the date and time (`compareVersions` in `web/src/features/version.ts`). Text that is not a Pipit version compares as "unknown".
- Two builds of the same clean commit have the same version. Untracked files do not make a build `-dirty`.
- A `-dirty` or `local` version says when it was built, not what is in it: a `-dirty` build of an old commit ranks above clean commits made before that build.

`web/vite.config.ts` stamps the version when Vite starts, from the HEAD commit alone, so a shallow CI checkout is enough. The app reads it as `PIPIT_VERSION` (`web/src/features/pipit-version.ts`).

## One player's answer (an entry)

| Field | Holds | Limit (characters) |
|-------|-------|--------------------|
| `schema` | `1` | |
| `console` | `gbc`, `gba` or `nds` | |
| `name` | the name from the header | 16 |
| `number` | the number from the header | 8 |
| `fingerprint` | a short code for the game's file; may be empty or missing | exactly 12 |
| `version` | the Pipit version the game was played in | 48 |
| `answer` | `yes`, `no` or `crashed` | |
| `line` | the player's own words; may be empty or missing | 200 |
| `report` | Pipit's [problem report](reading-a-report.md); only after `no` or `crashed`, otherwise missing | 1,500 |

A `report` that is not text or is too long is dropped and the rest of the entry still counts.

`parseEntry` (`web/src/features/gamelist/entry.ts`) returns the cleaned entry, or nothing if it is malformed: a missing or wrong-typed field, an unknown `schema`, `console` or `answer`, both `name` and `number` empty, or a `name`, `number` or `version` that is too long or not printable ASCII. `version` must not be empty, and a `fingerprint` that is there must be 12 lower-case hex digits. Unknown extra fields are ignored.

The **fingerprint** is the first 12 hex digits of the SHA-1 of the whole ROM file (`fileFingerprint` in `web/src/features/gamelist/identity.ts`). Pipit has it already: it is the start of the game's `id` in the library, computed on the device when the game was added. The same file always gives the same one, whatever its name, and changing a single byte gives another.

The player's `line` is never refused for its content. It becomes one line, control characters and characters that reorder or hide text are removed, and it is cut at 200 (an emoji is not split in half).

Everything in an entry is plain text. Show it as text, never as HTML or Markdown.

A **report** is an entry plus who sent it and when: `account` (the numeric GitHub account id), `at` (when it was sent) and `seq` (the issue number). These three must come from GitHub, never from text the player types.

## Asking and sending

**Does this game work?** is on every Game Boy (Color), Game Boy Advance and DS card in the library and in the player's ⋯ menu. The player picks an answer, may add a line, reads what would be sent, then presses **Open on GitHub**. After **No** or **Crashed**, **Send a report** shows the same preview with Pipit's [problem report](reading-a-report.md) added; it goes out by the same button. The window is `web/src/ui/report-dialog.ts`. It keeps nothing (the record the report is made from is kept [by the app](architecture.md#problem-reports-what-pipit-could-not-answer)). The game is named from its header only; a game with no name and no number cannot be asked about. What goes out, and when, is in [the legal notes](legal.md#what-an-entry-holds).

### The sender

`web/src/features/sender.ts` is the replaceable part. A `Sender` has a `notice` (what the player must know), an `action` (the button's words), `preview(entry)` (exactly what will go out, with no request) and `send(entry)`. `send` answers `opened`, `sent`, `blocked` or `failed`. The GitHub sender never answers `sent`, because Pipit cannot see what happens on GitHub.

A database later means writing another `Sender` and exporting it as `sender`. The window needs no change. `send` must be called straight from the click, with nothing awaited before, or browsers block the page.

The GitHub sender opens `https://github.com/LouisMareau/pipit/issues/new` with the fields filled in (`web/src/features/gamelist/github.ts`). In the desktop app the shell opens it in the player's browser and accepts no other address (see [the desktop README](../desktop/README.md)). If the page does not open, the window offers the link.

### The form's fields

The form is `.github/ISSUE_TEMPLATE/game-report.yml`. The ids, headings and wordings are in one table, `web/src/features/gamelist/form.ts`, in this order:

| Entry field | Form id | Heading | Values |
|-------------|---------|---------|--------|
| `console` | `console` | Console | `Game Boy / Color`, `Game Boy Advance`, `DS` |
| `name` | `game-name` | Game name | may be empty |
| `number` | `game-number` | Game number | may be empty |
| `fingerprint` | `file-fingerprint` | File fingerprint | empty only when the form was filled in by hand |
| `version` | `pipit-version` | Pipit version | |
| `answer` | `answer` | Does it work? | `Yes`, `No`, `Crashed` |
| `report` | `report` | Pipit report | filled in only when the player adds a report |
| `line` | `line` | In your own words | may be empty |

- **Title:** `Game report: <name> (<number>, <CONSOLE>): <answer>`, for people reading the page. Nothing should read it back.
- **Label:** the form asks for `game report`. It has to be created once in the repository, or entries arrive without it.
- **Schema:** there is no field for `schema`. This form means schema 1.

### How a sent entry is read back

A sent form is an issue whose text holds `### <heading>` sections; the ids are not in it. `readIssue` (`web/src/features/gamelist/issue.ts`) finds the headings in the table's order. Everything after the last one is the player's line, so a line that imitates a heading cannot replace another field. The code block GitHub puts around the line is taken off, and `_No response_` means empty. `account`, `at` and `seq` come from GitHub's issue (the account's numeric id, the creation time, the issue number), never from the text. The title, whether the issue is open and the `game report` label do not matter.

A `Pipit report` section between the answer and the line is accepted and ignored: it is never published, the lights ignore it, and older entries do not have it. A new form field must go **before** "In your own words", or it is read as part of the player's line.

**Changing a heading or a wording stops older entries from being read.** Treat them as fixed once the first entry is sent. `npm test` checks that the form and the table agree.

The exact shape of a sent issue has not been seen yet: the reader is tested on made-up ones. The first real entry settles it.

## The published lists

### Which issues are left out

Each issue is checked in this order and counted under the first reason that fits.

| Reason in the job's log | When |
|---|---|
| `not-entry` | a pull request, an issue with no text, or one whose first line is not `### Console` |
| `removed` | it has the label `not listed` |
| `no-account` | GitHub gives no account, or the account was deleted (those would all count as one player) |
| `broken` | a heading is missing, a wording is unknown, or the entry is malformed (see [above](#one-players-answer-an-entry)) |
| `link` | the name, number or player's line holds a link |

- **One bad issue never stops the others.**
- **A left-out entry counts as never sent.** The same account's earlier, readable entry for that game counts again. So removing someone's newer "No" brings back their older "Yes".
- **Links** (`web/src/features/gamelist/links.ts`) are looked for in the text as it was sent, before the line is cut at 200. Caught: web and mail addresses, `www.`, bare domains with common endings, numeric addresses with a path or port, and dots disguised as `[.]` or ` dot `. Not caught: a domain spaced out as `example . com`, rarer endings without a path, look-alike letters. Now and then ordinary words are caught, such as "Pipit.app" or "the dot top left".
- **Asking for games** cannot be detected. Remove such an entry by hand.

### Removing an entry

For the repository's owner. Removing takes an entry off the lists. The issue stays on GitHub, where anyone can still read it.

1. Find the issue: search the repository's issues for the game's name or words from the line. The lists hold no issue number.
2. Add the label `not listed`. Create it once, under **Issues → Labels**, spelt exactly so (capitals do not matter).
3. Adding the label starts the **Deploy web app** workflow. When its `publish` job ends, the lists are published without the entry. A browser or GitHub's cache may show the old file for a few minutes.

- **To undo**, take the label off.
- **The sender cannot take the label off**, and editing, closing or reopening their issue does not bring the entry back. But they can send a new entry, which counts until you label it too. Blocking the account on GitHub stops that.
- **Do not rename or delete the label:** every removed entry would be listed again.
- **Deleting the issue** also removes the entry, for good.
- **If nothing happens**, open the repository's **Actions** tab. A failed run leaves the site as it was; start the workflow again with **Run workflow**.

### Files and fields

Three files, always all three, empty ones included:

| Console | Address, from the app's |
|---|---|
| Game Boy / Color | `list/gbc.json` |
| Game Boy Advance | `list/gba.json` |
| DS | `list/nds.json` |

On GitHub Pages that is `https://<user>.github.io/<repo>/list/gba.json`. Code takes the address from `listAddress(import.meta.env.BASE_URL, console)` in `web/src/features/gamelist/address.ts`.

```json
{
  "schema": 1,
  "console": "gba",
  "games": [
    {
      "name": "TOBU",
      "number": "ABCD",
      "fingerprint": "a9993e364706",
      "light": "second",
      "counts": { "yes": 1, "no": 0, "crashed": 0 },
      "answers": [{ "answer": "yes", "at": "2026-12-28T10:00:00Z", "version": "0.1.0+20261226075436.49136f3", "line": "" }]
    }
  ]
}
```

| Field | Holds |
|---|---|
| `schema` | `1` |
| `console` | `gbc`, `gba` or `nds` |
| `games` | by name, then number and fingerprint; empty when nobody has answered |
| `name`, `number`, `fingerprint` | which game, as in [an entry](#one-players-answer-an-entry); each may be empty, but not both `name` and `number` |
| `light` | `works`, `second`, `mixed`, `problems` or `retest`; names and colours stay in `LIGHTS` |
| `counts` | `yes`, `no`, `crashed`: one per account, its latest answer. After a repair, only answers [from a Pipit that has it](#please-test-again) |
| `answers` | one per account, newest first, at most 50: the counted answers and, after a repair, those from before it, which `counts` leave out |
| `repair` | only for a repaired game: `version` (the first Pipit version with the latest repair) and `before` (how many accounts answered only from before it) |
| `answers[].answer` | `yes`, `no` or `crashed` |
| `answers[].at` | when the issue was created |
| `answers[].version` | the Pipit version, or `null` when what was sent is not one |
| `answers[].line` | the player's words, cut at 200; may be empty |

- **All text is plain text.** It comes from strangers: show it as text, never as HTML or Markdown. The job only writes it into these JSON files; its log holds counts and issue numbers.
- **No account name, account id or issue number** is in the files. Nobody needs them to read the list, and each leads to a person.
- **No build time**, so the same issues give the same bytes.
- Match a game in the library with `console`, `name`, `number` and `fingerprint` (`groupKey` in `rules.ts`). Ignore fields you do not know.

## The list page

**Which games work?** in the app's library opens it, and it has its own address: `games/` beside the app, on GitHub Pages `https://<user>.github.io/<repo>/games/`. No account is needed. The desktop app has no link to it.

- **One tab per console:** Game Boy / Color, Game Boy Advance and DS.
- **Search** looks in game names and numbers, not in players' lines.
- **Each line** shows the name, the number, the light (its colour and its name) and how many answered Yes, No and Crashed. Opening it shows each listed answer's date, Pipit version and line, and the file's fingerprint.
- **One line per file.** Different files of one game keep their own lines and lights, shown side by side with their fingerprints.
- **A repaired game** also shows, once opened, "Repaired in <version>. 2 answers from before do not count." (with the real version and number), and marks those answers "before the repair".
- **All text is shown as plain text.** There are no covers, pictures from games or links to games.
- **When there is nothing to show,** it says why: nobody has answered yet, the list could not be loaded (offline, or no list published), or it could not be read.

How it is built is in [architecture.md](architecture.md#the-list-page).

## Lights in the library

A Game Boy (Color), Game Boy Advance or DS card shows its game's light: a coloured dot and the light's name, such as "Works in Pipit". The counts and players' lines stay on the list page.

- **This very file.** The console, name, number and file fingerprint must all match a listed game. A ROM hack, another revision or a new homebrew build shows nothing until it has answers of its own.
- **Nothing** is shown for a game that is not listed, for a PlayStation program, or when there is no list. No message says why.
- **Offline,** the lights come from the last lists Pipit downloaded.
- **Private.** Pipit downloads the same three lists whatever is in the library and matches them on the device ([how](architecture.md#lights-in-the-library); [what that tells others](legal.md#the-lists-pipit-downloads)).

## Rules for the lights

`summarise` (`web/src/features/gamelist/rules.ts`) takes a list of reports:

- A game is one combination of console, name, number and fingerprint. The version does not split it.
- So a ROM hack never counts for the original, even when it keeps the original's name and number. Neither does any other version of the file: another revision, a trimmed copy or a new homebrew build gets its own line.
- Answers without a fingerprint, from a form filled in by hand, get a line of their own.
- Each account counts once per game, with its latest answer. Two reports sent in the same second are ordered by `seq`. A [repair](#please-test-again) changes which answers count.
- A malformed report counts for nothing and is added to a "skipped" total. It does not cancel the same account's earlier, readable one.

| Answers, one per account | Light | Colour |
|--------------------------|-------|--------|
| two or more yes, nothing else | Works in Pipit | green |
| one yes, nothing else | Needs a second player | yellow |
| at least one yes, and at least one no or crashed | Mixed answers | yellow |
| only no or crashed | Has problems | red |
| none | no line at all | |
| repaired, and none from a Pipit with the repair | Please test again | blue |

The names and colours are all in one table, `LIGHTS`, in `rules.ts`. Only "Works in Pipit" being green is settled; the other names and colours may still change.

## "Please test again"

When Pipit is repaired for a game, the old answers no longer say how it runs. Once the repair is recorded and published, the game shows **Please test again**, in blue, on its card and on the list page. To answer, players use **Does this game work?** as before.

- **The first answer from a Pipit that has the repair** brings back a normal light, worked out from such answers only. One Yes gives "Needs a second player".
- **Older answers no longer count**, Yes or No. They stay readable on the list page, marked "before the repair".
- **Answers from a `-dirty` or `local` build do not count** after a repair, as nobody can tell what was in that build. Neither does a version typed by hand that is not a Pipit version.
- **One account, several answers:** its latest one from a repaired Pipit counts, even if it later answers from an older one.
- **A repair is for one file**, named by its fingerprint. A ROM hack of the game keeps its own light.

A player on an older Pipit sees the same light; the card does not say whether their version has the repair.

### Recording a repair

Louis writes nothing by hand. Whoever lands a repair of a reported game records it, usually an agent ([the rule](../CONTRIBUTING.md#repairing-a-reported-game)). Once the repair is on `main`, from `web/`:

```bash
npm run repaired -- <fingerprint> [--commit <rev>] <what was repaired>
```

- `<fingerprint>` is the report's **File fingerprint**, also shown in the game's opened row on the list page.
- `<rev>` is the commit on `main` that brought the repair in (the merge, if there was one). Without it, `HEAD`.

The command adds one line to `repairs.txt` at the root of the repository: the fingerprint, the version a clean build of that commit shows, and the note. It changes nothing else. Commit the line by itself and push; the publish that follows puts it on the lists. The repository is public, so the note is too.

- **Several lines for one file:** the latest version wins.
- **A line that cannot be read** is left out, and the job's log gives its line number. A `-dirty` or `local` version is such a line.
- **A repair of a file nobody has answered about** publishes nothing.
- **To take a repair back,** delete its line and push.
- **If `repairs.txt` is missing,** there are no repairs. If it is there and cannot be read, the job stops and the site stays as it was.

To try it on made-up answers, without touching the real record, see [web/README.md](../web/README.md#the-game-lists).

## Try the rules

From `web/`, with Node 22.18 or later. To build the three list files from made-up issues, see [web/README.md](../web/README.md#the-game-lists). To try the rules alone:

```bash
npm run lights -- tests/fixtures/reports.json
```

It prints each game's console, name, number, fingerprint, yes, no and crashed counts and light, then how many reports it skipped. The sample file holds made-up reports that show the four lights answers can give and two skipped reports. This command reads no repairs. To try your own, give it any JSON file holding a list of reports. `npm test` runs the tests for names, versions, entries and rules, and CI runs it too.

## Not solved yet

- **One game, several lines.** Every different file of a game collects its answers apart (see the rules above), so a green light takes two players with the very same file. The lists keep them apart, and the list page shows them side by side without adding up their answers, or hacks would count for the original again.
- **Homebrew with the same header.** Many DS homebrew games are all named `HOMEBREW` and have no number. Their fingerprints keep their answers apart, but the list page shows them all under one name, told apart only by fingerprint, and they still match each other when sent between devices.
