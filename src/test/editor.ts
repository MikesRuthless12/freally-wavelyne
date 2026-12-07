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

import { act } from '@testing-library/react';

import type { EditorNote } from '../bindings/EditorNote';
import type { EditorView } from '../bindings/EditorView';
import { GUTTER_WIDTH, ROW_HEIGHT, rowOf, rowsOf } from '../components/editors/pianoroll/layout';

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

// ⛔ **THE ROLL, AS ITS TESTS DRIVE IT** (TASK-437E, 437R, 437T): the zoom every roll test
// opens at, where a pitch and a tick are drawn on it, the box jsdom never lays out, and the
// turns an edit takes to land. ⚠ Each was copied into every file that drove the roll.

/** The zoom a roll test opens at: a tenth of a pixel a tick. */
export const ROLL_PIXELS_PER_TICK = 0.1;

/** The middle of `pitch`'s row, in client pixels, on an unscrolled, unfolded roll in C major. */
export const rowY = (pitch: number): number =>
  rowOf(pitch, rowsOf({ root: 0, kind: 'major' }, false)) * ROW_HEIGHT + ROW_HEIGHT / 2;

/** Where `tick` is drawn, in client pixels, at [[ROLL_PIXELS_PER_TICK]] and no scroll. */
export const tickX = (tick: number): number => GUTTER_WIDTH + tick * ROLL_PIXELS_PER_TICK;

/** `element`, given a box 2 000 pixels wide and `height` tall at the origin. */
export function sized(element: HTMLElement, height = 3_000): HTMLElement {
  element.getBoundingClientRect = () =>
    ({
      left: 0,
      top: 0,
      width: 2_000,
      height,
      right: 2_000,
      bottom: height,
      x: 0,
      y: 0,
    }) as DOMRect;
  return element;
}

/** Runs `run` inside `act`, then lets ten microtask turns pass so the edit it began lands. */
export async function settle(run: () => void | Promise<unknown> = () => undefined): Promise<void> {
  await act(async () => {
    await run();
    for (let turn = 0; turn < 10; turn += 1) await Promise.resolve();
  });
}
