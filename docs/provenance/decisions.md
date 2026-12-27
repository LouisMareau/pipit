# Decisions made by people

Design decisions about how Pipit is made: who, when, what and why.

## Games that depend on the inside of the original PlayStation BIOS

- **Who:** the user, Pipit's owner.
- **When:** 2026-12-27.
- **What:** Pipit's own BIOS supports only what can be written as a fact under [the rules](../ps1-bios/rules.md). What a game tried and could not get is logged. For games that fail, players may use their own BIOS file.
- **Why:** some games rely on things that cannot be written as facts: most change the BIOS in memory after starting, and one (Fade to Black) depends on particular values at address `00000000h`. The user chose this over deciding game by game and over other routes. No further reason was given.

The optional BIOS file is the player's own. Pipit never requires, includes or links to one.
