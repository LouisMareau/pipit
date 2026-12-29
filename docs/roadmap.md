# Roadmap

Checked items are done and covered by tests.

## Core

- [x] ARM7TDMI: ARM instruction set (`gba-tests/arm`, FuzzARM)
- [x] ARM7TDMI: Thumb instruction set (`gba-tests/thumb`, FuzzARM)
- [x] Memory map, mirrors, wait states (`gba-tests/memory`)
- [x] Interrupts, halt, BIOS HLE (`gba-tests/bios`)
- [x] Video modes 0–5, sprites, windows, blending (`gba-tests/ppu`)
- [x] DMA, timers
- [x] Audio: PSG + Direct Sound
- [x] Saves: SRAM, Flash 64K/128K, EEPROM 4K/64K (`gba-tests/save`)
- [x] RTC
- [x] Open-bus behaviour (`gba-tests/unsafe`)
- [x] Save states (exact: restored runs continue bit-identically)
- [x] ROM prefetch buffer timing
- [ ] Cheat codes (GameShark / CodeBreaker)
- [x] Link cable: multi-play mode, up to four consoles in lockstep in one process (`pipit link`; Emerald trades with itself headless, see [link-testing.md](link-testing.md))

## Nintendo DS core (`crates/nds`, in progress)

- [x] Stage 1, the machine: both CPUs on the shared ARM core (`crates/arm`: ARMv4T for the ARM7, ARMv5TE for the ARM9, each with its own clock, run in short slices), their memory maps with the TCMs, the shared WRAM split and the VRAM bank mapping, interrupts, timers, DMA, IPC sync and FIFOs, the card interface, the divider and square root, and a direct boot from the ROM header with every SWI in Rust (rockwrestler: all 25 tests pass, `scripts/rockwrestler.mjs`)
- [x] Stage 2, the 2D engines in full (`crates/nds/src/video/`, checked line by line by its unit tests): text, affine, extended (16-bit map entries, 8-bit and direct-colour bitmaps) and mode 6 large backgrounds; tiled and bitmap objects with their own alpha, affine and double-size, the object window; extended palettes for backgrounds and objects; windows, alpha blending, brightness; master brightness; the four display modes (off, graphics, VRAM, main memory FIFO) and display capture. Still to come with the 3D engine: the 3D layer as BG0 and as a capture source. Two open-source homebrew titles render as they should: GodMode9i's console on both screens and WordleDS's how-to-play screens (`scripts/fetch-test-roms.sh` fetches them)
- [x] Stage 3, sound (`crates/nds/src/sound.rs`): the 16 channels (PCM8, PCM16, IMA-ADPCM with the loop state restored on repeat, square waves with their duty, noise), each at its own timer rate, the mixer with volume, pan, master volume and the direct channel 1/3 outputs, and the two capture units writing the mix back to memory; mixed at the hardware's 32.7 kHz into the same stereo buffer the GBA uses (`Nds::drain_audio`), with unit tests per format; `pipit run --wav out.wav` dumps a run's audio for any console
- [x] Stage 4, the rest of the hardware: the ARM7's SPI bus with the power management chip, the firmware flash (a built-in image with default settings and a touch calibration of ADC = 16 × pixel, or the user's own, `--firmware`) and the touch screen controller (`spi.rs`, `firmware.rs`; `pipit run --touch 120=128:96,130=` taps); the real-time clock with its bit-banged protocol and interrupts (`rtc.rs`); the card's save chips behind AUXSPI, EEPROM or Flash told apart by the first write or by the save file's size, with the infrared cards' pass-through (`backup.rs`; `--save` loads and writes DS saves). Checked by unit tests, by GodMode9i's clock and by tapping through WordleDS. Lesson from WordleDS: clearing a chip-select hold bit deselects the chip only after the next transfer, which is how drivers send the last byte of a command
- [x] The GBA slot (`slot2.rs`): a GBA cartridge from the library, through the GBA core's own ROM and save-chip logic, so Pal Park and the dual-slot bonuses see the game and its save (written back to the GBA game's own save); the Rumble Pak (reads as the halfword address with bit 1 low, its toggles drive the phone's vibration and the controller's motors), the default; or nothing (the halfword address in ROM, FFh in RAM). EXMEMCNT bit 7 gives the slot to one CPU and the other reads zeros. The ⋯ menu's "GBA slot" row changes it while the game runs and remembers the choice per game; it stays empty while playing together. `pipit run game.nds --slot2 game.gba --slot2-save game.sav`, or `--slot2 rumble` to print the actuator's frames. Not tried with a real dual-slot game yet
- [x] Save chips named rather than guessed (`savedb.rs`, `backup.rs`): a small table of games whose chip is public knowledge (the Pokémon games, Animal Crossing, Mario Kart, Super Mario 64 DS) sets the chip and its size at boot, with a Flash chip then wrapping instead of growing; the FRAM (two address bytes, writes of any length) and the 1 Mbit EEPROM (three address bytes, no erasing) are modelled; the player can name any game's chip (the ⋯ menu's "Save chip" row, remembered per game, the game's save moved into the new chip; `pipit run --save-type fram256k`). A chip is otherwise still told from the first write or a save file's size. No public, freely licensed list of every game's chip exists, so the table stays short; the row is the way out for the rest
- [x] The firmware persists: writes the console makes to it are kept (the web app's stored image, `pipit run --firmware` written back), and "Console settings…" in the ⋯ menu edits the nickname, favourite colour, birthday and language games show (written into both user-settings slots with their CRC), or imports the player's own firmware dump. Not used while playing together: every player's console must be identical
- [x] Stage 5, the 3D engine (`crates/nds/src/gpu3d/`): the geometry engine with its command FIFO (packed words and the ports), the matrix modes and stacks, lighting from four lights with the material colours and the shininess table, texture coordinate sources, vertices of every form, triangles, quads and strips, culling by facing, clipping to the view volume, the box, position and vector tests, and SWAP_BUFFERS honoured at VBlank; the rendering engine with a depth buffer (Z or W), perspective-correct colours and texture coordinates, the seven texture formats with repeat and flip, modulation, decal, toon and highlight shading, alpha blending and test, polygon id rules, stencil shadows, edge marking, fog, and the rear plane from the clear colour or the clear image. The frame is engine A's BG0 (scrolled by BG0HOFS) and a capture source. Not done: anti-aliasing, wireframe polygons (drawn solid), the 1-dot polygon rule, the hardware's exact edge rules, and timing (commands run at once; the FIFO never fills). Checked against the Nitro Engine examples (`scripts/nitro-engine.mjs`): coloured and textured polygons, models, fog, toon shading, stencil shadows, compressed textures, the clear image, dual-screen 3D through capture, and text drawn from textured quads all look right
- [x] The web app: a DS tab in the library (`.nds` files, title and code from the header), both screens stacked in the one picture (256 × 384), the pen on the bottom half (a pointer pressed on it, with capture so it follows off the edge), X and Y on the keyboard (W and Q by default), controllers (X / □ and Y / △) and the touch overlay (the A/B disc becomes a diamond), saves and save states through the same paths as the other consoles (`scripts/smoke-web.mjs … rom.nds` taps through WordleDS's help page)
- [x] Stage 6, playing together (`crates/nds/src/wifi.rs`, `link.rs`): the wireless hardware as games drive it (the registers, the 8 KB buffer RAM, the microsecond counter with its beacon interrupts, the transmit locations, the receive ring, and the multiplayer exchange the hardware runs by itself: the host's command, each client's reply, the host's acknowledgement), with the consoles of a link within range of each other and running in lockstep in 15 µs steps; `pipit link a.nds b.nds` joins up to sixteen (`--trace-rfu` lists every frame, `--check-rollback` proves the states restore exactly); online through the same input-lockstep netplay as the GBA, the pen travelling with the keys. Unit tests exchange a data frame and run a command round; the smoke test taps through WordleDS's help page on two linked consoles. Not checked against a real multiplayer game, as none is at hand: the receive header's frame-type flags and the acknowledgement's body are best guesses from the documentation
- [ ] Wireless beyond local play: Download Play (the client needs the firmware's own program), the access-point side (out of scope: Nintendo's servers are gone)

## PlayStation core (`crates/mips`, `crates/ps1`, in progress)

- [x] Stage 1, the processor running test programs: an R3000A interpreter with branch and load delays, exceptions, interrupts and the instruction cache; memory, the interrupt controller, DMA channel 6, a program loader and save states; `pipit exe` prints a test program's text and its result; two runs can be compared step by step. nugget's `cpu` passes 23 of 23 and `load-delay` 8 of 8; `icache` passes 20 of 24, the other four waiting for hardware that is not built ([how to run them](../tests/README.md#playstation))
- [x] Stage 2, pictures, timers and memory transfers: transfers that run in slices, the three counters, the screen clock at about 60 and 50 frames a second, the graphics chip with an exact software renderer and estimated drawing times, and a PS1 tab in the web app with save states. nugget's `dma` (26 of 26), `timers` (33 of 33), `irq-modes` (22 of 22) and all 28 drawing programs pass; 8 of 11 ps1-tests pictures match to the pixel. No free demo made by someone else has been tried yet ([how to add one](getting-started.md#playstation-add-a-program-and-watch-it-draw))
- [x] Stage 4, a BIOS of Pipit's own, controllers and memory cards: programs start with no BIOS file; keyboard, touch and gamepad drive a digital pad; saves on a memory card are still there after a reload; save states cover it all; a player's own BIOS file is an option (tried with made-up files only); requests the BIOS does not know are logged ([how to try it](getting-started.md#try-the-controller-and-the-memory-card), [how the BIOS was made](legal.md#how-the-bios-was-made)). Checked by Pipit's own tests and a headless browser; a real gamepad and a real phone have not been tried. None of the 18 nugget `bios` programs passes yet ([why](../tests/README.md#run-one-program))
- [ ] The geometry coprocessor
- [ ] Sound, video decoding and discs, with the BIOS's disc services
- [ ] What a program's own exception routine receives, which the BIOS facts leave unknown
- [ ] Exact memory timing
- [ ] Translation to WebAssembly (the interpreter stays the reference)
- [ ] Games

## Game Boy / Game Boy Color core

- [x] SM83 CPU (Blargg's `cpu_instrs`, `instr_timing`, `mem_timing`)
- [x] Picture: classic shades and colour palettes, window, sprites, HBlank DMA (`dmg-acid2`, `cgb-acid2`)
- [x] Sound: four channels, stereo
- [x] MBC1/2/3/5 with battery saves; the MBC3 clock, saved in the usual trailer
- [x] Double speed, the mooneye timer and OAM tests
- [ ] Sub-cycle access timing (the rest of mooneye's acceptance tests)
- [x] Link cable for Game Boy games (either console may clock; `crates/gbc/src/link.rs`), and playing them together (two players)
- [x] The Wireless Adapter (`crates/gba/src/rfu.rs`, `wireless.rs`): a lobby can use adapters instead of a cable; Emerald's Union Room shows the other players, trades through the Wireless Club and the Union Room's trading board complete headless, and a Union Room battle was played start to finish online between two continents
- [ ] Wireless features still to try in-game: Berry Crush, Record Corner (the protocol is the same; they need a run each)
- [ ] The Color's palettes for classic games, Super Game Boy borders

- [x] Load a ROM from the device, play with keyboard
- [x] Touch controls (built; needs a round of testing on real phones)
- [x] Controller support: auto-detect, toolbar toggle (click = on/off, hold = pick among several)
- [x] Controller button remapping (gear next to the picker; saved per controller model)
- [x] Touch layouts: GBA (beside the screen), GBA SP (below it), Auto by orientation
- [x] Touch layout editor: drag and resize the screen and every control, saved per layout
- [x] Audio output (AudioWorklet)
- [x] Save data persistence (IndexedDB), .sav export/import
- [x] Several saves per game: a game card in the library opens the list of its saves to pick, add, rename, delete, import and export; the game loads and writes back to the picked one, and sending a game sends it. The upgrade keeps every earlier save as the game's first. These are battery saves, not save states (`web/src/ui/save-list.ts`, [web/README.md](../web/README.md#several-saves-per-game)). Checked in headless Chrome by `scripts/save-files-web.mjs`
- [x] Fast-forward, screenshots
- [x] Installable PWA, offline
- [x] Save state slots (3 slots, Shift+F1–F3 / F1–F3)
- [x] Remappable keyboard controls (⋯ menu → Change key bindings; includes fast-forward and pause)
- [x] Colour correction: GBA LCD look (gba-color transform, precomputed 15-bit table)
- [x] Deployed online (GitHub Pages, on every push to `main`)
- [x] Play together online: host a game, join with a six-letter code, two to four players; every console runs on every machine in lockstep over WebRTC data channels, the host relays keys and picks the input delay from the measured ping (`platform/netplay.ts`; an Emerald trade between two browser windows is `scripts/link-trade-web.mjs`)
- [x] Sending a game to another device (`platform/transfer.ts`, `ui/transfer-dialog.ts`): hold a game in the library (or right-click it) to send its ROM and its picked save over the same peer-to-peer connection play together uses, with an eight-character code or its QR code (scanned by the other device's camera, it opens Pipit straight into receiving); the two devices agree their own key (ECDH, bound to the code) and show three words derived from it to check nobody sits in between, every message is encrypted and numbered, the sender accepts the receiver before anything leaves, and the receiver sees what is already there (the same ROM, another build of the game to replace keeping its save and states, its own save with the dates) and chooses; data is checked against its hash on arrival. Entries remember when they were last transferred and mark a save changed since. A direct connection that does not open within thirty seconds (devices that cannot reach each other: mobile data, an isolating Wi-Fi, a newer Android blocking the browser's local network access) is reported with the relay as the way out. The smoke test sends the GBA game and its save between two windows
- [x] Self-hosted introduction server and relay: connection settings in the dialog, `server/` and [hosting-online-play.md](hosting-online-play.md)

## Desktop

- [x] Tauri shell (`desktop/`, installers via `npm run build`)
- [x] An Other tab on the startup page, pinned right, for programs and emulators that are not consoles (`web/src/ui/library.ts`); in a browser its panel says launching programs needs the desktop app
- [x] A saved list of programs in the Other tab (desktop app only): add a program from its folder, launch and stop it, see whether it runs, edit or remove the entry, and pick the folder again when it has moved (`web/src/ui/program-list.ts`, [web/README.md](../web/README.md#saved-programs-the-other-tab)). The add dialog asks for the file name because the shell cannot list a folder's files yet. Checked on the desktop dev build, with the native folder dialog answered by code; the release build and the dialog with a real mouse and keyboard are not tested (see [saved-programs.md](research/saved-programs.md))
- [x] Pokémon Infinite Fusion 2 plays inside Pipit's game screen instead of its own window (desktop app, Windows): the shell takes the game's window in as a child over a clear box of the page, keys, pad and touch reach it, Pipit's volume and mute set the game's own sound, and stopping, quitting or closing Pipit leave nothing running (`desktop/src-tauri/src/host.rs`, `game_audio.rs`, `web/src/ui/hosted-game.ts`, [desktop/README.md](../desktop/README.md#playing-infinite-fusion-2-inside-pipit)). Checked on the real game. The picture fills its box a few seconds after launch (the shell nudges the size itself) and Pipit fullscreen shows the game. Not checked: a real keyboard, controller and touch screen, display scaling above 100 percent, the game's own saves and the sound by ear; after the game's own fullscreen toggle it draws about 1.24 times too large (vault note *Pokémon Infinite Fusion 2 hosted in the game screen: verification*)
- [x] Pokémon Infinite Fusion 2 as the first program-specific entry: pick the folder where the game is kept and Pipit finds its own program (one folder down at most), refuses other folders with a message saying what it expected, and launches the game directly, never a launcher (`desktop/src-tauri/src/games.rs`, [desktop/README.md](../desktop/README.md#pokémon-infinite-fusion-2)). Detection is covered by tests on fixture folders, including the first Infinite Fusion (Kanto), which is refused. The flow was checked in the real desktop app against the installed copy: add, launch from the game's own folder with no arguments, idle on exit and on Stop, wrong folders refused (see the vault note *Pokémon Infinite Fusion 2 entry verification*). Pipit bundles and downloads nothing of the game
- [x] **Rebuild and play** for Pokémon Infinite Fusion 2 (desktop app built from a source checkout, Windows): a button beside Launch and on the game's top bar builds Pipit again (`npm run tauri build -- --no-bundle`), restarts Pipit into the new build and starts the game there; a failed or cancelled build changes nothing (`desktop/src-tauri/src/self_build.rs`, `web/src/ui/rebuild-dialog.ts`, [desktop/README.md](../desktop/README.md#rebuild-and-play)). Checked on the release shell: a good build restarted into the game hosted, a deliberately broken one left the program and the running Pipit as they were, and `node scripts/desktop-build-web.mjs` passes 40 checks. Not checked: a real cancel, and the restarted picture by eye
- [ ] Native file associations (.gba double-click)
- [ ] Code-signed releases

## Later


- [x] Playing together: the host adjusts the delay while playing from the live ping; late keys are guessed from the last seen ones and a wrong guess rolls back and re-runs up to eight frames; any console of the link can be watched (Watch in the player menu), or all of them shown beside your own
