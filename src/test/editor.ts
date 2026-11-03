/**
 * ⛔⛔ **ONE `EditorView` FIXTURE, FOR EVERY TEST THAT NEEDS ONE.**
 *
 * ⚠ **There were five copies of this object literal**, each listing the same
 * twenty fields by hand — and on 2026-09-16 all five had to be edited **three
 * times in one day**: once for B5-1's `ghosts` and `ghostChoices`, once for
 * B5-2/B5-3's per-note fields, and once for B5-9's `scaleLock`. ▶ That is
 * exactly the shape `src/test/arrangement.ts` was written to end, and this is
 * the same remedy applied to the editor's half.
 *
 * ▶ **The rule this follows is the product's own:** when two places can name a
 * shape, only one may be authoritative and the rest must derive it.
 * `EditorView` is generated from Rust; this is the one fixture built against it,
 * so a twenty-first field is one edit rather than five, and a field somebody
 * forgets is a compile error **here** rather than five files that no longer
 * build for reasons having nothing to do with what they test.
 *
 * ⚠ **The defaults are the QUIETEST possible clip, not a plausible one.** No
 * notes, no ghosts, no lock, nothing folded. ▶ A fixture carrying interesting
 * content makes a test that forgot to set the thing it cares about pass for the
 * wrong reason — so every caller states exactly what its case is about and
 * inherits the rest.
 */

import type { EditorNote } from '../bindings/EditorNote';
import type { EditorView } from '../bindings/EditorView';

// ⚠ **Not a second `FIXTURE_PPQ`.** ▶ `src/test/arrangement.ts` already exports
// one; two sibling fixture modules exporting the same name with the same value
// are two things that can drift, and a test importing from the wrong one would
// still compile.
export { FIXTURE_BAR, FIXTURE_PPQ } from './arrangement';
import { FIXTURE_BAR, FIXTURE_PPQ } from './arrangement';

/** A four-bar MIDI clip with nothing in it. */
export function emptyClip(over: Partial<EditorView> = {}): EditorView {
  return {
    clip: 'clip-1',
    sourceId: 'pattern-1',
    name: 'Verse',
    lengthTicks: FIXTURE_BAR,
    windowStartTick: 0,
    windowLengthTicks: FIXTURE_BAR,
    // ⚠ CRA3 — at bar 1, so the source and timeline axes agree unless a test
    // moves the clip.
    clipStartTick: 0,
    looping: false,
    resolved: [],
    ppq: FIXTURE_PPQ,
    scale: { root: 0, kind: 'major' },
    // ⚠ **Off.** B5-9 has its own gate; a fixture that locked would make every
    // pitch assertion in every other file secretly about the scale.
    scaleLock: false,
    notes: [],
    ccLanes: [],
    truncated: false,
    track: 'track-1',
    drumKit: false,
    drumLanes: [],
    // ⚠ TASK-380A: straight, and no drum machine on the track.
    swing: 0,
    drumMachine: null,
    // ⚠ TASK-380B: no Drum Map — every note plays its own pitch.
    drumMap: null,
    automation: [],
    automationMode: 'read',
    // ⚠ **B5-1: a roll with nothing behind it.** The ghost gate is its own
    // file — `pianoroll/ghosts.test.ts` and `ghosts_are_context_not_material.rs`.
    ghosts: [],
    ghostChoices: [],
    katas: [],
    ...over,
  };
}

/**
 * One note, certain and at exactly the velocity written.
 *
 * ⚠ **`chance: 100` and `velocityDeviation: 0`** — B5-2 and B5-3 have their own
 * gate, and a fixture note that sometimes did not play would make every
 * assertion about note COUNT intermittent.
 */
export function fixtureNote(over: Partial<EditorNote> = {}): EditorNote {
  return {
    id: 'n1',
    startTick: 0,
    lengthTicks: 480,
    pitch: 60,
    velocity: 100,
    chance: 100,
    velocityDeviation: 0,
    // ⚠ TASK-398C: centred and in tune, as every note before them was.
    pan: 0,
    fine: 0,
    ...over,
  };
}
