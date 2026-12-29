# Decisions made by people

Design decisions about how Pipit is made: who, when, what and why.

## Games that depend on the inside of the original PlayStation BIOS

- **Who:** the user, Pipit's owner.
- **When:** 2026-12-27.
- **What:** Pipit's own BIOS supports only what can be written as a fact under [the rules](../ps1-bios/rules.md). What a game tried and could not get is logged. For games that fail, players may use their own BIOS file.
- **Why:** some games rely on things that cannot be written as facts: most change the BIOS in memory after starting, and one (Fade to Black) depends on particular values at address `00000000h`. The user chose this over deciding game by game and over other routes. No further reason was given.

The optional BIOS file is the player's own. Pipit never requires, includes or links to one.

## What the BIOS does where a fact says `unknown`

- **Who:** the user, Pipit's owner.
- **When:** 2026-12-28.
- **What:** the BIOS does the plainest harmless thing, such as giving back 0. The code and the routine's record mark it as [a choice of Pipit's own](../ps1-bios/rules.md#where-a-fact-says-unknown). The fact keeps saying `unknown`. A game that trips over the choice gets it corrected later.
- **Why:** 49 of the 274 facts leave something unknown. The other way was to stop at each one until it had been measured on a console, and some memory card services could then not be finished now. The user took the option that was advised.

## Keeping the BIOS's writer apart

- **Who:** the user, Pipit's owner.
- **When:** 2026-12-28.
- **What:** the writer is kept apart by instructions only, with [the limits the rules list](../ps1-bios/rules.md#what-cannot-be-technically-enforced). The writer is a new teammate, and the legal page says openly how far the separation goes.
- **Why:** no way was found to switch off the web, search or the shared notes for one run, and everyone on a card shares its room. The user followed the advice.

## Where the checker's copies come from

- **Who:** the user, Pipit's owner.
- **When:** 2026-12-28.
- **What:** the checker's run, and no other, may download the projects it compares with, to a folder outside Pipit's.
- **Why:** the other way was that the user puts the copies in a folder. The user followed the advice.

## Trying a BIOS file of the user's own

- **Who:** the user, Pipit's owner.
- **When:** 2026-12-28.
- **What:** the setting for a player's own BIOS file is built, and tested with a made-up file only. Nobody tries it with a real one for now.
- **Why:** the user does not own one.
