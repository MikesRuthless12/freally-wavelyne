/**
 * ⛔⛔ **WHAT A LESSON ASKS THE STAGE TO LIGHT** — Phase M5, TASK-401 (Handscore's FR-096, FR-098,
 * FR-137, TASK-314): Wait mode's next keys lit, the keys' names fading as the learner comes on, a
 * guitar lesson's dots on the neck and a finger-drumming lesson's pads.
 *
 * ▶ Handscore's `StageView` read its lessons store for these. ⛔ **Here it never may**: the lessons
 * load with their panel, through one `import()` (`components/lessons/lazy.test.ts`), and the stage's
 * view loads with the window (`stage/lazy.test.ts`) — an import of the store would bring the whole
 * of it into the window's first chunk. So the store **publishes** what the stage should show here
 * (`score/state/lessons.ts`, as each change lands), and `StageView` reads this alone. Until the
 * Lessons panel has ever loaded, and once a lesson leaves, it is [`NO_GUIDES`]: nothing lit, every
 * name whole, nothing on the neck or the pads.
 *
 * ⚠ The pads are guided **by pitch**: which pad plays a note is the stage's own layout (the pad
 * controller's notes, `StageView`'s `input`), so the store hands over the run and the stage maps it
 * ([`padsGuide`]).
 */

import { create } from 'zustand';

import type { TakeState } from '../score/state/lessons';
import type { NeckGuide } from '../stage/frets/dots';
import type { PadsGuide } from '../stage/pads/layer';

export interface LessonGuides {
  /** Wait mode's next keys (and an ear drill's given note), lit on the stage; none outside them. */
  readonly lit: readonly number[];
  /** How much of each key's name shows, 0–1 (FR-098); whole outside a lesson. */
  readonly labelFade: number;
  /** A guitar lesson's dots on the neck (TASK-314); `off` in any other lesson and outside them. */
  readonly neck: NeckGuide;
  /**
   * The run a finger-drumming lesson guides the pads by (FR-137) — mapped to the stage's own pads
   * by [`padsGuide`]; `null` in any other lesson and outside them.
   */
  readonly pads: TakeState | null;
}

const NOTHING_LIT: readonly number[] = [];

/** No lesson on the stage. */
export const NO_GUIDES: LessonGuides = {
  lit: NOTHING_LIT,
  labelFade: 1,
  neck: { mode: 'off' },
  pads: null,
};

export const useLessonGuides = create<LessonGuides>(() => NO_GUIDES);

const IDLE: TakeState = { kind: 'idle' };

/**
 * A finger-drumming run's guide on the pads, each pad playing its note in `notes` (FR-137): Wait
 * mode's next pads glowing and its wrong one flashing; in tempo, each due pad from a beat before.
 * `null` (no drumming lesson): off.
 */
export function padsGuide(
  take: TakeState | null,
  notes: readonly number[],
): { guiding: PadsGuide; wrong: number[] } {
  const run = take ?? IDLE;
  const padsOf = (pitches: readonly number[]) =>
    notes.flatMap((note, pad) => (pitches.includes(note) ? [pad] : []));
  if (run.kind === 'waiting')
    return {
      guiding: { mode: 'wait', next: padsOf(run.next) },
      wrong: run.wrong === null ? [] : padsOf([run.wrong]),
    };
  if (run.kind === 'countIn' || run.kind === 'playing')
    return { guiding: { mode: 'tempo' }, wrong: [] };
  return { guiding: { mode: 'off' }, wrong: [] };
}

const sameNumbers = (a: readonly number[], b: readonly number[]) =>
  a === b || (a.length === b.length && a.every((n, i) => n === b[i]));

/** Whether two neck guides draw the same dots (a new object for the same guide draws nothing). */
function sameNeck(a: NeckGuide, b: NeckGuide): boolean {
  if (a.mode !== b.mode) return false;
  switch (a.mode) {
    case 'next':
      return b.mode === 'next' && sameNumbers(a.pitches, b.pitches);
    case 'tempo':
      return b.mode === 'tempo' && a.leadMs === b.leadMs;
    case 'wait':
    case 'shape':
      // ⚠ Places: told again rather than compared (the store never sends these two).
      return false;
    default:
      return true;
  }
}

/**
 * ⛔ **What the stage should show now** — set by the lessons' store as it changes; ⚠ only what
 * changed is set, so a store change that moves no guide re-draws no stage.
 */
export function publishLessonGuides(next: LessonGuides): void {
  const now = useLessonGuides.getState();
  const change: Partial<{ -readonly [K in keyof LessonGuides]: LessonGuides[K] }> = {};
  if (!sameNumbers(now.lit, next.lit)) change.lit = next.lit;
  if (now.labelFade !== next.labelFade) change.labelFade = next.labelFade;
  if (!sameNeck(now.neck, next.neck)) change.neck = next.neck;
  if (now.pads !== next.pads) change.pads = next.pads;
  if (Object.keys(change).length > 0) useLessonGuides.setState(change);
}

/** ⚠ For the tests, which share one module between cases. */
export function resetLessonGuidesForTest(): void {
  useLessonGuides.setState(NO_GUIDES);
}
