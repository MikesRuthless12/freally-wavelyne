/**
 * ⛔⛔ **ONE `ArrangementView` FIXTURE, FOR EVERY TEST THAT NEEDS ONE.**
 *
 * ⚠ **There were nine copies of this object literal**, each listing the same
 * thirteen fields by hand. That is the shape `src/test/snapshot.ts` already
 * records: a fourteenth field means nine edits, and a fourteenth field somebody
 * forgets means a test file that no longer compiles for a reason having nothing
 * to do with what it tests.
 *
 * ▶ **The rule this follows is the product's own:** when two places can name a
 * shape, only one may be authoritative and the rest must derive it.
 * `ArrangementView` is generated from Rust; this is the one fixture built
 * against it.
 *
 * ⚠ **The defaults are an EMPTY session at a known zoom, not a plausible one.**
 * A fixture carrying interesting content makes a test that forgot to set the
 * thing it cares about pass for the wrong reason — so every caller states
 * exactly what its case is about and inherits the rest.
 */

import type { ArrangementView } from '../bindings/ArrangementView';

/** Ticks per quarter note, as every fixture here uses it. */
export const FIXTURE_PPQ = 960;

/** One bar of 4/4 at [[FIXTURE_PPQ]]. */
export const FIXTURE_BAR = FIXTURE_PPQ * 4;

/**
 * An empty forty-bar session.
 *
 * ⚠ `snap: 'off'` — because a fixture that snapped would quietly
 * round the ticks a test asserts on, and the failure would read as arithmetic.
 */
export function emptyView(over: Partial<ArrangementView> = {}): ArrangementView {
  return {
    tracks: [],
    lengthTicks: FIXTURE_BAR * 40,
    contentEndTicks: FIXTURE_BAR * 40,
    maxLengthTicks: FIXTURE_BAR * 4000,
    maxLengthMinutes: 120,
    ppq: FIXTURE_PPQ,
    tempoMap: [{ tick: 0, bpm: 120, curve: 'instant' }],
    timeSigMap: [{ tick: 0, numerator: 4, denominator: 4 }],
    loopSpan: { start: 0, end: FIXTURE_BAR * 4, enabled: false },
    markers: [],
    settings: {
      snap: 'off',
      metronome: false,
      scale: { root: 0, kind: 'major' },
      scaleLock: false,
      seed: 0,
      mixerView: 'full',
      masterEffectsOff: false,
    },
    lengthSeconds: 80,
    ...over,
  };
}
