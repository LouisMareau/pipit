// Tells a frozen emulator from a slow one: a frame was asked for, and for five
// seconds nothing came back. Times are passed in, in milliseconds.

const FROZEN_MS = 5000;
/** How often `tick` is to be called. */
export const TICK_MS = 1000;

export class Watchdog {
  /** When the frame still owed was asked for; null when none is. */
  private since: number | null = null;
  private lastTick = 0;
  /** A PlayStation program that has stopped sends no more frames, and is not frozen. */
  private ended = false;

  /** Forgets what is owed: the game was paused, or another one is loading. */
  reset(now: number) {
    this.since = null;
    this.lastTick = now;
  }

  asked(now: number) {
    if (!this.ended) this.since ??= now;
  }

  /** A frame or a new game came; `last` when no frame is to follow it. */
  answered(last = false) {
    this.since = null;
    this.ended = last;
  }

  /** Whether the emulator has frozen. */
  tick(now: number, visible: boolean): boolean {
    // After a late tick the page itself was held up (a sleeping laptop, a busy
    // tab), and an answer may be waiting in its queue.
    const late = now - this.lastTick > 2 * TICK_MS;
    this.lastTick = now;
    if (this.since === null) return false;
    if (late || !visible) {
      this.since = now;
      return false;
    }
    return now - this.since >= FROZEN_MS;
  }
}
