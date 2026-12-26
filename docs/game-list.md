# Game names, versions and lights

This is the groundwork for "Works in Pipit": telling players whether a game works, from other players' answers. Pipit can now say which game is which and which build of itself is running, and it has the rules that turn answers into a light. Nothing is collected or sent yet, and the app shows no lights.

The reasons behind these choices are in [research/game-entries.md](research/game-entries.md). This page says what the code does.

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
- **`H-XX`** is the header checksum, computed from bytes `0x134`–`0x14C`. It separates many games that share a name, but games with different names can have the same one. It is not a fingerprint of the file.

### Games already in a library

When Pipit opens, it reads the header of each stored game that has no name and number yet. Only the entry's `header` field is written: saves, save states and settings are not touched. A game whose ROM cannot be read is left as it was. If the rules above change, raise `HEADER_REV` and libraries are read again.

The older `title` and `gameCode` fields are still written the way they always were. They exist only to match games with an older Pipit. The emulator cores did not change, so save states load as before.

### Sending a game between devices

The receiving device decides whether it already has the game:

- When both sides know the header, the console and name must match, and so must the number. Two `H-` numbers may differ when the name is not empty, so a new homebrew build still matches. A game with neither name nor number never matches.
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
| `version` | the Pipit version the game was played in | 48 |
| `answer` | `yes`, `no` or `crashed` | |
| `line` | the player's own words; may be empty or missing | 200 |

`parseEntry` (`web/src/features/gamelist/entry.ts`) returns the cleaned entry, or nothing if it is malformed: a missing or wrong-typed field, an unknown `schema`, `console` or `answer`, both `name` and `number` empty, or a `name`, `number` or `version` that is too long or not printable ASCII. `version` must not be empty. Unknown extra fields are ignored.

The player's `line` is never refused for its content. It becomes one line, control characters and characters that reorder or hide text are removed, and it is cut at 200 (an emoji is not split in half).

Everything in an entry is plain text. Show it as text, never as HTML or Markdown.

A **report** is an entry plus who sent it and when: `account` (the numeric GitHub account id), `at` (when it was sent) and `seq` (the issue number). These three must come from GitHub, never from text the player types.

## Rules for the lights

`summarise` (`web/src/features/gamelist/rules.ts`) takes a list of reports:

- A game is one combination of console, name and number. The version does not split it.
- Each account counts once per game, with its latest answer. Two reports sent in the same second are ordered by `seq`.
- A malformed report counts for nothing and is added to a "skipped" total. It does not cancel the same account's earlier, readable one.

| Answers, one per account | Light | Colour |
|--------------------------|-------|--------|
| two or more yes, nothing else | Works in Pipit | green |
| one yes, nothing else | Needs a second player | yellow |
| at least one yes, and at least one no or crashed | Mixed answers | yellow |
| only no or crashed | Has problems | red |
| none | no line at all | |

The names and colours are all in one table, `LIGHTS`, in `rules.ts`. Only "Works in Pipit" being green is settled; the yellow and red names and colours may still change.

## Try the rules

From `web/`, with Node 22.18 or later:

```bash
npm run lights -- tests/fixtures/reports.json
```

It prints each game's console, name, number, yes, no and crashed counts and light, then how many reports it skipped. The sample file holds made-up reports that show all four lights and two skipped reports. To try your own, give it any JSON file holding a list of reports. `npm test` runs the tests for names, versions, entries and rules, and CI runs it too.

## Not solved yet

- **ROM hacks.** A hack with its own name or number gets its own line. A hack that keeps the original's name and number **shares the original's line**. How to tell the two apart is not decided; a short fingerprint of the file has been suggested. No field for it exists. Settle this before answers are first collected, since answers sent without it cannot be separated later.
- **Homebrew with the same header.** Many DS homebrew games are all named `HOMEBREW` and have no number. They count as one game, would share one light, and match each other when sent between devices.
