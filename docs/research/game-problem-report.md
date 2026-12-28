# Report of what went wrong in a game: design

Date: 2026-12-28. Card F-362. Status: built. This is the design, with "as built" notes where the work differs; what the code does is in [architecture.md](../architecture.md#problem-reports-what-pipit-could-not-answer) and [reading-a-report.md](../reading-a-report.md).

## Question

After No or Crashed, "Send a report" must fill in what Pipit knows. What must be fixed before the record in the cores, the handling of a crash, the report text and the button are built?

## Answer in one paragraph

Each console keeps a small fixed record (32 entries of kind, unit, number, count) outside save states, filled only from a listed set of requests Pipit really cannot answer; arbitrary I/O addresses are not recorded, because they would bury the few that matter. The record sits in a stable block of WebAssembly memory, so the worker can still read it after the core traps; the page keeps its own copy, stores the last run of each game, replaces a dead or frozen worker, and tells the player. The report is plain ASCII in a new GitHub form field, `report` ("Pipit report"), placed just before the player's line, offered by a "Send a report" button that appears in the existing window once No or Crashed is picked, and cut line by line to keep the address within today's limits. **The new field changes how F-363 must read a sent form, and F-363 must know before it builds its parser (contract 7).**

## Findings

### What F-360 and F-361 built

1. **F-361 is as designed.** `parseEntry` with `schema: 1`, `fingerprint` and `line` optional, unknown keys ignored; `FIELDS` with seven fields, `line` last; `newEntryUrl`; `Sender` with `preview` and `send`; `ReportDialog` with the steps `ask`, `review` and `unknown`, opened from the library card and the ⋯ menu. There is no "Send a report" and no hook for one. <!-- checked: 9f8dd37 | web/src/features/gamelist/entry.ts, web/src/features/gamelist/form.ts, web/src/features/gamelist/github.ts, web/src/features/sender.ts, web/src/ui/report-dialog.ts -->
2. **Things a new field touches:** the form file; `sender.test.mjs`, which lists the form's field types and counts nine address parameters; the desktop shell's own list of allowed parameters and its 4,000-byte limit; the fixtures both sides read. <!-- checked: 9f8dd37 | web/tests/sender.test.mjs, desktop/src-tauri/src/report.rs, .github/ISSUE_TEMPLATE/game-report.yml -->
3. **A game with neither name nor number cannot be asked about**, so it cannot send a report either. The test programs need a header title. <!-- checked: 9f8dd37 | web/src/ui/report-dialog.ts -->
4. **`game-entries.md` is out of date** where it says there is no fingerprint (it says so at its top). No other difference that matters here was seen.

### The cores

5. **Unknown BIOS calls are dropped silently** on the GBA and on both DS processors (`_ => {}`). The GBA has 0x00–0x19 and 0x1F; the DS has its own list, without 0x00 SoftReset. <!-- checked: 9f8dd37 | crates/gba/src/bios/swi.rs, crates/nds/src/bios/swi.rs -->
6. **The web app never passes a BIOS**, so in the browser the built-in one always answers. With a real BIOS (`pipit-cli`), a BIOS call takes the exception and is not Pipit's to answer. <!-- checked: 9f8dd37 | web/src/ui/app.ts, crates/gba/src/memory/mod.rs -->
7. **An undefined ARM or Thumb instruction goes to a vector that hangs** in both replacement BIOSes, so the game freezes while Pipit runs on. A program may install its own handler on the DS. <!-- checked: 9f8dd37 | crates/gba/src/bios/mod.rs, crates/nds/src/bios/mod.rs, crates/arm/src/arm.rs, crates/arm/src/thumb.rs -->
8. **The Game Boy's eleven illegal opcodes are not treated as such.** D3, DB, E3, EB, E4, EC, F4 and FC do nothing; **DD, ED and FD run as `CALL nn`**, because the `5 =>` arm takes every odd `q`. Real hardware locks up. This card records them and does not change what they do; the CALL is a separate small bug. Read, not run. <!-- checked: 9f8dd37 | crates/gbc/src/cpu.rs -->
9. **An unsupported Game Boy cartridge type silently becomes "no mapper".** <!-- checked: 9f8dd37 | crates/gbc/src/cartridge.rs -->
10. **State loading replaces the whole machine** in all three cores, and rollback loads each linked console through the same `load_state`. `state_hash` is a hash of the state bytes. A `#[serde(skip)]` field adds no bytes, so old states still load and hashes do not change. <!-- checked: 9f8dd37 | crates/gba/src/lib.rs, crates/gbc/src/lib.rs, crates/nds/src/lib.rs, crates/gba/src/link.rs, crates/gbc/src/link.rs, crates/nds/src/link.rs, crates/common/src/snapshot.rs -->

### The web app

11. **A crash in play is probably not heard.** `onmessage` is `async` and has no `try` around `step()`, so a trap becomes an unhandled rejection inside the worker; fast-forward runs from a timer, where `worker.onerror` may see it but the app only shows a notice and keeps asking for frames. Read, not run. <!-- checked: 9f8dd37 | web/src/platform/worker.ts, web/src/platform/emulator-client.ts, web/src/ui/app.ts -->
12. **Saves** leave the worker at most once a second (every 60 frames) and are written by the page 500 ms later, so the page never needs the crashed core to keep a save. A save made in the last second before a crash is lost. <!-- checked: 9f8dd37 | web/src/platform/worker.ts, web/src/ui/app.ts -->

**As run (st_53b4818c), with `crash.gba` on the worker as it was:** finding 11 holds. In normal play the crash never reached the app: 148 unhandled errors in under five seconds, a still picture, "59 fps" and no notice. In fast-forward the app showed only "Uncaught RuntimeError: unreachable". The panic hook's place does reach JavaScript on this build.

## Contracts

### 1. What counts as unanswered

Record only what is listed. A read of an unmapped address, a write to an unused register and a part with nothing plugged in (link port, JOY bus, UART) are **normal answers** on real hardware too and are never recorded. "Write" below means a write of a non-zero value, so that routines which clear register ranges record nothing.

| Kind | Code | Number | Console | Recorded | Known harmless, not recorded |
|---|---|---|---|---|---|
| `bios-call` | 1 | the call's number | GBA | every number that reaches `_` | 0x1E (clear sound channels), 0x28 and 0x29 (sound driver off and on): they only serve the BIOS sound driver, which a game that needs it starts with 0x1A, and that is recorded |
| | | | DS, unit 0 = ARM9, 1 = ARM7 | every number that reaches `_`, including 0x00, 0x1D, 0x1F and the calls of the other processor | 0x08 already has its own empty arm |
| `undefined-arm`, `undefined-thumb` | 2, 3 | **always 0** | GBA, DS (by unit) | every entry into the undefined-instruction exception | none |
| `illegal-instruction` | 4 | **always 0** | Game Boy | D3 DB DD E3 E4 EB EC ED F4 FC FD | none |
| `cartridge` | 5 | header byte 0x147 | Game Boy | a type the mapper table does not handle, once at load | 0x00, 0x08, 0x09 |
| `register` | 6 | offset of the register | GBA | write to 0x002 (green swap, in I/O space) | |
| | | 0x56 | Game Boy Color | write to FF56 (infrared) with any of bits 0, 6, 7 set | a write of 0 |
| | | 0xC8 | GBA | write to 0x080000C8 on a cartridge without the clock library's `SIIRTC_V` text, so with something else on its GPIO port (gyro, rumble). *As built:* Pipit gives every cartridge a clock, so the text is what tells. A cartridge with a clock **and** a sensor (solar) is not recorded | a cartridge with the clock library |
| `save-command` | 7 | the command byte | GBA flash | a command after the unlock sequence that the chip model does not handle | |
| | | | DS card save chip | a command neither match in `backup.rs` handles | |
| `card-command` | 8 | first command byte | DS | a card command that ends in `Source::Nothing` | 0x9F (dummy, answered correctly) |
| `firmware-command` | 9 | the command byte | DS | an SPI flash command not handled | 0xAB, 0xB9 (power up and down) |
| `3d-command` | 10 | the command byte | DS | `param_count` answers `None` | 0x00 |
| `microphone` | 11 | 6 | DS | a conversion on touch-controller channel 6 | |

Codes are fixed once a report has been sent: add new ones, never renumber. A PlayStation adds its own from 32 up.

Deliberately left out of this version: other I/O registers, CP15 (cache operations are constant and harmless), code running from unmapped memory (it would cost the fetch path), tilt sensors.

**The lists are a starting point, not proof.** Each core slice runs every test ROM and homebrew program it has and lists what they record; each entry must then be either a real gap (kept) or added to the harmless column with its reason.

**GBA, as run:** all 20 programs of gba-tests, FuzzARM and armwrestler record nothing, so the GBA rows needed no further harmless entry. They are test programs; no commercial game was run.

**Game Boy and DS, as run (st_ed11a5c1):** nothing is listed by Blargg's tests, all of mooneye's, the acid2 tests, every rockwrestler page, GodMode9i, WordleDS or the 44 Nitro Engine examples (the DS homebrew also with some keys and the pen), so these rows needed no further harmless entry either. No commercial game was run.

**Game Boy and DS, as built:**

- *3D commands.* The FIFO cannot tell how many parameters an unknown command has, so the words after one may be parameters read as commands, which are pieces of the game. Only the first unknown number from the FIFO is kept (it still counts up); a command port names its command by its address and is always kept. Writing 0 to a port that does not exist is not recorded, like clearing registers.
- *Units.* A card or save command carries the processor that sent it; firmware and microphone are always the ARM7's, 3D the ARM9's.
- *Infrared on the Color.* A program that writes to (DE) without setting DE first hits FF56, where the boot leaves DE, and is listed.
- *Not listed:* the commands of the infrared controller on DS cards whose code starts with I (all but 00h and 08h are ignored), because it is not the save chip. A candidate for a later kind.

**The number is never an instruction.** An undefined or illegal opcode is a piece of the game, so those kinds always carry 0, and no program counter or address in the game is kept. A BIOS call's number, a command byte and a register offset name the request itself and are what the card allows.

### 2. The record

`crates/common/src/unanswered.rs`, type `Unanswered` (not "Report": `Entry`'s list type and `ps1::report` already use that word).

- A boxed `[u32; 2 + 3 * 32]`: `[0]` entries used, `[1]` requests that did not fit (saturating), then per entry `kind | unit << 8`, `number`, `count` (saturating at `u32::MAX`).
- `note(kind, unit, number)`: find the same kind, unit and number and add one; else append; else add one to `[1]`. A linear search, only on paths that were already doing nothing.
- A `quiet` flag: while set, a new entry is added with count 1 and an existing count does not grow. `Emulator::run_frame_silent` sets it, so frames run again after a rollback are not counted twice, and a request that only happens with the corrected keys is still listed. A request from a wrongly guessed frame stays listed; that is accepted.
- No console knowledge in the type. Names live in one TypeScript table (and a small one in `pipit-cli`); an unknown code shows as `kind-<n>`.

### 3. Where it lives

- A `#[serde(skip)]` field on each console's bus. So it is not in save states or `state_hash`, and state formats keep their version.
- `load_state` swaps the running machine's box into the restored one, as it does the ROM. The block keeps its address.
- `Emulator::new`/`linked` gives an empty one: it starts empty with each game and with each link session.
- Linked consoles each have their own; the report uses the local player's.
- DS: one record on the shared bus, the unit saying which processor.
- `crates/arm` gets `fn undefined(&mut self, thumb: bool) {}` on its `Bus` trait, with an empty default, called by both undefined paths.
- A user's BIOS (command line only) changes nothing but that BIOS calls are not recorded.

### 4. How it outlives a crash or a freeze

**Reading.** `Emulator::unanswered_ptr()` and `unanswered_len()` give the local console's block; the worker asks once after `load` and then reads WebAssembly memory directly (a new view each time, as memory can grow). Direct reading works after a trap, when a method call on the `Emulator` may not, and catches a request made in the very frame that crashed.

**Sending it up.** The worker posts `{ type: "record", entries, more }` when a new entry appears (compare `[0]` and `[1]` after each frame), about once a second when only counts changed, and on `pause` (so the window shows current numbers).

**Crash.** `try`/`catch` around the body of `onmessage` and of the fast-forward burst, plus `self.onerror` and `unhandledrejection`. On the first failure the worker reads the block, posts `{ type: "crashed", record, at }` and ignores everything after. The wasm crate sets a panic hook that hands the location (never the message or payload) to the worker before the abort. `at` is kept only if it matches a path inside `crates/` ending `.rs`, with `\` turned into `/`, plus the line; anything else (a dependency's path holds the build machine's folders) becomes "outside Pipit's own code". A trap without a panic (out of memory) has no place.

**Freeze.** If the game should be running, the page is visible and no frame has arrived for 5 seconds after `loaded`, the page declares "froze", uses the last record it was posted, and ends the worker. Reset the timer on pause, visibility change and load.

**After either.** `EmulatorClient` ends the worker, starts a new one with the same handlers and settings, stops the pacer, resolves any waiting save request, ends a link session, returns to the library and says: "The game stopped: Pipit's emulator crashed. Your save is as the game last wrote it. 'Does this game work?' can send a report." Never call `requestSave` on the dead worker and never write anything taken from it except the record.

*As built:* `EmulatorClient` emits `stopped`; the types are in `web/src/features/gamelist/run.ts`, where a crash's `at` is `"crates/...:line"`, `"outside"` or null (place unknown). A frame counts as owed only once it was asked for, so waiting for a partner is not a freeze; nor is a game that never finishes loading, which is not noticed.

**Kept.** The page stores two small rows per game in the existing `settings` store (no database version change): the last run, and the last run that ended in a crash or freeze. Each holds the entries, `more`, the stop, the Pipit version and whether it was a linked game. A new run replaces the first; only a new stop replaces the second. Both go when the game is removed. *As built:* `storage.putRun` and `storage.getRuns`, keys `run:<id>` and `stopped-run:<id>`; the running game's is `App.run`. Written when the record changes and at a stop, so it also survives a reload.

**Which one is reported.** Running game: the live one. Library card: for **Crashed**, the last stopped run if it was made by this Pipit version, else the last run; for **No**, the last run. When a stored run is used, the entry's `version` is that run's version, which is what `Entry.version` means. With no stored run, the report says so.

### 5. The report's text

A pure module, `web/src/features/gamelist/report.ts`: run (or none) in, text out. Printable ASCII and line breaks only, built from numbers, the kind table, the fixed phrases below and the checked source place. It takes no file name, title, path or byte array as input.

```
Pipit report 1
Stopped: Pipit crashed at crates/gba/src/dma.rs:120
Played: alone
Unanswered requests: 2
bios-call 0x2A x1
undefined-thumb x3
```

- `Stopped:` one of `no, Pipit kept running` / `Pipit crashed at <place>` / `Pipit crashed outside its own code` / `Pipit crashed, place unknown` / `Pipit stopped answering`.
- `Played:` `alone` / `linked`.
- `Unanswered requests:` the number of entries, or `none`. With no stored run the whole report is the first line and `No record: the game has not been played since Pipit started keeping one.`
- One line per entry: kind, number (`0x` and at least two hex digits; left out for the kinds that are always 0), `(ARM7)`/`(ARM9)` on a DS, `x<count>`.
- Order, most useful first: `cartridge`, `bios-call`, `undefined-*` and `illegal-instruction`, `card-command`, `save-command`, `3d-command`, `firmware-command`, `register`, `microphone`; within a kind, higher count first.
- Last lines when they apply: `(<n> more did not fit the record)`, `(<n> lines left out to fit the address)`.

### 6. Entry, form and address

- `Entry` gains `report: string`, optional in like `line`: missing means empty. `parseEntry` keeps only printable ASCII and `\n`, at most 1,500 characters, and empties it when the answer is `yes`. A report that is not a string, or too long, is **emptied, not malformed**: someone editing it must not lose their answer. `schema` stays 1.
- `FIELDS` gains `{ id: "report", heading: "Pipit report" }` **between `answer` and `line`**. The form gets a `textarea`, `render: text`, not required, description "Filled in by Pipit after No or Crashed. Leave it empty otherwise."
- The desktop shell's `FIELDS` gains `report`. Its ignored test for a long address is run again with 4,000 characters (2,918 were tried).
- **Limits stay:** 4,000 characters, 6,000 once wrapped for sign-in. The longest entry without a report uses 2,922 and 4,823, so a worst case still has about 1,000 for the report, and a usual entry (about 500) leaves about 3,000. `github.ts` fits the report while it builds the entry (so `preview` and the address cannot differ): drop request lines from the end until both limits hold, then add the "left out" line. The first four lines are never cut; the player's line, name and number are never cut for a report.
- An entry without a report gives the same address as today.

*As built (st_7f54b526):* `Entry.report` is optional and **absent**, never empty, when there is none, so an entry without a report is the same object as before. The text comes from `problemReport(console, run)` in `report.ts`; `fitReport` there cuts it twice, by the builder to 1,500 characters (32 of the longest lines are more) and by `github.ts` to the address, adding the two counts up. Kinds without a name come last and so are cut first; a unit of a console without names for them shows as `(unit <n>)`. The three addresses of `entry-addresses.json` from before are unchanged; the fourth, the longest entry with 32 short requests, is 3,755 characters and 5,908 wrapped, with nothing cut. The desktop shell's ignored browser test was not run again.

### 7. Reading a form back (changes F-363)

GitHub writes every field's heading, with `_No response_` for an empty one, so **every** entry sent after this change has `### Pipit report`, Yes answers included. A reader that expects `In your own words` right after `Does it work?` would take the report as part of the answer and reject the entry.

Rule: find `Does it work?`, then the first `In your own words` after it; look for `Pipit report` **only between the two**. If found, the answer ends there and the report is the text up to the player's line; if not (older entries), the answer ends at the line's heading. `_No response_` means empty; remove one surrounding code fence. The list and the lights ignore the report. The published list should not carry it.

F-363's reader (`web/src/features/gamelist/issue.ts`, reported written in that card's session while this note was being written) was not readable from here, so how it treats the new heading is unknown. *Read since (st_7f54b526):* it follows the rule above, with tests for a body with and without the report, and needs no change. Whichever of the two lands second checks it: a body with the report and an older body without it must both give the same entry, with a test for each.

### 8. The window

- Step 1: when **No** or **Crashed** is picked, a second button, **Send a report**, shows beside **Next**. With Yes, or nothing picked, it is hidden. Next behaves as today.
- **Send a report** opens the same review step with the "Pipit report" field filled in, above it "This says what Pipit could not do. It holds no part of the game or your save." and the same **Open on GitHub** button and sender. Nothing goes out before that click.
- The player's line is the one of step 1; **Back** returns to it. Going back and picking Yes removes the report, because the entry is rebuilt at each click.
- The report is shown whole, with `white-space: pre-wrap`, as text, never HTML. "Nothing else is sent: no game, no save, no file name." stays true.
- The window is given the game and, for it alone, its run (by library id), so one game's record cannot appear in another's report.
- The `unknown` step is unchanged.

*As built (st_3398a9bb):* the sentence above the fields says in plain words when Pipit noted nothing, or has no record of the game yet. The window asks `App.runToReport` for the run at the click, so a running game's is the current one. `scripts/game-report-web.mjs` checks all of this with the homemade programs, also in CI.

### 9. Test programs

`node scripts/make-report-roms.mjs` writes tiny programs, hand-encoded by us, into `build/report-roms/` (ignored by git; no toolchain). Each shows a plain colour so it is visibly running. Louis runs that one command and adds a file to the library. Rust tests build the same instructions themselves, as they cannot depend on Node.

| File | Title | Does | Record expected |
|---|---|---|---|
| `ask.gba` | `PIPIT ASK` | BIOS call 0x2A once (ARM state: `swi 0x2A0000`), writes 1 to 0x04000002, loops | `bios-call 0x2A x1`, `register 0x02 x1` |
| `normal.gba` | `PIPIT OK` | waits for VBlank by a BIOS call, forever | none |
| `crash.gba` | `PIPIT CRASH` | as `ask.gba` | the same, then a crash |
| `ask.gbc`, `normal.gbc`, `crash.gbc` | same | opcode D3 once and FF56 = 0xC0; a plain loop | `illegal-instruction x1`, `register 0x56 x1`; none |
| `ask.nds`, `normal.nds`, `crash.nds` | same | ARM9 BIOS call 0x1D once; both processors loop | `bios-call 0x1D (ARM9) x1`; none |

**The crash is deliberate**, because no program can be relied on to crash a correct core and a real bug used as a test would disappear when fixed: after 120 frames of a game whose header title is exactly `PIPIT CRASH`, the worker calls a wasm export, `crash_for_test()`, which panics inside the normal frame path. Nothing else triggers it.

## Acceptance criteria per slice

### Record, GBA (st_cff4f824)

- Contract 2 and 3, the GBA rows of contract 1, the undefined paths of `crates/arm`, the wasm pointer and `quiet`, `pipit-cli run` printing a non-empty record.
- Tests: `ask` records its two, `normal` nothing; 100 different requests leave 32 entries and a count of the rest; counts saturate; a state from before the change loads; state bytes and `state_hash` are equal with and without entries; loading a state keeps the record; a quiet re-run does not raise a count.
- The list of what every GBA test ROM records, each explained. Existing tests pass; speed before and after from the same command.

### Record, Game Boy and DS (st_ed11a5c1)

- Their rows of contract 1. No behaviour change: DD, ED and FD still do what they did.
- The same tests per core with its own programs; the recorded list for every test ROM, homebrew and Nitro Engine example, each explained; `rockwrestler.mjs` unchanged.

### How the game stopped (st_53b4818c)

- Contract 4. First reproduce finding 11 with the crash program.
- A browser check: after `crash`, the stored stopped run has the record and a place beginning `crates/`, the save is byte-for-byte unchanged, another game starts without a reload; a normal game stores no stop. A freeze is tested by a worker that stops answering (a test hook), and a hidden page or a paused game never counts as frozen.
- `smoke-web.mjs` passes.

### The report (st_7f54b526)

- Contracts 5, 6 and the form. `npm test`: none, many and no-run records; each stop; every cap; longest name, number, version and 200-emoji line with a full record stays within 4,000 and 6,000 and says what was left out; `preview` equals the address; an entry without a report gives today's address; a Yes answer drops a report; an unknown console id and an unknown kind are printed by the report builder (`parseEntry` still refuses unknown consoles until F-358 adds one); the light is the same with and without; extra keys (file name, path, save, BIOS, bytes) reach neither text nor address.
- Rust: the shell accepts the new parameter; the shared fixture is updated.

### The window (st_3398a9bb)

- Contract 8. The browser check of the card: `ask` shows its requests, `normal` shows `none`, the report is there after `crash`, no network request before the click (recorded `window.open`, nothing sent), shown text equal to the address's, no button after Yes, both entry points, phone width, fullscreen, keyboard. `smoke-web.mjs` and the existing report check pass.

### Documentation and review (st_583f8108, st_faa65b65)

- As their items say; also `docs/research/game-report-sending.md` contract 1 and 4 and `docs/game-list.md` get the eighth field.

## Uncertainties

- The design was written without running anything. *Settled since:* finding 11 was reproduced (see its "As run" note). That DD, ED and FD run as `CALL` (finding 8) is still from reading only.
- *Settled:* the panic hook's place does reach JavaScript on this build (`panic = "abort"`, wasm32).
- *Settled for test programs:* what the test ROMs and homebrew record is in the "As run" notes under contract 1: nothing, so no row needed a further harmless entry. No commercial game was run.
- Whether GitHub fills a `textarea` with `render` from the address is still untried (F-361's open point). If it does not, the report is lost on the way: the human check after the push must look for it.
- The GBA sound-driver reasoning for 0x1E, 0x28 and 0x29 is from GBATEK's call list as I know it, not re-read for this note.
- Browser and system are not in the report. They would help with a crash, but they are about the player, not the game: ask Louis before adding them.

## Recommendations

1. **F-363 has a note** about contract 7. The report slice (st_7f54b526) checks F-363's `issue.ts` against it, and changes it there if F-363 has landed.
2. Build the slices in the card's order; contract 1's table and contract 2's layout come first.
3. Send no real entry with a report before F-363 reads the new heading.
4. Separately from this card, file the small Game Boy bug: DD, ED and FD run as CALL (finding 8).

## Sources

The code at the commit stamped above, `game-entries.md` and `game-report-sending.md`. No outside page was read for this note; GitHub's limits and form behaviour are those recorded in `game-report-sending.md`.
