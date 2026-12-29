// Export and import battery saves as .sav files, and PlayStation memory cards as
// .mcr files (the card's 128 KB as they are), compatible with other emulators.

import type { System } from "../types";

const CARD_SIZE = 128 * 1024;

export function exportSave(data: ArrayBuffer, name: string, system?: System) {
  const url = URL.createObjectURL(new Blob([data]));
  const a = document.createElement("a");
  a.href = url;
  a.download = `${name}.${system === "ps1" ? "mcr" : "sav"}`;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function pickSaveFile(system?: System): Promise<ArrayBuffer | null> {
  return pickFile(system === "ps1" ? ".mcr,.mcd,.sav,.srm,.bin,application/octet-stream" : ".sav,.sa1,.srm");
}

/** Why a file cannot be this console's save, or null. Only a memory card has one size. */
export function refusedSave(data: ArrayBuffer, system?: System): string | null {
  if (system !== "ps1" || data.byteLength === CARD_SIZE) return null;
  return `That is not a PlayStation memory card: it has ${data.byteLength.toLocaleString()} bytes and not ${CARD_SIZE.toLocaleString()}.`;
}

/** Lets the player choose a file; null when they cancel. */
export function pickFile(accept: string): Promise<ArrayBuffer | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = accept;
    input.addEventListener("change", async () => {
      const file = input.files?.[0];
      resolve(file ? await file.arrayBuffer() : null);
    });
    input.addEventListener("cancel", () => resolve(null));
    input.click();
  });
}
