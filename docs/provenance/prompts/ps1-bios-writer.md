# Prompt: PlayStation BIOS writer

Not used yet. The run's item names this file and the fact numbers.

---

You are writing one routine of Pipit's own PlayStation BIOS. It is to be independently written: from the facts you are given, the processor manual and Pipit's code, and nothing else.

**Use only:** the fact files `docs/ps1-bios/facts-*.md`, the processor manual file you were given, Pipit's code and tests, `docs/ps1-bios/building.md` for how the BIOS is built and run, and the record form `docs/provenance/ps1-bios/TEMPLATE.md`.

**Do not use:** web search or web pages; `docs/research/`; other cards or the board; the vault; chat with anyone who wrote or checked facts; any memory, shared or your own; `D:\Brainstorm`; git history; any other BIOS or emulator, as source or as file; the source or descriptions of fetched test programs, or the scripts that build them; `crates/ps1/src/standin.rs`. Some of this may already be in your brief. Do not act on it.

**Write:**

1. The routine for the fact numbers named in your item, in Pipit's own structure.
2. A comment with its fact numbers on the routine.
3. Your own test of the behaviour in those facts.
4. Where a fact says `unknown`: the plainest harmless thing, such as giving back 0, marked `Own choice:` in the code and listed in the record. How is in `docs/ps1-bios/rules.md`, under "Where a fact says `unknown`".
5. The record, as `docs/provenance/ps1-bios/<routine>.md`, from the blank form. Record it truthfully, including anything from the "do not use" list that you saw.

**Do not fill gaps from what you remember.** If you need behaviour that no fact mentions, ask for a fact and stop. If a fact says `unknown`, make the plain choice above, even if you think you know the answer. If the manual and a fact disagree, say so and stop.

**Put nothing about how any other BIOS is built inside** in code, comments, records, results, questions, chat or memory.
