// Runs the heavy 3D scene for the speed page, off the UI thread as the game does
// (worker.ts): the same `Emulator`, one call a frame, and the picture copied out.

import init, { Emulator } from "@wasm/pipit_wasm.js";
import { ps1Scene } from "../../../scripts/lib/ps1-scene.mjs";
import { timesOf, type Measured } from "../features/speed";

export type FromBench = { type: "progress"; part: number } | { type: "done"; measured: Measured } | { type: "error"; message: string };

// In video frames. Own choice, set in docs/research/ps1-3d-design.md, 5.2.
const WARM_UP = 120;
const FRAMES = 600;
const PLAYSTATION = 3;
/** What `Emulator.set_drawing` takes. */
const [DRAWN, LEFT_OUT, COUNTED] = [0, 1, 2];
/** Every pass runs the scene from its start. The counting one also warms the code up. */
const PASSES = 4;

const post = (message: FromBench) => self.postMessage(message);
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

self.onmessage = async () => {
  try {
    post({ type: "done", measured: await measure() });
  } catch (error) {
    post({ type: "error", message: String(error) });
  }
};

async function measure(): Promise<Measured> {
  const { memory } = await init();
  const program = ps1Scene();
  let picture = new Uint8Array(0);
  let passes = 0;

  const run = async (drawing: number, paced: boolean) => {
    const emulator = new Emulator(program, undefined, PLAYSTATION);
    const rate = emulator.frame_rate();
    const frame = () => {
      const start = performance.now();
      emulator.run_frame();
      const length = emulator.frame_len();
      if (picture.length !== length) picture = new Uint8Array(length);
      picture.set(new Uint8Array(memory.buffer, emulator.frame_ptr(), length));
      return performance.now() - start;
    };
    const frames = async (count: number, done: number) => {
      const times: number[] = [];
      let due = performance.now();
      const start = due;
      for (let i = 0; i < count; i++) {
        if (paced) {
          // Late frames follow at once, as in play.
          due += 1000 / rate;
          const rest = due - performance.now();
          if (rest > 0) await sleep(rest);
        }
        times.push(frame());
        // One message a second or so: next to nothing beside sixty frames.
        if (i % 60 === 59) post({ type: "progress", part: (passes + (done + i + 1) / (WARM_UP + FRAMES)) / PASSES });
      }
      return { times, total: performance.now() - start };
    };

    // Counting begins with the measured frames.
    emulator.set_drawing(drawing === COUNTED ? LEFT_OUT : drawing);
    await frames(WARM_UP, 0);
    emulator.set_drawing(drawing);
    const before = emulator.work();
    const { times, total } = await frames(FRAMES, WARM_UP);
    const work = Array.from(emulator.work(), (count, i) => (count - (before[i] ?? 0)) / FRAMES);
    const stopped = emulator.stopped();
    emulator.free();
    if (stopped !== undefined) throw new Error(`the scene stopped: ${stopped}`);
    passes++;
    // With rests between, only the frames themselves count.
    return { ...timesOf(times, paced ? times.reduce((sum, time) => sum + time, 0) : total), rate, work };
  };

  const { work, rate } = await run(COUNTED, false);
  const flatOut = await run(DRAWN, false);
  const paced = await run(DRAWN, true);
  const undrawn = await run(LEFT_OUT, false);
  const only = ({ median, slow, worst, mean }: typeof flatOut) => ({ median, slow, worst, mean });
  return { frames: FRAMES, warmUp: WARM_UP, rate, flatOut: only(flatOut), paced: only(paced), undrawnMean: undrawn.mean, clockStep: clockStep(), work };
}

/** Browsers round their clock, some to a whole millisecond. */
function clockStep(): number {
  let smallest = Number.POSITIVE_INFINITY;
  for (let i = 0; i < 20; i++) {
    const start = performance.now();
    let now = start;
    while (now === start) now = performance.now();
    smallest = Math.min(smallest, now - start);
  }
  return smallest;
}
