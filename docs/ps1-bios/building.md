# PlayStation BIOS: how it is built

The BIOS is a program for the console's own processor, kept in its ROM, with Rust behind it for the slow parts. The console starts in the ROM, and the ROM loads the player's program, enters it and answers its requests. What it does not know, the disc's services among it, goes to the log.

This page is for whoever writes the BIOS, and may be read by them. [The rules](rules.md) come first.

## The files

| File in `crates/ps1/src/bios/` | Holds | Who changes it |
|------|-------|----------------|
| `program.rs`, `program/` | the program in the ROM, a file for each area | the BIOS's writer |
| `parts.rs`, `parts/` | the slow parts, in Rust | the BIOS's writer |
| `asm.rs` | the assembler | anyone; the writer may add instructions |
| `host.rs` | what the console does for the BIOS: hands over the program, stops, shows text | not the writer: ask for what is missing |
| `mod.rs` | the ROM image and the seam | not the writer |

`crates/ps1/src/standin.rs` is test scaffolding. **The BIOS's writer does not read it.**

## Building and running

There is nothing to install. The program is written as calls of the assembler and put together each time a console is made, so the pinned Rust version builds it on Windows, on Linux and for the web alike. No image is kept in the project and CI needs no extra step.

- `Ps1::with_bios(program)` is a console that starts on the BIOS. `Ps1::new(program)` still uses the scaffolding.
- `cargo test -p pipit-ps1 bios` runs the tests in `bios/`.
- A mistake the assembler can see, such as a label nobody placed, is a panic when the console is made, so every test finds it.

```rust
let mut a = Assembler::new(0x8000_0500); // the address the code runs at
a.la(T0, "lamp");
a.lw(V0, 0, T0);
a.jr(RA);
a.nop(); // the instruction behind a jump always runs
a.label("lamp");
a.word(1);
let words = a.finish();
```

This is an invented example. Code that is to run in RAM is assembled for its address there, put into the ROM as data and copied at the start.

## The seam

`a.seam(service)` puts a `break` with a number of Pipit's own into the program. When it runs in the ROM, on a console with this BIOS, Rust does the service and the program goes on behind it. Anywhere else it is an ordinary `break` exception. So code copied to RAM jumps into the ROM for a service. It cannot stand behind a branch or jump.

Arguments are in R4 to R7 and the result in R2, unless the service says otherwise.

| Service | What it does |
|---------|--------------|
| `host::LOAD_PROGRAM` | copies the player's program into RAM and bytes `10h` to `4Bh` of its header to the address in R4. R2 is 1, or 0 when there is no program or R4 is not in RAM. It clears nothing, sets no register and leaves the instruction cache as it is |
| `host::STOP` | ends the run. R4: 0 the program returned; 1 it ended itself, exit code in R5; 2 the exception that the processor's registers describe; 3 it cannot go on without function R6 of the table at address R5 |
| `host::TEXT` | shows the character in R4 to whoever runs the console. It is Pipit's own window into a program, not a device the program can see |
| `host::UNKNOWN` | logs a request the BIOS does not know. R8 is the address asked through (`A0h`, `B0h` or `C0h`, 0 for a system call), R9 the number; R4 to R7 are left as the program set them. It changes no register. `Ps1::unknown_requests` gives the log: each request once, with how often it came and its first arguments |

Numbers from `FIRST_PART` (`10h`) to `FEh` are free for the slow parts.

### Rules for a slow part

1. **It remembers nothing in Rust.** All it needs to go on is in the console's RAM and registers. That is what keeps save states complete.
2. **It never waits.** Waiting for a device or an interrupt is a loop in the program.
3. **It takes at most `MOST_CYCLES`,** and returns how many cycles it took. A longer job is a loop in the program that calls the part for one piece after another. Otherwise interrupts come late and in a heap.
4. **It reaches memory through `Bus`,** and writes RAM only with `write_ram`.
5. The number of cycles is a fact, or a choice marked as one in a comment.

## The controller port and memory cards

The hardware is built, from `PSF-3001` to `PSF-3012`, `PSF-3101` to `PSF-3104` and `PSF-4001` to `PSF-4007`: `crates/ps1/src/sio.rs` is the port and the digital pad, `card.rs` the memory card. A program reaches them through the registers from `1F801040h` on and interrupt 7, as on a console. A new console has a pad and an empty, formatted card in the first slot and nothing in the second. For tests, `Ps1::set_keys`, `plug_pad` and `insert_card` change that, `save_data` gives the first card's bytes and `load_save_data` puts them into another console.

## Save states

A state is refused when the BIOS differs in a single byte from the one it was saved with, so a change to the BIOS needs no new state version. Its data in RAM and its registers are in the state already.

## Test programs

Fetched test programs are run and never read. The build script and the test that runs them are set up by someone else, so that the writer never has to open the place they come from.

- Their results are in `tests/expectations/ps1.txt`. Better ones are recorded with `PIPIT_RECORD=1 cargo test -p pipit-ps1`; a worse one fails.
- **The facts win over a test program.** One that fails is no reason to change code unless a fact says so. If it shows that a fact is missing, ask for the fact, and give only the name of the case.
- A failing line gets a reason: the fact number that is `unknown`, or what is not built. A failure is no reason to change [an own choice](rules.md#where-a-fact-says-unknown) either: the test's answer is not a fact.

## Records before the change has landed

The code is checked before it has a commit in the project's history. Until then a record's "Commit" says `not landed`, followed by `git hash-object <file>` for each file of the routine. The same number later shows that the checked file is the one in the commit.
