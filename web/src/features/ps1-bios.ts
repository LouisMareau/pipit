// The player's own PlayStation BIOS file, an option: without one Pipit's own BIOS is
// used. The file stays in this browser's storage. It goes to the emulator and
// nowhere else: not into an export, a transfer or a report.

import * as storage from "../platform/storage";

const FILE = "ps1-bios";
/** The console's BIOS memory: 512 KB at 1FC00000h (psx-spx, "Memory Map"; docs/sources.md). */
export const PS1_BIOS_SIZE = 512 * 1024;

/** The player's file, or null for Pipit's own BIOS. */
export const ps1Bios = (): Promise<ArrayBuffer | null> => storage.getFile(FILE);

/** Keeps the file. Returns why not when it is no BIOS. */
export async function setPs1Bios(data: ArrayBuffer): Promise<string | null> {
  if (data.byteLength !== PS1_BIOS_SIZE) return `That is not a PlayStation BIOS: it has ${data.byteLength.toLocaleString()} bytes and not ${PS1_BIOS_SIZE.toLocaleString()}.`;
  await storage.putFile(FILE, data);
  return null;
}

export const removePs1Bios = (): Promise<void> => storage.deleteFile(FILE);
