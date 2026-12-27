# Tests

| Path | What it holds |
|------|---------------|
| `roms/` | Open-source test ROM suites, cloned by `scripts/fetch-test-roms.sh`, and the PlayStation test files in `roms/ps1/` (see below). Gitignored. |
| `expectations/` | The recorded results of the PlayStation tests (`ps1.txt`) and the code that compares a run with them (`ps1.rs`). |
| `../crates/gba/tests/` | Rust integration tests that run the ROMs headless through `pipit-gba`. |

Game ROMs are never part of the repository. To check a real game, run it with
`pipit-cli` and compare against a reference emulator by hand.

The DS core is checked with RockPolish's rockwrestler (`roms/nds/`): `node
scripts/rockwrestler.mjs` drives its menu headless and reports every sub-test.
Two homebrew titles serve as eyeball tests of the 2D engines: `pipit run
tests/roms/nds/GodMode9i.nds --frames 300 --screenshot build/nds/gm9i.png` shows
its console on both screens, and the same with `WordleDS.nds` its how-to-play
screens (a BlocksDS build, so it also exercises the cothread scheduler). The 3D
engine is eyeballed with the 44 Nitro Engine examples (`roms/nds/nitro-engine/`):
`node scripts/nitro-engine.mjs` runs them all and screenshots each into `build/nds/ne/`.
Two consoles within wireless range are checked by `crates/nds/tests/wireless.rs` (a
data frame, then a host command with its reply and acknowledgement), and `pipit link
a.nds b.nds --frames 120 --check-rollback 30` runs a pair in lockstep and proves their
states restore exactly. The GBA slot is covered by `crates/nds/tests/slot2.rs`: a
cartridge's header and Flash chip, which CPU owns the slot, the Rumble Pak, an
empty slot, and a save state keeping the cartridge. The save chips' protocols,
the games table and the firmware's user settings have unit tests in
`backup.rs`, `savedb.rs` and `firmware.rs`.

Run everything with:

```bash
cargo test --workspace
```

## PlayStation

This first stage runs free test programs that check the processor and print what they found. It shows no pictures, plays no sound, reads no discs and runs no games.

### Get the test files

Run these from the repository root. Nothing they fetch is committed.

**The test programs** (`cpu`, `load-delay` and `icache`, from nugget) have to be built, on Linux or in WSL, with `git`, `make` and Ubuntu's `g++-mipsel-linux-gnu`. From a Windows terminal with WSL Ubuntu:

```bash
wsl sudo apt-get install g++-mipsel-linux-gnu make git   # once
wsl sh scripts/build-ps1-tests.sh
```

On Linux, or inside WSL, leave out the `wsl`. The programs land in `tests/roms/ps1/nugget/`. CI also keeps the ones it built: the `ps1-tests` download on a run's page, to be unpacked into that folder. In a git worktree made by Windows, the script builds the programs under WSL but its last check stops with a git error.

nugget's repository also holds the source of a BIOS, which must never reach this folder. The script therefore checks out only the files it needs, outside the project, and copies in only the finished programs. Never clone nugget inside the project. `sh scripts/check-no-bios-source.sh` checks the folder, and both scripts run it at the end.

**The processor test data** (SingleStepTests r3000) is a download:

```bash
sh scripts/fetch-ps1-tests.sh
```

### Run one program

```bash
cargo run --release -p pipit-cli -- exe tests/roms/ps1/nugget/cpu.ps-exe
```

It prints the program's own text, then one line with the result. Replace `cpu` with `load-delay` or `icache` for the others. As recorded today:

| Program | Last lines | Exit code |
|---------|------------|-----------|
| `cpu` | `Result: PASS, 23 of 23` | 0 |
| `load-delay` | `Result: PASS, 8 of 8` | 0 |
| `icache` | `Result: FAIL, 19 of 24`, then the five failed cases | 1 |

The five `icache` failures are expected: they need graphics, the video decoder, the disc drive, sound and a cartridge ROM with its timer, none of which is built. `Result: no test result: …` (exit code 2) means the program printed no usable summary; the line says how it stopped.

Options: `--max-instructions N` (default 300,000,000), `--raw` (keep the colour codes in the text), `--regs` (registers at the end), `--trace N` with `--trace-skip M` (print instructions as they run).

### Run the tests

```bash
cargo test --release -p pipit-mips -p pipit-ps1
```

A test whose files are missing is skipped. With `PIPIT_REQUIRE_PS1_TESTS=1`, as in CI, it fails instead.

| Test | What it checks |
|------|----------------|
| `crates/mips/tests/r3000.rs` | SingleStepTests r3000: 1,000 cases for each of 55 instructions |
| `crates/mips/tests/processor.rs` | Delays, exceptions, interrupts, the cache and coprocessors, in cases written from the documents |
| `crates/ps1/tests/nugget.rs` | Every case the three programs report |
| `crates/ps1/tests/console.rs` | The console around the processor, including that a restored save state continues identically |
| `crates/ps1/tests/compare.rs` | That two runs can be compared step by step and the first difference is named |

### The recorded results

`tests/expectations/ps1.txt` holds what every r3000 instruction and every program case does today. A run fails when a result gets worse, when it gets better and the file does not say so, and when a recorded test does not run or a new one is not recorded. To write down better and new results (PowerShell):

```powershell
$env:PIPIT_RECORD = 1
cargo test --release -p pipit-mips -p pipit-ps1
Remove-Item Env:PIPIT_RECORD
```

In a Linux shell: `PIPIT_RECORD=1 cargo test --release -p pipit-mips -p pipit-ps1`.

Recording refuses anything worse: only an edit by hand lowers a result. Every result that is not perfect needs a reason at the end of its line, so a new failure makes the run fail until you write one.

### What these tests do not prove

- **SingleStepTests r3000 comes from another emulator** (ares), not from a console. Passing it means Pipit agrees with that emulator. It has no coprocessor, interrupt, bus error or cache cases.
- **Nothing was run on a console by this project.** The nugget programs expect what their authors measured on consoles, and only for the cases they contain.
- **Timing is not proven.** Some memory costs in `crates/ps1/src/memory.rs` are placeholders.
- **The devices are stand-ins.** Apart from the interrupt controller and one DMA channel, unbuilt hardware answers with fixed values, and the few BIOS calls the programs make are answered by test scaffolding (`crates/ps1/src/standin.rs`), not by a BIOS.
- **The comparison of two runs has no second backend yet.** It is tested with the interpreter against itself and against a deliberately faulty copy.
