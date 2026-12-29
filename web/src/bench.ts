// The speed page (bench.html): one button, and a result to read and copy. It also
// has to work over plain http on a phone in the home network, where a browser has
// no clipboard, no service worker and no model name to offer.

import { SCENE, ps1Scene, sumOf } from "../../scripts/lib/ps1-scene.mjs";
import { PIPIT_VERSION } from "./features/pipit-version";
import { report } from "./features/speed";
import type { FromBench } from "./platform/bench-worker";

const find = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const start = find<HTMLButtonElement>("start");
const status = find("status");
const done = find("done");
const result = find<HTMLTextAreaElement>("result");
const copy = find<HTMLButtonElement>("copy");

let hidden = false;
document.addEventListener("visibilitychange", () => {
  hidden ||= document.hidden;
});

start.addEventListener("click", () => {
  start.disabled = true;
  done.hidden = true;
  hidden = document.hidden;
  status.textContent = "Running…";
  const worker = new Worker(new URL("./platform/bench-worker.ts", import.meta.url), { type: "module" });
  const finish = (text: string) => {
    worker.terminate();
    start.disabled = false;
    start.textContent = "Run again";
    status.textContent = text;
  };
  worker.onerror = (event) => finish(`The check failed: ${event.message || "the program could not be loaded"}`);
  worker.onmessage = async ({ data }: MessageEvent<FromBench>) => {
    if (data.type === "progress") {
      status.textContent = `Running… ${Math.round(data.part * 100)} %`;
    } else if (data.type === "error") {
      finish(`The check failed: ${data.message}`);
    } else {
      result.value = report(data.measured, { scene: scene(), version: PIPIT_VERSION, date: new Date().toISOString(), device: await device(), hidden });
      done.hidden = false;
      copy.textContent = "Copy the result";
      finish(hidden ? "The page was out of sight, so this run does not count. Run it again." : "Done. Copy the result and send it.");
    }
  };
  worker.postMessage(null);
});

copy.addEventListener("click", async () => {
  // Selected in any case, for copying by hand.
  result.focus();
  result.select();
  let copied = false;
  try {
    await navigator.clipboard.writeText(result.value);
    copied = true;
  } catch {
    // The old way is all there is without https.
    copied = document.execCommand("copy");
  }
  copy.textContent = copied ? "Copied" : "Selected: now copy it by hand";
});

/** The scene is made on the device; it is only the same work if the bytes are the same. */
function scene(): string {
  const same = sumOf(ps1Scene()) === SCENE.sum;
  return `${SCENE.name}, version ${SCENE.version}${same ? "" : " (NOT THE SAME BYTES as elsewhere: does not compare)"}`;
}

interface UserAgentData {
  getHighEntropyValues(hints: string[]): Promise<{ model?: string; platform?: string; platformVersion?: string }>;
}

async function device(): Promise<[string, string][]> {
  const facts: [string, string][] = [["Browser", navigator.userAgent]];
  const data = (navigator as Navigator & { userAgentData?: UserAgentData }).userAgentData;
  const more = await data?.getHighEntropyValues(["model", "platformVersion"]).catch(() => undefined);
  if (more?.model) facts.push(["Model", more.model]);
  if (more?.platform) facts.push(["System", `${more.platform} ${more.platformVersion ?? ""}`.trim()]);
  facts.push(["Processor cores", String(navigator.hardwareConcurrency ?? "not given")]);
  facts.push(["Screen", `${screen.width} x ${screen.height}, ${devicePixelRatio} pixels per point`]);
  return facts;
}
