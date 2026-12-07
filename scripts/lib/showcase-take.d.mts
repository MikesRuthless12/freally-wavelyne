/**
 * ⛔ **Types for the half of `showcase-take.mjs` the camera uses**
 * (`showcase/director.ts`). ⚠ Hand-written and minimal, the rule
 * `files.d.mts` and `version.d.mts` keep: only what TypeScript imports.
 */

/** The frame each tick of a constant-rate video shows. */
export function frameIndices(times: readonly number[], end: number, fps: number): number[];

/** One frame every `every` seconds, to look at a take by. */
export function peekFrames(
  times: readonly number[],
  end: number,
  every?: number,
): { second: number; index: number }[];

/** A mark: `now` in seconds from the take's first frame. */
export function markAt(first: number | undefined, now: number, name: string): number;

/** A take's clock, which can stop and go on. */
export class TakeClock {
  first: number | undefined;
  pausedAt: number | null;
  skipped: number;
  /** A frame's time on the take's clock, or `null` while paused. */
  frame(at: number): number | null;
  pause(wall: number): void;
  resume(wall: number): void;
  now(wall: number): number;
  mark(wall: number, name: string): number;
}

/** A JPEG's size, from its first start-of-frame marker. */
export function jpegSize(bytes: Uint8Array): { width: number; height: number } | null;
