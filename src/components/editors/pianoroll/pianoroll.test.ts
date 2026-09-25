/**
 * ⛔ **The piano roll's geometry** — TASK-055, FR-021.
 *
 * ⚠ Pure numbers, no canvas. Everything the roll draws and everything it hits
 * is computed by `layout.ts`, so the whole surface is testable without
 * rendering a pixel — which is how the arrangement's equivalent caught a
 * 57-second query and a banding bug that no screenshot would have shown.
 */

import { describe, expect, it } from 'vitest';

import { fixtureNote } from '../../../test/editor';
import type { Scale } from '../../../bindings/Scale';
import { pitchName } from '../../../lib/notes';

import {
  EDGE_GRAB,
  MAX_PITCH,
  MIN_PITCH,
  hitTest,
  inScale,
  isBlack,
  noteBox,
  notesInBox,
  pitchToY,
  rollHeight,
  rowsOf,
  tickToX,
  xToTick,
  yToPitch,
  type RollLayout,
} from './layout';

const C_MAJOR: Scale = { root: 0, kind: 'major' };

function layout(over: Partial<RollLayout> = {}): RollLayout {
  return {
    rows: rowsOf(C_MAJOR, false),
    rowHeight: 10,
    scrollY: 0,
    scrollTicks: 0,
    pixelsPerTick: 0.1,
    ...over,
  };
}

// ⚠ **The shared fixture**, not a sixth copy — `src/test/editor.ts` exists
// because five of these had to be edited three times in one day.
const note = fixtureNote;

describe('which pitches the roll draws', () => {
  it('⛔ runs HIGH at the top, like every piano roll there is', () => {
    // `gestures/commands` says moveUp is lanes:-1 for exactly this reason. A
    // roll that ran the other way would make the arrow keys move the wrong way.
    const rows = rowsOf(C_MAJOR, false);
    expect(rows[0]).toBe(MAX_PITCH);
    expect(rows[rows.length - 1]).toBe(MIN_PITCH);
    expect(rows).toHaveLength(128);
  });

  it('⛔ folding draws one row per pitch that BELONGS, not a filtered 128', () => {
    // A drawing that skipped rows instead would leave the gaps a fold exists to
    // close.
    const folded = rowsOf(C_MAJOR, true);
    expect(folded).toHaveLength(75);
    expect(folded.every((pitch) => inScale(pitch, C_MAJOR))).toBe(true);
    // ⚠ Still descending — folding changes which rows, never which way up.
    expect(folded[0] ?? 0).toBeGreaterThan(folded[folded.length - 1] ?? 0);
  });

  it('⚠ a folded roll is shorter, which is the whole point of folding', () => {
    const open = layout({ rows: rowsOf(C_MAJOR, false) });
    const shut = layout({ rows: rowsOf(C_MAJOR, true) });
    expect(rollHeight(shut)).toBeLessThan(rollHeight(open));
  });
});

describe('the scale', () => {
  it('⛔ agrees with the Rust the project holds', () => {
    // The roll dims what the model calls out of key. Two answers would draw a
    // key the project does not agree with — so this is the same arithmetic,
    // asserted against the same cases `the_project_has_a_scale.rs` asserts.
    expect(inScale(60, C_MAJOR)).toBe(true);
    expect(inScale(61, C_MAJOR)).toBe(false);

    const dMinor: Scale = { root: 2, kind: 'minor' };
    for (const pitch of [62, 64, 65, 67, 69, 70, 72]) {
      expect(inScale(pitch, dMinor)).toBe(true);
    }
    for (const pitch of [63, 66, 68, 71]) {
      expect(inScale(pitch, dMinor)).toBe(false);
    }
  });

  it('⚠ holds in every octave', () => {
    for (let octave = 0; octave < 10; octave += 1) {
      const c = octave * 12;
      if (c > 120) break;
      expect(inScale(c, C_MAJOR)).toBe(true);
      expect(inScale(c + 1, C_MAJOR)).toBe(false);
    }
  });

  it('⚠ chromatic dims nothing', () => {
    const every: Scale = { root: 7, kind: 'chromatic' };
    for (let pitch = 0; pitch <= 127; pitch += 1) {
      expect(inScale(pitch, every)).toBe(true);
    }
  });
});

describe('the keyboard gutter', () => {
  it('names middle C as C4', () => {
    // Ableton, Logic and Cubase all do. FL calls it C5; the difference is one
    // line here rather than a number sprinkled through the drawing.
    expect(pitchName(60)).toBe('C4');
    expect(pitchName(0)).toBe('C-1');
    expect(pitchName(61)).toBe('C#4');
    expect(pitchName(127)).toBe('G9');
  });

  it('knows the black keys', () => {
    expect(isBlack(61)).toBe(true);
    expect(isBlack(60)).toBe(false);
    // ⚠ In every octave, not only the middle one.
    expect(isBlack(1)).toBe(true);
    expect(isBlack(120)).toBe(false);
  });
});

describe('converting between the model and the surface', () => {
  it('ticks and pixels round-trip', () => {
    const at = layout({ scrollTicks: 960, pixelsPerTick: 0.25 });
    expect(tickToX(960, at)).toBe(0);
    expect(tickToX(1920, at)).toBe(240);
    expect(xToTick(240, at)).toBeCloseTo(1920, 6);
  });

  it('⛔ a pitch the roll does NOT draw has no y at all', () => {
    // Which happens whenever notes are folded and the note is out of key. A
    // caller that drew it at row zero would put every accidental on the top
    // line.
    const folded = layout({ rows: rowsOf(C_MAJOR, true) });
    expect(pitchToY(60, folded)).not.toBeNull();
    expect(pitchToY(61, folded)).toBeNull();
    expect(noteBox(note({ pitch: 61 }), folded)).toBeNull();
  });

  it('pitches and rows round-trip', () => {
    const at = layout({ rowHeight: 10 });
    const y = pitchToY(60, at);
    expect(y).not.toBeNull();
    expect(yToPitch((y ?? 0) + 1, at)).toBe(60);
  });

  it('⚠ a number that is not a MIDI pitch has no y either', () => {
    // ⚠ `rowOf` answers from a 128-entry table. An index that is not one of its
    // entries — past either end, or a fraction — has to mean *not drawn*, which
    // is what the `rows.indexOf` it replaced answered.
    const at = layout();
    expect(pitchToY(128, at)).toBeNull();
    expect(pitchToY(-1, at)).toBeNull();
    expect(pitchToY(60.5, at)).toBeNull();
  });

  it('⚠ past either end there is no pitch, rather than a clamped one', () => {
    const at = layout();
    expect(yToPitch(-40, at)).toBeNull();
    expect(yToPitch(rollHeight(at) + 40, at)).toBeNull();
  });
});

describe('what is under the pointer', () => {
  it('⛔ the EDGES resize and the middle moves', () => {
    const at = layout({ pixelsPerTick: 1 });
    const notes = [note({ startTick: 100, lengthTicks: 300 })];
    const y = (pitchToY(60, at) ?? 0) + 1;

    expect(hitTest(notes, 102, y, at)?.part).toBe('start');
    expect(hitTest(notes, 250, y, at)?.part).toBe('body');
    expect(hitTest(notes, 398, y, at)?.part).toBe('end');
  });

  it('⛔ a note too short for two grab targets is all BODY', () => {
    // Otherwise a short note could only ever be resized, never moved — and a
    // sixteenth at a sensible zoom is exactly that short.
    const at = layout({ pixelsPerTick: 1 });
    const tiny = [note({ startTick: 0, lengthTicks: EDGE_GRAB })];
    const y = (pitchToY(60, at) ?? 0) + 1;
    const middle = hitTest(tiny, EDGE_GRAB / 2, y, at);
    expect(middle?.part).toBe('body');
  });

  it('⚠ the LAST note drawn is the one grabbed', () => {
    // Notes are drawn in order and the last is on top. Returning the first
    // would let a producer grab one they cannot see.
    const at = layout({ pixelsPerTick: 1 });
    const stacked = [
      note({ id: 'under', startTick: 0, lengthTicks: 400 }),
      note({ id: 'over', startTick: 0, lengthTicks: 400 }),
    ];
    const y = (pitchToY(60, at) ?? 0) + 1;
    expect(hitTest(stacked, 200, y, at)?.note.id).toBe('over');
  });

  it('misses the empty ground', () => {
    const at = layout({ pixelsPerTick: 1 });
    const notes = [note({ startTick: 100, lengthTicks: 100 })];
    const y = (pitchToY(60, at) ?? 0) + 1;
    expect(hitTest(notes, 500, y, at)).toBeNull();
    // ⚠ And the right pitch matters as much as the right tick.
    const other = (pitchToY(72, at) ?? 0) + 1;
    expect(hitTest(notes, 150, other, at)).toBeNull();
  });
});

describe('the marquee', () => {
  it('⛔ catches what it TOUCHES, not only what it contains', () => {
    const at = layout({ pixelsPerTick: 1 });
    const notes = [note({ id: 'long', startTick: 0, lengthTicks: 4000 })];
    const caught = notesInBox(notes, { x: 100, y: 0, width: 20, height: 2000 }, at);
    expect(caught).toEqual(['long']);
  });

  it('⚠ leaves out what it does not reach', () => {
    const at = layout({ pixelsPerTick: 1 });
    const notes = [note({ id: 'far', startTick: 5000, lengthTicks: 100 })];
    expect(notesInBox(notes, { x: 0, y: 0, width: 50, height: 2000 }, at)).toEqual([]);
  });

  it('⚠ a folded-out note cannot be caught, because it is not drawn', () => {
    const folded = layout({ rows: rowsOf(C_MAJOR, true), pixelsPerTick: 1 });
    const notes = [note({ id: 'sharp', pitch: 61, startTick: 0, lengthTicks: 400 })];
    expect(notesInBox(notes, { x: 0, y: 0, width: 4000, height: 4000 }, folded)).toEqual([]);
  });
});

describe('where a note is drawn', () => {
  it('⚠ is never narrower than two pixels', () => {
    // A note shorter than the zoom can express still has to be visible, or a
    // producer cannot find the one they need to lengthen.
    const at = layout({ pixelsPerTick: 0.0001 });
    const box = noteBox(note({ lengthTicks: 1 }), at);
    expect(box?.width).toBeGreaterThanOrEqual(2);
  });

  it('is as tall as its row', () => {
    const at = layout({ rowHeight: 12 });
    expect(noteBox(note(), at)?.height).toBe(12);
  });
});
