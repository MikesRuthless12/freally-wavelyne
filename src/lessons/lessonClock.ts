/**
 * ⛔⛔ **THE LESSON CLOCKS' COUNTING ON THE PAGE** — Phase M5, TASK-407 (Handscore's owner
 * instruction 42, its TASK-276).
 *
 * Time counts while a lesson is open and the window is in view, and pauses when it is hidden or
 * nothing — no key, note or click — has come for two minutes. The bridge keeps the sums with the
 * progress (`lessons_clock_add`, in Wavelyne's data folder); this decides what to send it.
 *
 * ▶ Carried from Freally Handscore's `src/lessons/lessonClock.ts` at `7949472`, unchanged.
 */

/** No key, note or click for this long and the clocks pause. */
export const IDLE_MS = 120_000;

/** How often the counted time is handed to the bridge. */
export const SEND_EVERY_MS = 5_000;

/** The local day number (days since 1970-01-01 in this computer's time zone): days practised change at midnight here. */
export function localDay(at: Date): number {
  return Math.floor((at.getTime() - at.getTimezoneOffset() * 60_000) / 86_400_000);
}

export class ActivityClock {
  private visible = true;
  private lastActivity: number;
  private lastTick: number;
  /** Milliseconds counted and not yet sent. */
  private pending = 0;

  constructor(now: number) {
    this.lastActivity = now;
    this.lastTick = now;
  }

  /** A key, a note or a click. */
  activity(now: number): void {
    this.count(now);
    this.lastActivity = now;
  }

  /** The window shown or hidden. */
  setVisible(visible: boolean, now: number): void {
    this.count(now);
    this.visible = visible;
  }

  /** Whether the clocks are running now. */
  running(now: number): boolean {
    return this.visible && now - this.lastActivity <= IDLE_MS;
  }

  /** Count the time since the last call: only what was in view and within two minutes of activity. */
  private count(now: number): void {
    const from = this.lastTick;
    this.lastTick = now;
    if (!this.visible || now <= from) return;
    const idleFrom = this.lastActivity + IDLE_MS;
    this.pending += Math.max(0, Math.min(now, idleFrom) - from);
  }

  /** The whole seconds counted since the last take, keeping the remainder for next time. */
  take(now: number): number {
    this.count(now);
    const seconds = Math.floor(this.pending / 1000);
    this.pending -= seconds * 1000;
    return seconds;
  }
}
