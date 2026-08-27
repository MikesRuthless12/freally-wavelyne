/**
 * ⛔ **The shared editor gesture layer** — TASK-054, FR-021.
 *
 * The roadmap's rule for this task is that **a second implementation of any of
 * these gestures is a defect**, so these tests are the specification the piano
 * roll, the drum grid, the automation lane and the arrangement all have to
 * agree with. Each one is a sentence from FR-021.
 */

import { describe, expect, it } from 'vitest';

import {
  afterClick,
  afterMarquee,
  clickIntent,
  commandFor,
  duplicateOffset,
  isEditorAction,
  kindOf,
  marqueeRect,
  NO_MODIFIERS,
  overlaps,
  PointerGesture,
  targetsOf,
  THRESHOLD_PX,
  toggle,
  type Modifiers,
} from './index';

const held = (over: Partial<Modifiers> = {}): Modifiers => ({ ...NO_MODIFIERS, ...over });
const body = { id: 'a', part: 'body' } as const;

describe('what a press means', () => {
  it('⛔ empty ground is a marquee, whatever is held', () => {
    expect(kindOf(null, NO_MODIFIERS)).toBe('marquee');
    expect(kindOf(null, held({ mod: true, shift: true, alt: true }))).toBe('marquee');
  });

  it('⛔ an edge resizes, whatever is held', () => {
    // FR-021's *edge-drag length*. A producer reaching for an edge has already
    // said what they mean, and letting a modifier turn it into a copy would
    // make the edge unreliable — which is worse than not having it.
    expect(kindOf({ id: 'a', part: 'start' }, NO_MODIFIERS)).toBe('resize-start');
    expect(kindOf({ id: 'a', part: 'end' }, held({ mod: true }))).toBe('resize-end');
    expect(kindOf({ id: 'a', part: 'start' }, held({ alt: true }))).toBe('resize-start');
  });

  it('⛔ a body moves, and Mod or Alt copies', () => {
    expect(kindOf(body, NO_MODIFIERS)).toBe('move');
    // FR-021 names `Ctrl/Cmd`-drag…
    expect(kindOf(body, held({ mod: true }))).toBe('copy');
    // …and `Alt` is what the arrangement shipped with at TASK-048. Both, so
    // satisfying the spec does not take a gesture out of a producer's fingers.
    expect(kindOf(body, held({ alt: true }))).toBe('copy');
  });

  it('⛔ the middle button always moves', () => {
    // FR-021's *middle-drag move*: the one that works whichever modifier is
    // being held for something else.
    expect(kindOf(body, held({ middle: true }))).toBe('move');
    expect(kindOf(body, held({ middle: true, mod: true }))).toBe('move');
    expect(kindOf(body, held({ middle: true, alt: true }))).toBe('move');
  });
});

describe('the gesture from press to release', () => {
  it('⛔ a press that never moves far enough is NOT a drag', () => {
    // Every surface uses a still click for its own thing — the arrangement
    // locates the playhead with it. Reporting a zero-distance drag would make
    // every click a one-step move and fill the undo log with gestures nobody
    // made.
    const gesture = new PointerGesture();
    gesture.down({ x: 10, y: 10 }, body);
    const moved = gesture.move({ x: 10 + THRESHOLD_PX - 1, y: 10 });
    expect(moved?.dragging).toBe(false);
    expect(gesture.up()?.dragging).toBe(false);
  });

  it('⛔ once it IS a drag it stays one', () => {
    // A producer who overshoots and corrects must not have their drag turn
    // back into a click under them.
    const gesture = new PointerGesture();
    gesture.down({ x: 0, y: 0 }, body);
    expect(gesture.move({ x: THRESHOLD_PX + 5, y: 0 })?.dragging).toBe(true);
    expect(gesture.move({ x: 0, y: 0 })?.dragging).toBe(true);
    expect(gesture.up({ x: 0, y: 0 })?.dragging).toBe(true);
  });

  it('⚠ a move or a release with nothing in flight answers null', () => {
    const gesture = new PointerGesture();
    expect(gesture.move({ x: 5, y: 5 })).toBeNull();
    expect(gesture.up()).toBeNull();
    expect(gesture.active).toBe(false);
  });

  it('⛔ cancel abandons it, changing nothing', () => {
    // The OS takes a pointer when a touch becomes a scroll. A gesture left in
    // flight resumes on the next press — a producer's abandoned drag landing
    // on an item they never touched.
    const gesture = new PointerGesture();
    gesture.down({ x: 0, y: 0 }, body);
    gesture.move({ x: 100, y: 0 });
    gesture.cancel();
    expect(gesture.active).toBe(false);
    expect(gesture.kind).toBe('none');
    expect(gesture.move({ x: 200, y: 0 })).toBeNull();
  });

  it('the release reports where it ended', () => {
    const gesture = new PointerGesture();
    gesture.down({ x: 0, y: 0 }, body);
    const ended = gesture.up({ x: 40, y: 12 });
    expect(ended?.to).toEqual({ x: 40, y: 12 });
    expect(ended?.grab).toEqual(body);
    expect(gesture.active).toBe(false);
  });
});

describe('the marquee', () => {
  it('⚠ normalises whichever way it was dragged', () => {
    const gesture = new PointerGesture();
    gesture.down({ x: 100, y: 80 }, null);
    const motion = gesture.move({ x: 40, y: 20 });
    expect(motion).not.toBeNull();
    expect(marqueeRect(motion!)).toEqual({ x: 40, y: 20, width: 60, height: 60 });
  });

  it('⛔ catches what it TOUCHES, not only what it contains', () => {
    // A marquee that only caught what it fully contained would miss every clip
    // longer than the sweep, which is most of them.
    const swept = { x: 0, y: 0, width: 50, height: 50 };
    expect(overlaps(swept, { x: 40, y: 40, width: 1000, height: 20 })).toBe(true);
    expect(overlaps(swept, { x: 50, y: 0, width: 10, height: 10 })).toBe(false);
  });
});

describe('what a click does to the selection', () => {
  it('⛔ a plain click on something already selected KEEPS the selection', () => {
    // The single most reported selection bug in every DAW that has had it: a
    // producer selects eight clips, drags one, and seven are dropped on press.
    expect(clickIntent('b', ['a', 'b', 'c'], false)).toBe('keep');
    expect(afterClick('b', ['a', 'b', 'c'], false)).toEqual(['a', 'b', 'c']);
  });

  it('a plain click on anything else replaces', () => {
    expect(afterClick('d', ['a', 'b'], false)).toEqual(['d']);
  });

  it('⛔ Shift+click toggles', () => {
    expect(afterClick('b', ['a', 'b'], true)).toEqual(['a']);
    expect(afterClick('c', ['a', 'b'], true)).toEqual(['a', 'b', 'c']);
  });

  it('⚠ toggling preserves order, and cannot duplicate', () => {
    expect(toggle('a', ['a', 'b'])).toEqual(['b']);
    expect(toggle('c', ['a', 'b'])).toEqual(['a', 'b', 'c']);
  });

  it('⛔ a Shift-marquee ADDS rather than replacing', () => {
    // So a producer can sweep twice over two distant groups. Without it the
    // second sweep throws the first away and the only way to select both is to
    // zoom out until they share a screen.
    expect(afterMarquee(['c', 'd'], ['a', 'b'], true)).toEqual(['a', 'b', 'c', 'd']);
    expect(afterMarquee(['c', 'd'], ['a', 'b'], false)).toEqual(['c', 'd']);
    // ⚠ And it cannot double up on what was already caught.
    expect(afterMarquee(['b', 'c'], ['a', 'b'], true)).toEqual(['a', 'b', 'c']);
  });

  it('⛔ dragging an unselected item acts on THAT item', () => {
    expect(targetsOf('z', ['a', 'b'])).toEqual(['z']);
    expect(targetsOf('a', ['a', 'b'])).toEqual(['a', 'b']);
  });
});

describe('what the editor keys ask for', () => {
  it('⛔ every editor action maps to exactly one command', () => {
    expect(commandFor('editor.selectAll')).toEqual({ kind: 'selectAll' });
    expect(commandFor('editor.clearSelection')).toEqual({ kind: 'clearSelection' });
    expect(commandFor('editor.delete')).toEqual({ kind: 'delete' });
    expect(commandFor('editor.duplicateAfter')).toEqual({ kind: 'duplicateAfter' });
    expect(commandFor('editor.duplicateInPlace')).toEqual({ kind: 'duplicateInPlace' });
  });

  it('⛔ a nudge is in GRID STEPS, and up is negative', () => {
    // FR-021 says *nudge by snap*, so the surface multiplies by its own grid.
    // Up is negative because every one of these surfaces draws lane zero at the
    // top — track 1, and the piano roll's highest note.
    expect(commandFor('editor.nudgeLeft')).toEqual({
      kind: 'nudge',
      steps: -1,
      lanes: 0,
      leap: false,
    });
    expect(commandFor('editor.nudgeRight')).toEqual({
      kind: 'nudge',
      steps: 1,
      lanes: 0,
      leap: false,
    });
    expect(commandFor('editor.moveUp')).toEqual({
      kind: 'nudge',
      steps: 0,
      lanes: -1,
      leap: false,
    });
    expect(commandFor('editor.moveDown')).toEqual({
      kind: 'nudge',
      steps: 0,
      lanes: 1,
      leap: false,
    });
  });

  it('⛔ a LEAP is the same direction and a bigger distance', () => {
    // FR-021 gives `Shift+↑↓` *octave*. How far an octave is cannot be decided
    // here: in a roll folded to a scale it is however many rows that scale has,
    // and in the arrangement it is not an octave at all. So the command says
    // *leap* and the consumer says how far.
    expect(commandFor('editor.octaveUp')).toEqual({
      kind: 'nudge',
      steps: 0,
      lanes: -1,
      leap: true,
    });
    expect(commandFor('editor.octaveDown')).toEqual({
      kind: 'nudge',
      steps: 0,
      lanes: 1,
      leap: true,
    });
  });

  it('⚠ an action that is not the editors’ is left alone', () => {
    expect(commandFor('project.save')).toBeUndefined();
    expect(isEditorAction('project.save')).toBe(false);
    expect(isEditorAction('editor.delete')).toBe(true);
  });
});

describe('where a duplicate goes', () => {
  it('⛔ AFTER is one whole selection-width, not one per item', () => {
    // A chord of four notes duplicated after must stay a chord. Shifting each
    // by its own length fans it out into an arpeggio, which is a different
    // piece of music.
    const chord = [
      { start: 100, length: 40 },
      { start: 100, length: 40 },
      { start: 100, length: 40 },
    ];
    expect(duplicateOffset('duplicateAfter', chord)).toBe(40);

    const phrase = [
      { start: 0, length: 10 },
      { start: 90, length: 10 },
    ];
    expect(duplicateOffset('duplicateAfter', phrase)).toBe(100);
  });

  it('⛔ IN PLACE moves nothing', () => {
    expect(duplicateOffset('duplicateInPlace', [{ start: 5, length: 5 }])).toBe(0);
  });

  it('⚠ an empty selection is zero rather than an error', () => {
    expect(duplicateOffset('duplicateAfter', [])).toBe(0);
  });

  it('⚠ items of no length still move, or nothing appears to happen', () => {
    expect(duplicateOffset('duplicateAfter', [{ start: 8, length: 0 }])).toBe(1);
  });
});
