# PlayStation BIOS: rules

Pipit writes its own PlayStation BIOS. [How it is built](building.md) has a page of its own. These rules say who does what, who may read what, how a fact is written and what is recorded, so that anyone can see how the BIOS was made.

Pipit calls the result **independently written, with recorded sources**. These rules and records show the care taken. They cannot prove what an AI model saw in its training, and they are not a legal conclusion.

This page builds on [the sources](../sources.md) and [the provenance records](../provenance/README.md). The checker's work is described in `checking.md`, in this folder.

## Roles

| Role | Does | Never does |
|------|------|------------|
| **Describer** | reads the source and writes numbered facts in their own words | writes BIOS code |
| **Writer** | writes BIOS code and Pipit's own tests from the facts | writes or checks facts, or reads anything listed as kept out below |
| **Checker** | compares the writer's code with OpenBIOS and other emulators | writes facts for the routine being checked, or writes BIOS code |

- "Never writes BIOS code" is for good: whoever has once written or checked a fact does not write BIOS code later, on any card.
- Whoever has been given the `D:\Brainstorm` folder, on any card, is treated as having read it and is not a writer.
- A role belongs to a resident, not to a run. A resident keeps memory from one run to the next.

## Who may read what

| | Describer | Writer | Checker |
|---|---|---|---|
| The fact files | writes | reads | reads |
| The processor manual | reads | reads | reads |
| Pipit's code | reads | reads and writes | reads |
| psx-spx `stable` | reads | no | reads |
| OpenBIOS and other emulators' source | no | no | reads, for comparison only |
| Disassemblies of Sony's BIOS, leaked development kits | no | no | no |

The describer does not read OpenBIOS source either.

### What the writer is given

1. The fact files, `docs/ps1-bios/facts-*.md`.
2. The processor manual: the two IDT documents listed in [the sources](../sources.md#idt-mips-microprocessor-family-software-developers-guide), as local files. Whoever starts the run says where they are.
3. Pipit's code and its own tests, except `crates/ps1/src/standin.rs`, which is test scaffolding.
4. [The writer's prompt](../provenance/prompts/ps1-bios-writer.md), and the fact numbers for the routine.

`docs/ps1-bios/README.md`, [`building.md`](building.md) and this page are instructions, not material about any BIOS, and the writer may read them.

### What is kept out of a writer run

- The web: no search and no page fetch, not even to psx-spx or the manual's site.
- `docs/research/`.
- Cards other than the writer's own, and the board's listing of them.
- The vault: notes, logs, decisions and sessions, and searches of them.
- Room chat with a describer or a checker.
- Memory: the collective memory, this project's memory, and any memory kept by the tool that runs the model.
- `D:\Brainstorm` and everything in it.
- Test programs' source and descriptions. A writer may run a fetched test program and read its output.
- Git history: `git log`, `git show` and old versions can bring back any of the above.
- Another emulator's or BIOS's source or files, wherever they are on the machine.

A player's BIOS file or a console dump is never given to a writer.

### How a writer run is started in Workspace

1. Work on the BIOS card, never on the card that holds the facts and the checking.
2. Choose a writer who has held no facts or checking item and has never been given `D:\Brainstorm`. A newly recruited resident is the safest choice.
3. Before assigning, read the BIOS card's description, notes, results and attached folders. `D:\Brainstorm` must not be attached, and nothing on the card may say how a BIOS is built inside.
4. The item's text names the prompt file and the fact numbers, and nothing else about the routine.
5. The writer works in a session room with no describer or checker in it.
6. A missing fact reaches the describer as a question. The answer reaches the writer only as a new or corrected fact in the fact files, never as an explanation in chat or on the card.
7. The writer fills in the record. If the writer broke a rule above, they write it there.

### What cannot be technically enforced

Seen in a Workspace run on this card. These are the limits of an instruction:

- **The brief arrives by itself.** A run is handed the card, the titles of the vault's knowledge notes, recent decisions and activity, the collective memory and the tool's own memory index before it reads anything. The writer cannot refuse them.
- **The tools are present.** Web search, web pages, vault search, other cards and memory were all available to the run. No setting that removes them for one item was found. This was not searched for in Workspace's own code.
- **The checkout holds everything.** A writer's work folder is a copy of the project, `docs/research/` and history included.
- **One room.** Everyone on a card shares its room, chat and folder, so the writer and the checker of one card do too. Only the order of their runs keeps them apart.
- **Folders.** Not attaching `D:\Brainstorm` is the control used. Whether a run could still reach a folder that is not attached was not tested.
- **Training.** A model may have seen any public source, OpenBIOS included, during training. This cannot be removed or checked. So prompts never name another BIOS or emulator, never ask for code "like" anything, and the checker compares the result.

The user knows these limits and [has accepted them](../provenance/decisions.md). So the separation rests on instructions, on keeping the shared pages clean, on the records and on the check. Because everything shared can reach the writer, **nothing about how another BIOS is built inside goes into any page, card, note, question, chat or memory.** Anyone who finds such a line removes it and tells the user, and the records of routines written while it was there say so.

## Facts

### Format

- One file per area: `facts-<area>.md`, in this folder.
- Each fact has a number `PSF-nnnn`. A number never changes and is never used again.

| Range | File | Area |
|-------|------|------|
| `PSF-1000` to `PSF-1999` | `facts-calls.md` | start-up and ordinary calls |
| `PSF-2000` to `PSF-2999` | `facts-events.md` | interrupts, exceptions, events, threads, timers |
| `PSF-3000` to `PSF-4999` | `facts-pad-card.md` | controller port (3000s), memory cards (4000s) |
| `PSF-5000` to `PSF-5999` | not written yet | disc |

- A wrong fact is not rewritten into a different one. It stays, marked `withdrawn, see PSF-nnnn`, and the right one gets a new number. Spelling and clearer wording that keep the meaning may be edited in place.
- Each facts file says at its top which commit of psx-spx `stable` was read, and on what date. If the commit could not be seen, it says `unknown`.

Each fact is written like this (an invented example, not about any real console):

> **PSF-0000** A program asks for the lamp's colour with service 7 of table Z. The result is 0 for off and 1 for green. What it returns with no lamp fitted is unknown.
> Source: psx-spx `stable`, page `<file>`, section "`<heading>`". Confirmed on a console: no.

### Rules

- **One source per fact,** and it is listed in [the sources](../sources.md). A new source is added there in the same change as the first fact that uses it. For now the sources for facts are psx-spx's `stable` branch and, once they exist, Pipit's own measurements on a console. Any other source is put to the user before it is used.
- **Facts, never the source's text.** Use your own sentences and your own order.
- **Plain words.** No code, no pseudocode, no step-by-step method.
- **Only what a game can observe:** how a service is called, what goes in, what comes back, what changes in memory or registers that a game can read, event codes, the layout of data a game or a memory card holds, hardware registers, the order and timing of things a game can see.
- A fixed address is given only when games themselves use it.
- **Never:** listings or instruction sequences, addresses of a BIOS's internal routines or private tables, or how any BIOS does something. A source may hold such material. Pass over it and do not restate, summarise or hint at it.
- **Unknown stays unknown.** A point the source leaves open is written as `unknown`, not guessed. This is about the facts; what the code then does is below.

### Where a fact says `unknown`

The BIOS still has to do something there. [The user has decided](../provenance/decisions.md) that the writer chooses it, and does not stop:

- **Do the plainest harmless thing,** such as giving back 0. It does not hang, and it changes no memory that the facts do not mention. If the facts give 0 a meaning that would be untrue, such as success for something that was not done, use the value they give for the true outcome.
- **Never fill it from memory** of how a console or any other project behaves. If the writer believes they know the answer, they still take the plain choice.
- **Mark it in the code** with a comment that starts `Own choice:` and names the fact, for example `// Own choice: PSF-0000 leaves the result with no lamp unknown; 0.`
- **List it in the record,** under "Own choices". Its test says that it checks a choice and not a fact.

This holds only for a point that a fact marks `unknown`. Behaviour that no fact mentions is a missing fact, and is asked for. When a point becomes known, the describer writes a new fact and the choice goes.

### When a need cannot be stated that way

Some games may depend on how the original is built inside, for instance by changing it in memory. If what a game needs cannot be written as something the game observes, the describer writes no fact. They ask the user, giving only the game, the call or symptom, and that it cannot be stated as a fact under these rules. The question holds no listing, address or description of the insides, because the writer's runs can see it. The user decides what happens, and the decision goes into `docs/provenance/decisions.md`.

## Records

Each routine has one record, `docs/provenance/ps1-bios/<routine>.md`, copied from [the blank form](../provenance/ps1-bios/TEMPLATE.md). Prompts are files in `docs/provenance/prompts/`, committed before they are used. A record is added to when a routine changes, and earlier entries stay.

## When a game asks for something unknown

1. **Note the request.** Which table and call, the values passed, the game, and what was seen. No game code and no game files go into the repository.
2. **Fact.** The describer looks it up and writes a new fact with its source. What the source does not say is `unknown`: it is measured on a console, or the BIOS keeps or changes [a choice of its own](#where-a-fact-says-unknown).
3. **Writer.** A writer run gets the new fact's number and writes the code. It is not given the report's traces or the source.
4. **Test.** The writer adds Pipit's own test for the behaviour in that fact. It fails without the change and passes with it, and contains nothing from a game.
5. **Check and record.** The checker checks the routine and the record is filled in.
6. If the game still fails, what was observed goes back to the describer, and the steps repeat.
