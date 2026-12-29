# PlayStation BIOS facts: controller port and memory cards

How the port is driven, what controllers and memory cards answer, how a card is laid out, and the BIOS services for both. The format and the numbers are set by [rules.md](rules.md). Controllers use `PSF-3000` to `PSF-3999`, memory cards `PSF-4000` to `PSF-4999`. The general file services are in [facts-calls.md](facts-calls.md); interrupts and events in [facts-events.md](facts-events.md).

- **Source:** psx-spx, `stable` branch. The branch was at commit `6d7d1bc106a7e0b616b0330fe58401ab1ba57f0f` (dated 2026-10-08) when read.
- **Date read:** 2026-12-27.
- **How it was read:** through a page-fetching tool that handed back restatements, not the page's own text. The pages were fetched by branch name, not by commit. Check a fact against the page before relying on it.
- **Confirmed on a console:** none yet.
- Numbers in hexadecimal end in `h`. "Card page" below is `controllersandmemorycards.md`. "The original" means the console's own BIOS, as the source describes its behaviour. In exchange descriptions, "sent" is from the console and "answer" from the device, byte for byte at the same time.

## The port

> **PSF-3001** Controllers and memory cards share a serial port that moves one byte each way at a time, lowest bit first, with no start, stop or parity bits. A separate line, `/ACK`, is pulsed by the device when it is ready for the next byte.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Controller and Memory Card Overview". Confirmed on a console: no.

> **PSF-3002** The data register is at `1F801040h`. Writing a byte sends it. Reading gives the oldest received byte in bits 0 to 7; up to 8 received bytes queue, and bits 8 to 31 show the following three. Games are expected to read it as a single byte.
> Source: psx-spx `stable`, page `serialinterfacessio.md`, section "0x1f801040 + 0x10*N: DR". Confirmed on a console: no.

> **PSF-3003** The status register at `1F801044h`, read only: bit 0 room for a byte to send; 1 a received byte is waiting; 2 sending finished; 3 parity error; 7 `/ACK` is low; 9 interrupt requested; 11 and up the speed timer. Bits 4 to 6, 8 and 10 read 0 on this port.
> Source: psx-spx `stable`, page `serialinterfacessio.md`, section "0x1f801044 + 0x10*N: SR". Confirmed on a console: no.

> **PSF-3004** The mode register is at `1F801048h`: bits 0 and 1 speed factor (1, 16, 64 for values 1 to 3; 0 also means 1), 2 and 3 character length, 4 parity on, 5 odd parity is 0, 8 clock idle level (0 high). Controllers and cards need 8 bits, no parity, clock idle high.
> Source: psx-spx `stable`, page `serialinterfacessio.md`, section "0x1f801048 + 0x10*N: MR". Confirmed on a console: no.

> **PSF-3005** The control register is at `1F80104Ah`: bit 0 send enable; 1 select, which pulls the port's select line low; 2 take one byte even without select, clearing itself; 4 (write only) clear the error bits and the interrupt request; 6 (write only) reset; 8 and 9 interrupt at 1, 2, 4 or 8 received bytes; 10 interrupt on send; 11 on receive; 12 on `/ACK`; 13 port, 0 first and 1 second.
> Source: psx-spx `stable`, page `serialinterfacessio.md`, section "0x1f80104a + 0x10*N: CR". Confirmed on a console: no.

> **PSF-3006** The speed reload register is at `1F80104Eh`. The usual value is `0088h` with factor 1, about 250 kHz.
> Source: psx-spx `stable`, page `serialinterfacessio.md`, section "0x1f80104e + 0x10*N: BR". Confirmed on a console: no.

> **PSF-3007** Each of the two slots holds a controller socket and a card socket wired together. Selecting a slot (control bits 13 and 1) reaches both; the first byte sent is an address, and only the device with that address goes on answering. The answer to the address byte means nothing.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Device addressing". Confirmed on a console: no.

> **PSF-3008** Addresses: `01h` controller, `81h` memory card. Others exist for add-ons (`21h` a development access card, `61h` a disc player remote receiver).
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Device addressing". Confirmed on a console: no.

> **PSF-3009** An `/ACK` pulse lasts at least 2 µs. The device sends none after the last byte of an exchange. The original gives up when no `/ACK` has come 100 µs after the last clock pulse, and disregards one that comes in the first 2 to 3 µs.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Address byte (01h) being sent". Confirmed on a console: no.

> **PSF-3010** Interrupt 7 follows a received byte only when the device pulsed `/ACK`: none after the last byte, and none with nothing connected. It comes about 1500 cycles after the send begins.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Timings". Confirmed on a console: no.

> **PSF-3011** The port's own interrupt request cannot be cleared while `/ACK` is still low (about 100 cycles): a program waits for `/ACK` to rise, then clears it with control bit 4.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "DSR (/ACK) Controller and Memory Card - Byte Received Interrupt". Confirmed on a console: no.

> **PSF-3012** Plugging or unplugging can disturb the shared data line, so a change in one socket can spoil a transfer in another. A mouse holds `/ACK` low after power-on until a `01h` byte has been sent to it, which blocks the other devices.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Plugging and Unplugging Cautions". Confirmed on a console: no.

> **PSF-3013** The light pen interrupt (10) comes straight from a pin of the controller socket; the serial registers have no part in it.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "/IRQ10 (/IRQ) Controller - Lightpen Interrupt". Confirmed on a console: no.

## What controllers answer

> **PSF-3101** A controller read: sent `01h`, `42h`, a multitap byte (usually 0), two motor bytes (0 when unused), then zeros. Answer: nothing useful, the low identity byte, `5Ah`, two button bytes, then any further data. A digital pad's exchange is 5 bytes, an analog pad's 9.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Controller Communication Sequence". Confirmed on a console: no.

> **PSF-3102** In the identity, the low 4 bits count the 16-bit words that follow (0 means 16), the next 4 bits give the type, and the high byte is `5Ah`.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Controller ID (Halfword Number 0)". Confirmed on a console: no.

> **PSF-3103** Identities: `5A12h` mouse; `5A23h` twist, wheel or paddle controller; `5A31h` light gun using interrupt 10; `5A41h` digital pad, or an analog pad in digital mode; `5A53h` analog stick; `5A63h` light gun using the picture signal; `5A73h` analog pad in analog mode; `5A79h` newer pad with all pressure inputs; `5A80h` multitap; `5AE3h` wheel dial controller; `5AF3h` configuration mode. `FFFFh` means nothing is connected.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Controller ID (Halfword Number 0)". Confirmed on a console: no.

> **PSF-3104** Button word, 0 meaning pressed: bits 0 Select, 1 L3, 2 R3, 3 Start, 4 Up, 5 Right, 6 Down, 7 Left, 8 L2, 9 R2, 10 L1, 11 R1, 12 Triangle, 13 Circle, 14 Cross, 15 Square. L3 and R3 read 1 outside analog mode.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Standard Controllers". Confirmed on a console: no.

> **PSF-3105** Analog bytes after the buttons: right stick X, right stick Y, left stick X, left stick Y. `00h` is left or up, `80h` centre, `FFh` right or down.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Standard Controllers". Confirmed on a console: no.

> **PSF-3106** Pads power up in digital mode. A button, or configuration commands on newer pads, switches analog mode.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Analog Mode Note". Confirmed on a console: no.

> **PSF-3110** Configuration mode is entered with command `43h` and third data byte `01h` (sent `01h 43h 00h 01h 00h`) and left with `00h`. In it the identity reads `F3h 5Ah`, exchanges are 9 bytes, and a pad silent for about a second resets to digital mode with motors off and locked.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Normal Mode - Command 43h \"C\"". Confirmed on a console: no.

> **PSF-3111** Configuration command `44h`, bytes `01h 44h 00h mode key`: mode `00h` digital, `01h` analog; key `03h` locks the mode button, `00h` to `02h` unlock it. Command `45h` answers the pad type (`01h` or `03h`), `02h`, the light state, `02h 01h 00h`.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Config Mode - Command 44h \"D\"". Confirmed on a console: no.

> **PSF-3112** Command `4Dh` with six bytes sets which bytes of a later read drive the motors: `00h` the small motor (on or off, bit 0), `01h` the large motor (0 to `FFh`), `FFh` nothing. `00h 01h FFh FFh FFh FFh` turns on two-motor control. All are `FFh` at power-on, when the older one-motor method applies.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Config Mode - Command 4Dh \"M\" - Get/Set RumbleProtocol". Confirmed on a console: no.

> **PSF-3113** Commands `40h`, `41h` and `4Fh` set up pressure-sensitive buttons on newer pads; `4Fh` takes a bit set choosing which data bytes later reads return (`03h` buttons, `3Fh` buttons and sticks, `FFh FFh 03h` all 18). Commands `46h`, `47h`, `48h` and `4Ch` return fixed tables about the pad. The BIOS offers no service that sends any configuration command; games send them themselves.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Controllers - Configuration Commands". Confirmed on a console: no.

> **PSF-3120** A mouse gives a button word (bit 10 right, bit 11 left, 0 pressed) and a byte each of signed horizontal and vertical movement, up being negative.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Sony Mouse Controller". Confirmed on a console: no.

> **PSF-3121** A gun using the picture signal gives a button word (bit 3, bit 13 trigger, bit 14) and two 16-bit positions; horizontal `0001h` marks an error, told apart by the vertical value (`0005h` or `000Ah`).
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "GunCon Cinch-based Lightguns (Namco)". Confirmed on a console: no.

> **PSF-3122** A gun using interrupt 10 gives only buttons (bits 3, 14 and 15). It is probably enabled by `10h` in the fourth byte sent (the source is not sure), and the game reads the position from timers 0 and 1 at the interrupt.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Standard IRQ10-based Lightguns (Konami)". Confirmed on a console: no.

> **PSF-3123** Twist, dial, dance, drum and other special controllers use the same exchange with their own identity and data. Some games check for buttons that such a controller always reports pressed.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Controllers - Pop'n Controllers". Confirmed on a console: no.

> **PSF-3130** Multitap: a `01h` in the third byte of a read to the controller in the first socket asks that the next read return all four pads: identity `5A80h`, then four groups of four 16-bit words (identity, buttons, analog), padded with `FFFFh`. It works only with a controller in the multitap's first socket.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Multitap Controller Access, Method 1 Details". Confirmed on a console: no.

> **PSF-3131** Through a multitap, one pad can also be read by address `01h` to `04h`, and a card by `81h` to `84h`.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Multitap Controller Access". Confirmed on a console: no.

> **PSF-3132** Asking for all four pads again during the long answer gives a cut-off, useless reply to the next read, so a request in every read makes useless and long replies alternate. A dummy read carrying the request, followed by the long read, avoids this.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Multitap Controller Access, Method 1 Details". Confirmed on a console: no.

## BIOS controller services

The BIOS has no service that sends data to a controller of the game's choosing.

> **PSF-3201** InitPAD2 (B 12h; buffer 1, size 1, buffer 2, size 2; sizes `22h`) records the two buffers and fills each with zeros. It does not yet start reading. Its result is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(12h) - InitPAD2(buf1, siz1, buf2, siz2)". Confirmed on a console: no.

> **PSF-3202** A controller buffer: byte 0 status (`00h` good, `FFh` no answer or wrong second identity byte), byte 1 the low identity byte, then the data, as many words as the identity says. Until the first read, byte 0 and the buttons are 0, which looks like every button pressed.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(12h) - InitPAD2(buf1, siz1, buf2, siz2)". Confirmed on a console: no.

> **PSF-3203** StartPAD2 (B 13h) starts the reading: both sockets are read at every vertical blank and the buffers updated. Up to `22h` bytes are stored per buffer even when a smaller size was given. Its result is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(13h) - StartPAD2()". Confirmed on a console: no.

> **PSF-3204** StopPAD2 (B 14h) stops it. Memory card transfers depend on the same handling and stop too.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(14h) - StopPAD2()". Confirmed on a console: no.

> **PSF-3205** PAD_init2 (B 15h; type, destination, two unused) returns 0 unless the type is `20000000h` or `20000001h`, otherwise 2 after setting up and starting reading into buffers of the BIOS. It writes the two unused arguments to the caller's stack room for them (stack pointer plus `08h` and `0Ch`).
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(15h) - PAD_init2(type, button_dest, unused, unused)". Confirmed on a console: no.

> **PSF-3206** PAD_dr (B 16h) returns both sockets' buttons, first socket in the low half, each half with its two bytes swapped. A digital pad is given as read. Any other identity than `41h` or `23h`, or nothing connected, gives `FFFFh`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(16h) - PAD_dr()". Confirmed on a console: no.

> **PSF-3207** For identity `23h`, PAD_dr sets the bits `07C7h` in the button word and then clears bits 6 and 7 according to the analog inputs exceeding `10h`. Which input clears which bit is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(16h) - PAD_dr()". Confirmed on a console: no.

> **PSF-3208** With a destination given to PAD_init2, each read also stores PAD_dr's value there. With destination 0, a call of PAD_dr writes the value to address `00000000h`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(16h) - PAD_dr()". Confirmed on a console: no.

ChangeClearPAD (B 5Bh) is `PSF-2507`. Waiting for the vertical blank through a controller buffer is `PSF-2508`.

## What a memory card answers

> **PSF-4001** Reading a sector: sent `81h 52h 00h 00h`, sector high byte, sector low byte, then zeros. Answer: nothing useful, flag byte, `5Ah 5Dh`, two bytes of no use, `5Ch 5Dh`, the sector number back (high, low), 128 data bytes, a checksum, `47h`. There are sectors `000h` to `3FFh`.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Reading Data from Memory Card". Confirmed on a console: no.

> **PSF-4002** For a sector out of range an original card answers the number `FFFFh` and ends there. Other makes usually use the low 10 bits and carry on. Other makes also send eight more `5Ch` bytes after a read.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Reading Data from Memory Card". Confirmed on a console: no.

> **PSF-4003** Writing a sector: sent `81h 57h 00h 00h`, sector high, sector low, 128 data bytes, checksum, three zeros. Answer: nothing useful, flag byte, `5Ah 5Dh`, bytes of no use during the number, data and checksum, then `5Ch 5Dh` and an end byte: `47h` good, `4Eh` bad checksum, `FFh` bad sector.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Writing Data to Memory Card". Confirmed on a console: no.

> **PSF-4004** The checksum of a transfer is the exclusive OR of the two sector number bytes and all 128 data bytes.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Reading Data from Memory Card". Confirmed on a console: no.

> **PSF-4005** Command `53h`: an original card answers flag, `5Ah 5Dh 5Ch 5Dh 04h 00h 00h 80h`. Other makes do not answer it. Any other command ends the exchange after the command byte, sometimes after one more answering `FFh`.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Get Memory Card ID Command". Confirmed on a console: no.

> **PSF-4006** The flag byte is `08h` after power-on or insertion. Bit 3 stays set until something is written to the card; games write sector `003Fh` to clear it and so notice a changed card. Bit 2 is meant to report a write error, possibly only at the next command. Some other makes set bit 5.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "FLAG Byte". Confirmed on a console: no.

> **PSF-4007** On a read, an original card pauses about 31000 cycles before the interrupt after the seventh byte. Writes have no such pause.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Timings". Confirmed on a console: no.

A slot with no card gives no `/ACK`, and so no interrupt (`PSF-3010`).

## Card layout

> **PSF-4101** A card holds 128 KB: 16 blocks of 8 KB, each 64 frames (sectors) of 128 bytes. Block 0 is the directory; blocks 1 to 15 hold files.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Data Size". Confirmed on a console: no.

> **PSF-4102** Block 0, frame 0: the letters `MC`, zeros, and in the last byte the checksum `0Eh`.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Header Frame (Block 0, Frame 0)". Confirmed on a console: no.

> **PSF-4103** The last byte of a directory, broken sector list or header frame is the exclusive OR of the other 127.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Directory Frames (Block 0, Frame 1..15)". Confirmed on a console: no.

> **PSF-4104** Block 0, frames 1 to 15: frame `n` describes block `n`. `00h` to `03h` state; `04h` to `07h` file size in bytes; `08h` to `09h` next block's number minus 1, `FFFFh` for none; `0Ah` to `1Eh` file name, up to 20 characters ending in zero; `1Fh` zero; `20h` to `7Eh` unused, usually zero.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Directory Frames (Block 0, Frame 1..15)". Confirmed on a console: no.

> **PSF-4105** States: `51h` first or only block of a file, `52h` middle, `53h` last; `A0h` free and never used; `A1h`, `A2h`, `A3h` deleted first, middle, last. Size and name are only in the first block's entry (`51h` or `A1h`), zero in the others.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Directory Frames (Block 0, Frame 1..15)". Confirmed on a console: no.

> **PSF-4106** Block 0, frames 16 to 35: each names a broken sector (block times 64 plus frame, 4 bytes), or `FFFFFFFFh` for none. The data meant for the sector named in frame 16 plus `N` is kept in frame 36 plus `N`, up to frame 55. Frames 56 to 62 are unused, usually `FFh`.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Broken Sector List (Block 0, Frame 16..35)". Confirmed on a console: no.

> **PSF-4107** Block 0, frame 63 is used to test writing, and usually holds the same as frame 0.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Write Test Frame (Block 0, Frame 63)". Confirmed on a console: no.

> **PSF-4108** A freshly formatted card has every directory entry free (`A0h`) and a valid frame 0. What else formatting writes is unknown beyond the usual contents in `PSF-4106` and `PSF-4107`.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Directory Frames (Block 0, Frame 1..15)". Confirmed on a console: no.

> **PSF-4110** A file's first block starts with a title frame: the letters `SC`; byte 2 is `11h`, `12h` or `13h` for 1, 2 or 3 icon frames; byte 3 a block number whose exact meaning is unsure; `04h` to `43h` the title, padded with zeros; `44h` to `5Fh` reserved; `60h` to `7Fh` a 16-colour palette of 16-bit colours.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Title Frame (Block 1..15, Frame 0)". Confirmed on a console: no.

> **PSF-4111** Frames 1 to 3 of the first block hold the icons, one frame each: 16 by 16 pixels, 4 bits each. The other frames, and all frames of later blocks, are the game's data.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Icon Frame(s) (Block 1..15, Frame 1..3)". Confirmed on a console: no.

> **PSF-4112** A save's name starts `BI` (Japan), `BE` (Europe) or `BA` (America), then a 10-character game code such as `SLES-12345`, then up to 8 characters of the game's choosing, `20h` to `7Fh` except `?` and `*`.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Filename Notes". Confirmed on a console: no.

> **PSF-4113** Titles are usually Shift-JIS two-byte characters, 32 at most. Single-byte characters are also shown, up to 32.
> Source: psx-spx `stable`, page `controllersandmemorycards.md`, section "Shift-JIS Character Set (16bit)". Confirmed on a console: no.

## BIOS memory card services

Cards are used through the general file services with the names `bu00:` and `bu10:` (`PSF-1712`).

> **PSF-4201** Before the card file services a program calls InitCARD2 (B 4Ah; flag), StartCARD2 (B 4Bh), then _bu_init (A 55h or 70h).
> Source: psx-spx `stable`, page `kernelbios.md`, section "General File Functions" (under "BIOS Memory Card Functions"). Confirmed on a console: no.

> **PSF-4202** InitCARD2's flag says whether controllers are read along with the cards. The call does not keep R26 and R27. Its result, and everything StartCARD2, StopCARD2 (B 4Ch) and _bu_init return, is unknown, as is what they do beyond their names.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(4Ah) - InitCARD2(pad_enable)". Confirmed on a console: no.

> **PSF-4203** A card file is created by open with mode bit 9 and the number of blocks in bits 16 to 31; its size is then fixed until it is deleted. It is a multiple of 8 KB, at most 15 blocks. Its blocks need not be next to each other.
> Source: psx-spx `stable`, page `kernelbios.md`, section "File Header, Filesize, and Sector Alignment". Confirmed on a console: no.

> **PSF-4204** Reads and writes are in multiples of 128 bytes, at positions that are multiples of 128.
> Source: psx-spx `stable`, page `kernelbios.md`, section "File Header, Filesize, and Sector Alignment". Confirmed on a console: no.

> **PSF-4205** At most one sector is transferred per picture frame, the two slots taking turns.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Poor Memcard Performance". Confirmed on a console: no.

> **PSF-4206** Without mode bit 15 a file call returns when the transfer is done. With it, read and write return at once, the transfer goes on by interrupt, and events report the end; which event comes depends on success or failure, so a game watches several. open, firstfile2 and nextfile finish at once unless the directory has yet to be read. erase, format and the other services always wait.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Asynchronous Access". Confirmed on a console: no.

> **PSF-4207** Higher-level events: class = the file handle, spec `0004h`: that file's transfer finished well. Class `F4000001h`: spec `0004h` card operation finished well, `0100h` busy, `2000h` card removed or not formatted, `8000h` write or general error.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Memory Card - Higher Level File/Device Events". Confirmed on a console: no.

> **PSF-4208** Lower-level events, class `F0000011h`: spec `0004h` finished well, `0100h` busy, `2000h` error, `8000h` error, `8001h` error; `0200h` apparently unused. Unlike the others, `8001h` is not taken back by the BIOS before a new operation.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Memory Card - Lower Level Hardware I/O Events". Confirmed on a console: no.

> **PSF-4209** Which of these events each card service delivers, and in what order, is not stated: unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BIOS Event Summary". Confirmed on a console: no.

> **PSF-4210** _card_write (B 4Eh; port, sector, source) and _card_read (B 4Fh; port, sector, destination) start a one-sector transfer and return 1, or 0 for a bad sector. Sectors `000h` to `3FFh` are valid, and `400h` is also accepted. They do not use the broken sector list. A write's transfer ending does not mean the data was stored: an error shows after the next transfer, or through _card_info.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(4Eh) - _card_write(port,sector,src)". Confirmed on a console: no.

> **PSF-4211** The port in these services is `00h` for the first slot and `10h` for the second, plus the multitap place; a slot number is the port divided by 16.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(5Ch) - _card_status(slot)". Confirmed on a console: no.

> **PSF-4212** _card_status (B 5Ch; slot) returns at once, _card_wait (B 5Dh; slot) when no longer busy: `01h` ready, `02h` reading, `04h` writing, `08h` asking for information, `11h` failed by time-out (as with no card), `21h` failed otherwise.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(5Ch) - _card_status(slot)". Confirmed on a console: no.

> **PSF-4213** _card_info (A ABh; port) asks about a card, and among other things tells whether the last _card_write succeeded, by a read cut off after the flag byte. Its result and events are unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(4Dh) - _card_info_subfunc(port)". Confirmed on a console: no.

> **PSF-4214** _new_card (B 50h) makes the next sector read or write disregard the changed-card flag. card_write_test (A AFh; port) clears that flag by writing sector `3Fh`; the oldest version lacks it.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(AFh) - card_write_test(port)". Confirmed on a console: no.

> **PSF-4215** _card_load (A ACh; port) starts reading a card's directory without waiting.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(ACh) - _card_load(port)". Confirmed on a console: no.

> **PSF-4216** _card_auto (A ADh; 1 or 0) turns automatic formatting on or off; _bu_init leaves it off. When on, a card whose `MC` mark cannot be read is formatted, losing its content.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(ADh) - _card_auto(flag)". Confirmed on a console: no.

> **PSF-4217** set_card_find_mode (C 1Ah; 0 or 1) chooses whether firstfile2 and nextfile find normal or deleted files; get_card_find_mode (C 1Dh) returns it. open, rename and erase always act on normal files, undelete on deleted ones.
> Source: psx-spx `stable`, page `kernelbios.md`, section "C(1Ah) - set_card_find_mode(mode)". Confirmed on a console: no.

> **PSF-4218** _card_chan (B 58h) tells which slot a finished card operation belonged to. It and A A7h to AAh and AEh serve the BIOS's own completion handling and have no stated use for games.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(58h) - _card_chan()". Confirmed on a console: no.

> **PSF-4219** Cards behind a multitap are named `bu01:` to `bu03:` and `bu11:` to `bu13:`, and are addressed `82h` to `84h`. With the original, using more than one card on a slot can damage data.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Multitap Support (and Multitap Problems)". Confirmed on a console: no.

## Card services when something is wrong

Added on 2026-12-29, read from the commit named at the top of this file.

> **PSF-4220** Card reads and writes normally fail while the changed-card flag (`PSF-4006`) is seen and _new_card (`PSF-4214`) has not been called. What the call then returns, what _card_status gives afterwards and which events come are unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(50h) - _new_card()". Confirmed on a console: no.

> **PSF-4221** What _card_read, _card_write, _card_info or _card_load returns while an operation is still under way, on the same slot or the other, and whether the first then goes on, is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(4Eh) - _card_write(port,sector,src)". Confirmed on a console: no.

> **PSF-4222** The results of _card_load, _card_auto, _new_card, card_write_test and set_card_find_mode are unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(AFh) - card_write_test(port)". Confirmed on a console: no.

> **PSF-4223** _card_chan tells whether a finished operation belonged to the first or the second slot. Whether it gives 0 and 1 or the port numbers of `PSF-4211` is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(58h) - _card_chan()". Confirmed on a console: no.

> **PSF-4224** What read and write on a card file opened with mode bit 15 return at once, and what a second one does before the first has ended, are unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "Asynchronous Access". Confirmed on a console: no.

> **PSF-4225** For read or write on a card file with a length that is not a multiple of 128, or one that begins inside the file and runs past its end, it is unknown whether the call fails (with `16h`, `PSF-1817`, or another number), is shortened or does something else.
> Source: psx-spx `stable`, page `kernelbios.md`, section "File Error Numbers for B(54h) and B(55h)". Confirmed on a console: no.

> **PSF-4226** Which error number open gives when the slot has no card is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "File Error Numbers for B(54h) and B(55h)". Confirmed on a console: no.

> **PSF-4227** open with mode bit 9 on a name that already exists fails: it returns -1 with error `11h`.
> Source: psx-spx `stable`, page `kernelbios.md`, section "File Error Numbers for B(54h) and B(55h)". Confirmed on a console: no.

> **PSF-4228** After StopPAD2 or StopCARD2, whether a file call that waits for a card goes on waiting, returns or fails is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(14h) - StopPAD2()". Confirmed on a console: no.

> **PSF-4229** What the blocks of a new card file hold before anything is written is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "File Header, Filesize, and Sector Alignment". Confirmed on a console: no.

> **PSF-4230** Whether erase changes the file's data blocks, or only the directory (`PSF-4105`), is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(45h) - erase(filename)". Confirmed on a console: no.

> **PSF-4231** What open with mode bit 9, or rename, does with a file name of more than 20 characters is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "BIOS File Functions". Confirmed on a console: no.

> **PSF-4232** What open with mode bit 9 does when the number of blocks in bits 16 to 31 is 0 is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "A(00h) or B(32h) - open(filename, accessmode)". Confirmed on a console: no.

> **PSF-4233** What firstfile2 and nextfile put in the entry buffer (`PSF-1813`) for a name of exactly 20 characters, and whether anything after the name field then differs, is unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(42h) - firstfile2(filename,direntry)". Confirmed on a console: no.

> **PSF-4234** What undelete does when a block of the deleted file has since been used by another file, what it returns and which error number follows, are unknown.
> Source: psx-spx `stable`, page `kernelbios.md`, section "B(46h) - undelete(filename)". Confirmed on a console: no.

## Open points

These are needs that are not stated as facts above. They are not for a writer to fill from memory.

- **Card services the source only names:** InitCARD2, StartCARD2, StopCARD2, _bu_init and _card_info have little or no description. Their results and events (`PSF-4202`, `PSF-4209`, `PSF-4213`) are to be measured on a console, or settled by the user, before code relies on them.
- What format writes outside the directory and frame 0, and what the BIOS does with broken sectors, are unknown.
- Points marked "unknown" or "unsure" above are to be measured or settled the same way.
