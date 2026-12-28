// Writes the small programs that try out the problem report into build/report-roms/:
// one that asks for something Pipit cannot answer, one that asks for nothing
// unusual, and one whose title makes the web app's worker crash on purpose.
//   node scripts/make-report-roms.mjs [output folder]
// Every instruction below is ours and encoded by hand, so no toolchain is needed.
// The Rust tests of each core build the same programs themselves.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const out = process.argv[2] ?? join(root, "build", "report-roms");

/** A Game Boy Advance cartridge: the header, then `code` (ARM opcodes) at 0x080000C0. */
function gba(title, code) {
  const rom = Buffer.alloc(0x200);
  rom.writeUInt32LE(0xea00002e, 0); // b 0x080000C0
  // The logo area stays empty: a real console refuses such a cartridge, Pipit does not.
  rom.write(title, 0xa0, 12, "ascii");
  rom[0xb2] = 0x96; // fixed by the header format
  let sum = 0;
  for (let at = 0xa0; at < 0xbd; at++) sum -= rom[at];
  rom[0xbd] = (sum - 0x19) & 0xff;
  code.forEach((opcode, i) => rom.writeUInt32LE(opcode, 0xc0 + i * 4));
  return rom;
}

/** Fills the screen with one colour: no layers, only the backdrop. `mov r1` holds the colour. */
const gbaScreen = (movColour) => [
  0xe3a00301, // mov r0, #0x04000000
  0xe3a01000, // mov r1, #0
  0xe1c010b0, // strh r1, [r0]         ; DISPCNT: no layers
  0xe3a02405, // mov r2, #0x05000000
  movColour,
  0xe1c210b0, // strh r1, [r2]         ; the backdrop colour
];

const gbaAsk = [
  0xef2a0000, // swi 0x2A0000          ; a BIOS call Pipit does not have
  0xe3a01001, // mov r1, #1
  0xe1c010b2, // strh r1, [r0, #2]     ; green swap, which Pipit does not draw
  0xeafffffe, // b .
];

const gbaNormal = [
  0xe3a01008, // mov r1, #8
  0xe1c010b4, // strh r1, [r0, #4]     ; DISPSTAT: interrupt at VBlank
  0xe2802c02, // add r2, r0, #0x200
  0xe3a01001, // mov r1, #1
  0xe1c210b0, // strh r1, [r2]         ; IE: VBlank
  0xe28f1010, // add r1, pc, #16       ; the handler below
  0xe5001004, // str r1, [r0, #-4]     ; its pointer, through work RAM's mirror
  0xe3a04000, // mov r4, #0
  0xef050000, // swi 0x050000          ; wait for VBlank
  0xe2844001, // add r4, r4, #1        ; frames seen
  0xeafffffc, // b back to the swi
  // The interrupt handler: acknowledges VBlank, for the hardware and for the BIOS.
  0xe3a00301, // mov r0, #0x04000000
  0xe2801c02, // add r1, r0, #0x200
  0xe3a02001, // mov r2, #1
  0xe1c120b2, // strh r2, [r1, #2]     ; IF
  0xe15030b8, // ldrh r3, [r0, #-8]
  0xe3833001, // orr r3, r3, #1
  0xe14030b8, // strh r3, [r0, #-8]    ; the BIOS's interrupt flags
  0xe12fff1e, // bx lr
];

const BLUE = 0xe3a01b1f; // mov r1, #0x7C00
const GREEN = 0xe3a01e3e; // mov r1, #0x03E0
const RED = 0xe3a0101f; // mov r1, #0x001F

/** A Game Boy Color cartridge without a mapper: `code` (bytes) at 0x0150. */
function gbc(title, code) {
  const rom = Buffer.alloc(0x8000);
  rom[0x40] = 0xd9; // the VBlank interrupt: reti
  rom.set([0x00, 0xc3, 0x50, 0x01], 0x100); // nop; jp 0x0150
  rom.write(title, 0x134, 11, "ascii");
  rom[0x143] = 0xc0; // for the Color only
  let sum = 0;
  for (let at = 0x134; at < 0x14d; at++) sum -= rom[at] + 1;
  rom[0x14d] = sum & 0xff;
  rom.set(code, 0x150);
  return rom;
}

/** Fills the screen with one colour (15 bits): every tile is blank, so only colour 0 shows. */
const gbcScreen = (colour) => [
  0xf0, 0x44, // ldh a, (LY)
  0xfe, 0x90, // cp 144
  0x20, 0xfa, // jr nz, back to the ldh ; wait for VBlank
  0x3e, 0x80, 0xe0, 0x68, // BCPS = 0x80: background palette 0, colour 0, then the next byte
  0x3e, colour & 0xff, 0xe0, 0x69, // BCPD
  0x3e, colour >> 8, 0xe0, 0x69,
];

const gbcAsk = [
  0x3e, 0xc0, // ld a, 0xC0
  0xe0, 0x56, // ldh (RP), a           ; the infrared port, which Pipit does not have
  0xd3, //                             ; no such instruction
  0x18, 0xfe, // jr .
];

const gbcNormal = [
  0x3e, 0x01, // ld a, 1
  0xe0, 0xff, // ldh (IE), a           ; the VBlank interrupt
  0xfb, // ei
  0x76, // halt
  0x00, // nop
  0x04, // inc b                       ; frames seen
  0x18, 0xfb, // jr back to the halt
];

/** A DS card: the header, the ARM9's code at 0x02000000 and the ARM7's at 0x03800000. */
function nds(title, arm9, arm7) {
  const rom = Buffer.alloc(0x400);
  rom.write(title, 0, 12, "ascii");
  const program = (header, offset, address, code) => {
    [offset, address, address, code.length * 4].forEach((v, i) => rom.writeUInt32LE(v, header + i * 4));
    code.forEach((opcode, i) => rom.writeUInt32LE(opcode, offset + i * 4));
  };
  program(0x20, 0x200, 0x02000000, arm9);
  program(0x30, 0x300, 0x03800000, arm7);
  return rom;
}

/** Fills both screens with one colour, as `gbaScreen` does. */
const ndsScreens = (movColour) => [
  0xe3a00301, // mov r0, #0x04000000
  0xe3a01801, // mov r1, #0x10000
  0xe5801000, // str r1, [r0]          ; DISPCNT, engine A: on, no layers
  0xe2802a01, // add r2, r0, #0x1000
  0xe5821000, // str r1, [r2]          ; and engine B
  0xe3a02405, // mov r2, #0x05000000
  movColour,
  0xe1c210b0, // strh r1, [r2]         ; the backdrop colour of each
  0xe2822b01, // add r2, r2, #0x400
  0xe1c210b0, // strh r1, [r2]
];

const ndsAsk = [
  0xef1d0000, // swi 0x1D0000          ; a BIOS call the ARM9 does not have
  0xeafffffe, // b .
];

const ndsNormal = [
  0xe3a01008, // mov r1, #8
  0xe1c010b4, // strh r1, [r0, #4]     ; DISPSTAT: interrupt at VBlank
  0xe2802c02, // add r2, r0, #0x200
  0xe3a01001, // mov r1, #1
  0xe5821010, // str r1, [r2, #16]     ; IE: VBlank
  0xe3a03403, // mov r3, #0x03000000
  0xe2833901, // add r3, r3, #0x4000   ; the end of DTCM
  0xe28f1010, // add r1, pc, #16       ; the handler below
  0xe5031004, // str r1, [r3, #-4]     ; its pointer
  0xe3a04000, // mov r4, #0
  0xef050000, // swi 0x050000          ; wait for VBlank
  0xe2844001, // add r4, r4, #1        ; frames seen
  0xeafffffc, // b back to the swi
  // The interrupt handler: acknowledges VBlank, for the hardware and for the BIOS.
  0xe3a00301, // mov r0, #0x04000000
  0xe2801c02, // add r1, r0, #0x200
  0xe3a02001, // mov r2, #1
  0xe5812014, // str r2, [r1, #20]     ; IF
  0xe3a03403, // mov r3, #0x03000000
  0xe2833901, // add r3, r3, #0x4000
  0xe5131008, // ldr r1, [r3, #-8]
  0xe3811001, // orr r1, r1, #1
  0xe5031008, // str r1, [r3, #-8]     ; the BIOS's interrupt flags
  0xe12fff1e, // bx lr
];

/** The ARM7 has nothing to do in these programs. */
const arm7Loop = [0xeafffffe]; // b .
const arm7Sleep = [
  0xef060000, // swi 0x060000          ; halt, with no interrupt to end it
  0xeafffffd, // b back to the swi
];

const programs = {
  "ask.gba": gba("PIPIT ASK", [...gbaScreen(BLUE), ...gbaAsk]),
  "normal.gba": gba("PIPIT OK", [...gbaScreen(GREEN), ...gbaNormal]),
  // The same requests as `ask`; the crash comes from the title.
  "crash.gba": gba("PIPIT CRASH", [...gbaScreen(RED), ...gbaAsk]),
  "ask.gbc": gbc("PIPIT ASK", [...gbcScreen(0x7c00), ...gbcAsk]),
  "normal.gbc": gbc("PIPIT OK", [...gbcScreen(0x03e0), ...gbcNormal]),
  "crash.gbc": gbc("PIPIT CRASH", [...gbcScreen(0x001f), ...gbcAsk]),
  "ask.nds": nds("PIPIT ASK", [...ndsScreens(BLUE), ...ndsAsk], arm7Loop),
  "normal.nds": nds("PIPIT OK", [...ndsScreens(GREEN), ...ndsNormal], arm7Sleep),
  "crash.nds": nds("PIPIT CRASH", [...ndsScreens(RED), ...ndsAsk], arm7Loop),
};

mkdirSync(out, { recursive: true });
for (const [name, rom] of Object.entries(programs)) {
  writeFileSync(join(out, name), rom);
  console.log(join(out, name));
}
