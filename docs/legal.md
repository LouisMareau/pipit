# Legal notes

This page says how Pipit is made and where its lines are. It is not legal advice.

Pipit is not connected to, affiliated with or endorsed by Nintendo or Sony.

## What Pipit is written from

Not everything comes from public documentation. Every source found for the emulator cores, their tests and their scripts is listed in [sources.md](sources.md), with what was taken from it and what could not be established.

- **Documentation:** GBATEK, Pan Docs and ARM's manuals. GBATEK states no licence in the part that was read.
- **Test programs:** published by their makers. Most state an open licence; three state none. They are downloaded for testing and are not part of Pipit.
- **Another emulator's behaviour:** where documentation is ambiguous, Pipit follows what mGBA does.
- **A driver inside games:** the Wireless Adapter is built to what the `librfu` driver shipped in games expects. The only public copy of it that was found is in a decompilation of a commercial game.
- **A decompilation and a homebrew library:** two tests of the cartridge and DS clocks say they imitate `siirtc.c`, from a game decompilation, and libnds.
- **Unnamed sources:** the list of which DS games use which save chip names no source, and neither do the "published notes" used for the Wireless Adapter.

## BIOS

- **Pipit contains no Nintendo or Sony BIOS.** It ships its own replacements. The PlayStation's is described [below](#how-the-bios-was-made).
- **GBA:** the BIOS functions are written in Rust. A small built-in image holds the exception vectors, a reset stub, the interrupt dispatcher and one data word that games can read back. The code explains each word of the dispatcher by what software can observe, by compatibility, or as Pipit's own choice. Where the documented behaviour leaves only one possible instruction, a BIOS that games work with has that instruction too.
- **DS:** the stand-ins are built by the code, and their functions are written in Rust.
- **Your own GBA BIOS:** the app has no way to load one. The command-line tool accepts one, from your own console, with `--bios`.

## The DS core and game cartridges

This is what the code does, from reading it. No legal conclusion is drawn, and nothing below was tested by running it.

- The DS core has no decryption code (no KEY1, KEY2 or Blowfish), and a search of the code found no console key or key table.
- The emulated cartridge answers three commands: reading the game and two forms of asking for the chip's id.
- A game is always started directly from its header. A game file whose secure area is still encrypted is copied as it is: nothing detects or decrypts it, and what then happens has not been tried.
- Neither the app nor the command-line tool passes a DS BIOS file to the core. The command-line tool's `--bios` option is ignored for DS games.
- Pipit has its own firmware image, made from values in the code. You may use the firmware from your own DS instead. The core reads your user settings and the wireless address from it, and games can read and write it as they would on the console. No key is read from it.

## PlayStation (in progress)

The processor, memory transfers, timers, drawing, the controller port, memory cards and a BIOS of Pipit's own exist, enough to run small programs from the web app or the command line. Games do not run.

- **No BIOS file needed.** Programs start on Pipit's own BIOS. You may set a BIOS file of your own instead. Pipit never requires, includes or links to one. In the web app it stays in your browser's storage and is in no export. A save state made with it can hold parts of it. This option has been tried with made-up files only, never with a real BIOS.
- **No programs included.** You add your own. A free demo that the [build page](getting-started.md#playstation-add-a-program-and-watch-it-draw) names states no licence that was seen, so it is not part of Pipit.
- **Documentation:** the main source is psx-spx. It says itself that part of it comes from Sony's confidential material. Pipit takes facts from it, never its text.
- **Test scaffolding:** some test programs still run on a stand-in that answers a few BIOS calls. It is not the BIOS, the web app does not use it, and the BIOS's writers were told not to read it.

### How the BIOS was made

Pipit's PlayStation BIOS was **independently written, with recorded sources**, by three separate roles, each filled by AI models:

- A **describer** wrote numbered facts in its own words, each with its source ([the fact files](ps1-bios/README.md#the-facts)). No code. None of the facts is confirmed on a console yet.
- **Writers** wrote the code from those facts, the processor's manual and Pipit's own code, several of them one after another, each new to the BIOS. None was given Sony's BIOS, a disassembly of it or the source of another BIOS. Where a fact says `unknown`, the writer chose the plainest harmless behaviour, and the code and the record mark it as Pipit's own choice.
- **Checkers** that had written no facts and no BIOS code compared the result with OpenBIOS, PCSX-Redux, Mednafen (with Beetle PSX) and DuckStation. The answer was `fine`: for each of the 166 routine records, and in the two checks of other PlayStation files recorded in [provenance/ps1-checks.md](provenance/ps1-checks.md).

What this does and does not show:

- **The writers were kept apart by instructions, not by a technical barrier.** The tool that runs them handed each writer shared material it was meant not to have, such as the task card's notes and results, note titles and team chat, and some writers saw the titles of recent changes. Each [record](provenance/ps1-bios/) says what was seen and that none of it was acted on.
- **A `fine` is one checker's answer on one version.** It is not proof and not a legal conclusion. The first check was on commit `bd47c7e29e735501e751d7389f61f01b9689deaf`. The second, on commit `20cec77670f967f5b1ddf053b7bea9c4df41cdca`, covered files that include the web app's PlayStation parts and test programs. Each check covers only the files it lists, as they were at that commit.
- **Training:** what an AI model saw during its training cannot be checked. The rules controlled what each role was given, not what it may remember.
- **Records:** [the rules](ps1-bios/rules.md), the record of each routine, the prompts and [the decisions people made](provenance/decisions.md) are in [provenance/](provenance/README.md).

## Your games and files

- **No games are distributed.** Use your own games: the app only opens files you already have.
- **Your files stay on your device unless you share them.** Sending a game to another device copies what you choose, the game and its save. Playing together shares your save with the other players. The connection is encrypted and goes from one device to the other, or through a relay when a direct connection is not possible.
- **An answer about a game is sent only if you send it.** "Does this game work?" lets you answer for a Game Boy (Color), Game Boy Advance or DS game, shows you what would go out, and opens it as a filled-in entry on Pipit's public GitHub page. [What an entry holds](#what-an-entry-holds) says what is in it.
- **Other programs are yours.** The Other tab (desktop app) starts programs you have installed, such as Pokémon Infinite Fusion 2, from the folder you point at. Pipit bundles none of them, downloads none of them and copies nothing out of their folders; it only reads enough to recognise the game and then starts the program you already have. The one exception to "copies nothing" is your own save files of Pokémon Infinite Fusion 2: to open the save you pick, Pipit copies them to a backup folder and moves the others aside for the length of a run, both inside Pipit's own data folder, then moves them back. It never edits, uploads or deletes a save.

## What an entry holds

| Field | What it is |
|-------|------------|
| Console | Game Boy / Color, Game Boy Advance or DS |
| Game name | The name inside the game's header, not the file's name |
| Game number | The number from the header, when it has one |
| File fingerprint | A short code of 12 characters worked out from the game's file, to tell a ROM hack from the original |
| Pipit version | The build of Pipit you played in |
| Does it work? | Yes, No or Crashed |
| In your own words | One line you may add, up to 200 characters |

The entry also gets a title made from the name, number, console and answer.

- **It is public.** GitHub shows your account name with the entry, and when it was sent. You need a free GitHub account.
- **What the fingerprint says.** It is the start of the file's SHA-1 checksum, worked out on your device. The game cannot be rebuilt from it. The same file gives everyone the same one, so somebody with that file, or with a list of checksums, can tell which exact file you played.
- **When it leaves your device.** Opening the question and reading the preview send nothing. Pressing **Open on GitHub** opens a page whose address holds the entry, so GitHub receives those words at that moment. The entry is published only when you submit it on GitHub.
- **Never in an entry:** a game, a save, a BIOS or firmware file, or a file's name or folder. Your own line is sent as you wrote it (tidied to one line and cut at 200 characters), so put in it only what you want others to read.
- **Entries that ask for games, or link to them, are removed.**

## Names and demos

- **No trademarks.** The name, icon, screenshots and store listings avoid "Nintendo", "Game Boy", "Sony", "PlayStation" and their logos. Consoles are named in plain text only.
- **Homebrew only in demos.** Any bundled demo content must be homebrew with a licence that permits redistribution.
