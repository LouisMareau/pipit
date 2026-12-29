# Prompt: PlayStation BIOS writer, part 2

Used on 2026-12-29 by Anvil, together with [the BIOS writer's prompt](ps1-bios-writer.md). The item's text and the words that started the run are below as they were given.

Left out, because it is a long general brief and not about the routines: how Workspace is used, the project's description and file tree, the lists of the vault's notes, decisions and activity, the room's chat, and this card's notes, items and results. It also held the names of a tool's memory files and the user's e-mail address. What of it a writer should not have been given is in each record.

---

BIOS writer, part 2. Same limits as part 1: fresh session; only the fact list, the processor's manual and Pipit's own code; no work on the facts or their check, and no item on this card other than the BIOS writing. Write the BIOS services for controllers and memory cards, from the pad and card facts, with a test per routine tied to its fact numbers (including a file saved to a card, then found and read back after a restart) and a record per routine. Missing facts are asked of the describer and arrive numbered. Raise the recorded nugget bios results and list what still fails, by name, without reading the tests.

---

Your item is BIOS writing part 2 (st_262a61a1), in the session's work folder. Read docs/ps1-bios/rules.md first, save this prompt as the rules say, then read writer-progress.md in the room.

Do the item as written: the controller and memory card services from the pad and card facts, a test per routine tied to fact numbers (including a file saved to a card, then found and read back after a restart), a record per routine, then raise the recorded nugget bios results and list by name what still fails, without reading the tests.

Carried over from part 1, also yours:
1. Ask Marginalia first, the blocking question: how does a routine run for the exception event (class F0000010h, spec 1000h), or a chain routine, find the registers kept for the interrupted program, and what does it receive? (PSF-2302, PSF-2205; test case kernel-calls; 17 of the 18 nugget bios programs wait on it, the 18th only prints values and has no summary.) The other eight questions are in writer-progress.md; ask the ones your code needs, together where you can.
2. Uncommitted in the work folder, do not discard: bios/asm.rs (a new instruction, needed with mod.rs and host.rs for the committed code to build), bios/mod.rs (longer test run limits), tests/expectations/ps1.txt (reasons for the 18 failures). These files also hold other people's changes.
3. Text in mod.rs, host.rs, lib.rs and several docs still calls the BIOS a placeholder; correct what is in your code.
4. Part 1 wrote one record per group of routines while the rules ask for one per routine; bring the records in line with the rules.
5. Delete part 1's scratch: in build/: scratch, bios-out, bios-trace, on-bios, bios-run.txt; also crates/ps1/build/scratch.

Commit in the work folder so the records can name the commit.
