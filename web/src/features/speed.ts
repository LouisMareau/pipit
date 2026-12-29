// The figures of the speed page (bench.html) and the text it gives. No DOM, so
// that Node can test it. The method is in docs/research/ps1-3d-design.md, 5.2.

/** Milliseconds of the measured frames. */
export interface Times {
  median: number;
  /** The slow frame: 95 of 100 took no longer. */
  slow: number;
  worst: number;
  mean: number;
}

/** What the worker found out. */
export interface Measured {
  frames: number;
  warmUp: number;
  /** The scene's frames in a second on a console. */
  rate: number;
  /** One frame straight after the other. */
  flatOut: Times;
  /** At the console's pace, with rests between. */
  paced: Times;
  /** The mean without drawing, flat out. */
  undrawnMean: number;
  /** The smallest step of the browser's clock that was seen, in ms. */
  clockStep: number;
  /** For each frame: instructions, 3D commands, triangles, their pixels, those blended. */
  work: number[];
}

export interface Surroundings {
  scene: string;
  version: string;
  date: string;
  /** Label and value, as the browser tells them. */
  device: [string, string][];
  /** The page was out of sight for a while: the figures do not count. */
  hidden: boolean;
}

/** `total` is the time of all frames together, exact even where the clock is coarse. */
export function timesOf(frames: number[], total: number): Times {
  const sorted = [...frames].sort((a, b) => a - b);
  const within = (percent: number) => sorted[Math.max(1, Math.ceil((sorted.length * percent) / 100)) - 1] ?? 0;
  return { median: within(50), slow: within(95), worst: within(100), mean: total / frames.length };
}

/** The figure the 10 ms rule looks at: the slower of the two ways. */
export const slowFrame = (measured: Measured) => Math.max(measured.flatOut.slow, measured.paced.slow);

export function report(measured: Measured, around: Surroundings): string {
  const ms = (time: number) => `${time.toFixed(2)} ms`;
  const way = (times: Times) => `median ${ms(times.median)}, slow frame ${ms(times.slow)}, worst ${ms(times.worst)}, mean ${ms(times.mean)}`;
  const [instructions, commands, triangles, pixels, blended] = measured.work.map((count) => Math.round(count).toLocaleString("en"));
  return [
    `Pipit speed check: slow frame ${ms(slowFrame(measured))}`,
    ...(around.hidden ? ["DOES NOT COUNT: the page was out of sight during the check. Run it again."] : []),
    "",
    `Flat out: ${way(measured.flatOut)}`,
    `Paced (${measured.rate.toFixed(2)} a second): ${way(measured.paced)}`,
    `Split of the flat-out mean: software picture ${ms(measured.flatOut.mean - measured.undrawnMean)}, processor, 3D unit and the rest ${ms(measured.undrawnMean)}`,
    `Slow frame: 95 of 100 frames took no longer. ${measured.frames} frames each way after ${measured.warmUp} to warm up; clock step ${measured.clockStep.toFixed(3)} ms.`,
    "",
    `Scene: ${around.scene}`,
    `In a frame: ${instructions} instructions, ${commands} 3D commands, ${triangles} triangles, ${pixels} pixels (${blended} blended)`,
    `Pipit: ${around.version}`,
    `Date: ${around.date}`,
    ...around.device.map(([label, value]) => `${label}: ${value}`),
  ].join("\n");
}
