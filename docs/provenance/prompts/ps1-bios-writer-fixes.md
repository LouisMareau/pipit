# Prompt: PlayStation BIOS writer, fixes before the check

Used on 2026-12-29 by Chisel, together with [the BIOS writer's prompt](ps1-bios-writer.md). It covers a set of fixes, found by the search for unexplained values, rather than one routine. The item's text and the words that started this run are below as they were given.

Left out, because it is a long general brief and not about the routines: how Workspace is used, the project's description and file tree, the lists of the vault's notes, decisions and activity, the room's chat, and this card's description, notes, items and results (the list of places to fix comes from the result of the search). It also held the names of a tool's memory files and the user's e-mail address. What of it a writer should not have been given is in each record changed by this run.

---

## The item

BIOS writer, fixes before the check, to be done before st_ccb01286 starts. Same limits as BIOS writer parts 1 and 2: a new writer in a fresh session; only the fact list, the processor's manual and Pipit's own code; no other item on this card. Fix the eleven places and the small points listed in this card's result under the search for unexplained values (A: values without a reason or with a wrong one; B: choices not marked `Own choice:`; C: comments out of date). Where no fact mentions the behaviour at all (places 3, 7 and the second case of 9), ask the describer for a fact first. Update each changed routine's record and its test, run the pipit-ps1 tests, clippy and formatting, and commit. (st_83deb077) — bios-writer

## The words that started the run

Fix the places found by the search for unexplained values, in Pipit's PlayStation BIOS (your item st_83deb077). You are a new writer in a fresh session.

FIRST, before changing any code: save this whole prompt word for word to docs/provenance/prompts/ps1-bios-writer-fixes.md and commit it. List it in the records you change. The general writer prompt is docs/provenance/prompts/ps1-bios-writer.md; this prompt covers a set of fixes rather than one routine.

USE ONLY: docs/ps1-bios/ (README.md, rules.md, checking.md and facts-*.md), the processor manual in your room's processor-manual/ folder, Pipit's code and its own tests, the record form docs/provenance/ps1-bios/TEMPLATE.md and the records, and your own card's description, notes and result.
DO NOT USE: web search or web pages; docs/research/; other cards or the board; the vault; chat with anyone who wrote or checked facts; any memory, shared or your own; D:\Brainstorm; git history (no git log, git show or old versions); any other BIOS, disassembly or emulator, as source or as file; the source or descriptions of fetched test programs. Some of this may already be in your brief. Do not act on it, and record what you saw. Write no memory point and no vault note.

THE WORK: the list is in this card's result, under "Search for unexplained constants, tables and comments": places 1 to 11 (A: a value with no reason or a wrong one; B: a choice not marked "Own choice:"; C: comments out of date), the four small points, and the GetC0Table test, which should also cite PSF-1105. Paths there are under crates/ps1/src/bios/. Line numbers may have moved.

FACTS: places 3 (a full device list, how many devices), 7 (a file name over 20 characters; a new file of 0 blocks) and the second case of 9 (open on a device that has no files) are behaviour no fact mentions, so ask the describer (Marginalia) for facts and do not guess from memory. Do all the other fixes and commit them first, then put every missing point into ONE question_ask to Marginalia, asking only what a program can observe (you may add the 20-character save name, PSF-1813 against PSF-4104). The answer arrives only as new or corrected facts in the fact files. Where a fact says "unknown", do not stop: do the plainest harmless thing and mark it "Own choice:" (rules.md, and the card's DECIDED note).

WHEN FIXING: for each changed routine update its test and its record (a new pair of tables, with the choices from B listed; earlier entries stay). Run the pipit-ps1 tests, clippy and cargo fmt, then commit. The work folder holds uncommitted changes, some in files that also hold other people's work: never discard or revert them. Do not edit anything outside what these fixes need.

FINISH: tick st_83deb077 only when every listed place is fixed, and report in your result what you changed by place number, what you ran and its outcome, and anything left.
