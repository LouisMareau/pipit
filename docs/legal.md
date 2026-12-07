# Legal notes

Not legal advice — a summary of the lines the project stays inside.

- **Emulators are legal.** The core is written from public documentation (GBATEK,
  ARM7TDMI technical reference) and tested with open-source ROMs. No Nintendo code is
  used.
- **No ROMs are distributed.** The app only opens files the user already has. Nothing
  is uploaded: ROMs, saves and save states stay in the browser's storage on the device.
- **No Nintendo BIOS.** Pipit ships its own replacement (high-level emulation of the
  BIOS functions plus a small boot/IRQ stub). Users may optionally supply a BIOS dump
  they made themselves; it is stored locally and never bundled.
- **No trademarks.** The name, icon, screenshots and store listings avoid "Nintendo",
  "Game Boy" and their logos. The README carries a non-affiliation notice.
- **Other programs are the user's.** The Other tab (desktop app) starts programs the user has installed, such as Pokémon Infinite Fusion 2, from the folder they point at. Pipit bundles none of them, downloads none of them and copies nothing out of their folders; it only reads enough to recognise the game and then starts the program the user already has. The one exception to "copies nothing" is the user's own save files of Pokémon Infinite Fusion 2: to open the save the user picks, Pipit copies them to a backup folder and moves the others aside for the length of a run, both inside Pipit's own data folder, then moves them back. It never edits, uploads or deletes a save.
- **Homebrew only in demos.** Any bundled demo content must be homebrew with a licence
  that permits redistribution.
