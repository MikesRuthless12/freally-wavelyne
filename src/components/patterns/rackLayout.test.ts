/**
 * ⛔⛔ **THE RACK'S DRAWING RULES** — TASK-398C (owner, 2026-10-31: *"it needs
 * to look better and more polished like FL Studio's … the same way to change
 * the number of steps, and have the midi in the pattern so that you can see
 * your midi"*; *"with the ability to see the velocity's, etc."*).
 *
 * ▶ Each rule a pure function the rack draws through, so the rows, the dimmed
 * steps, the preview and the graph cannot disagree about what a step is.
 */

import { describe, expect, it } from 'vitest';

import { fixtureNote } from '../../test/editor';
import { hitsByCell, swingLate, velocityKey } from '../editors/drumgrid/layout';

import {
  LANE,
  groupOf,
  isMelody,
  laneKey,
  laneValueAt,
  litShare,
  previewOf,
  shownSteps,
} from './rackLayout';

describe('⛔⛔ TASK-398C — the rack’s drawing rules', () => {
  it('⛔ draws the pattern’s steps, then dimmed ones to the next bar and one bar more', () => {
    expect(shownSteps(16, 16, 256), 'one bar: and one dimmed bar').toBe(32);
    expect(shownSteps(12, 16, 256), 'twelve: to the bar, and one more').toBe(32);
    expect(shownSteps(20, 16, 256)).toBe(48);
    // ⚠ Never past what the pattern may be.
    expect(shownSteps(256, 16, 256), 'the longest has nothing dimmed').toBe(256);
    expect(shownSteps(250, 16, 256)).toBe(256);
    expect(shownSteps(63, 4, 64)).toBe(64);
  });

  it('⛔ steps go in groups of four, shaded in turn', () => {
    expect([0, 1, 2, 3, 4, 7, 8, 12].map(groupOf)).toEqual([
      'a',
      'a',
      'a',
      'a',
      'b',
      'b',
      'a',
      'b',
    ]);
  });

  it('⛔ a step’s brightness is its velocity, and the quietest is still lit', () => {
    expect(litShare(127)).toBe(100);
    expect(litShare(1)).toBeGreaterThanOrEqual(30);
    expect(litShare(64)).toBeGreaterThan(litShare(32));
  });

  describe('⛔⛔ the MIDI in the pattern: a melody is shown, never squeezed into steps', () => {
    const step = (at: number, over: Parameters<typeof fixtureNote>[0] = {}) =>
      fixtureNote({ id: `n-${at}`, startTick: at * 240, lengthTicks: 240, pitch: 60, ...over });
    const melody = (notes: ReturnType<typeof fixtureNote>[]) =>
      isMelody(notes, 60, 240, hitsByCell(notes, 240, 16, 0, 960, []), []);

    it('steps on the row’s note, one a step, are steps', () => {
      expect(melody([])).toBe(false);
      expect(melody([step(0), step(4), step(8)])).toBe(false);
      // ⚠ A shorter note is still a step.
      expect(melody([step(1, { lengthTicks: 120 })])).toBe(false);
    });

    it('a note at another pitch is a melody', () => {
      expect(melody([step(0), step(2, { pitch: 62 })])).toBe(true);
    });

    it('a note off its step is a melody', () => {
      expect(melody([step(0), step(1, { startTick: 300 })])).toBe(true);
    });

    it('a note longer than a step is a melody', () => {
      expect(melody([step(0, { lengthTicks: 480 })])).toBe(true);
    });

    it('two notes in one step are a melody', () => {
      expect(melody([step(0), step(0, { id: 'again' })])).toBe(true);
    });

    it('a swung off-beat step is still a step', () => {
      // ⚠ The grid’s own swing rule: the second sixteenth sits late.
      const late = swingLate(20, 960);
      const swung = fixtureNote({ id: 's', startTick: 240 + late, lengthTicks: 240, pitch: 60 });
      expect(isMelody([swung], 60, 240, hitsByCell([swung], 240, 16, 20, 960, []), [])).toBe(false);
    });
  });

  it('⛔ the preview puts the highest note at the top, across the pattern’s length', () => {
    const notes = [
      fixtureNote({ id: 'a', startTick: 0, lengthTicks: 960, pitch: 48 }),
      fixtureNote({ id: 'b', startTick: 960, lengthTicks: 960, pitch: 60 }),
      fixtureNote({ id: 'c', startTick: 1920, lengthTicks: 960, pitch: 54 }),
      // ⚠ Past the pattern: not drawn.
      fixtureNote({ id: 'd', startTick: 3840, lengthTicks: 960, pitch: 72 }),
    ];
    const drawn = previewOf(notes, 3840);
    expect(drawn.map((note) => note.top)).toEqual([1, 0, 0.5]);
    expect(drawn.map((note) => note.left)).toEqual([0, 0.25, 0.5]);
    expect(drawn.map((note) => note.width)).toEqual([0.25, 0.25, 0.25]);
    // ⚠ One pitch has no span: the middle.
    expect(previewOf([notes[0] as ReturnType<typeof fixtureNote>], 3840)[0]?.top).toBe(0.5);
  });

  describe('⛔⛔ the graph’s lanes', () => {
    it('reads each value a step carries', () => {
      const note = fixtureNote({
        velocity: 90,
        chance: 40,
        velocityDeviation: 7,
        pan: -30,
        fine: 12,
      });
      expect(LANE.velocity.read(note)).toBe(90);
      expect(LANE.pan.read(note)).toBe(-30);
      expect(LANE.fine.read(note)).toBe(12);
      expect(LANE.chance.read(note)).toBe(40);
      expect(LANE.spread.read(note)).toBe(7);
    });

    it('a point in a column is the lane’s value there: velocity from its foot, pan from its middle', () => {
      expect(laneValueAt('velocity', 100, 40, 100)).toBe(127);
      expect(laneValueAt('velocity', 100, 40, 140)).toBe(1);
      expect(laneValueAt('pan', 100, 40, 100)).toBe(100);
      expect(laneValueAt('pan', 100, 40, 120)).toBe(0);
      expect(laneValueAt('pan', 100, 40, 140)).toBe(-100);
      expect(laneValueAt('chance', 100, 40, 200), 'past the foot is the foot').toBe(0);
    });

    it('the keys move a column as a slider does, held to its range', () => {
      expect(laneKey('pan', 'ArrowUp', false, 0)).toBe(1);
      expect(laneKey('pan', 'ArrowDown', true, 0)).toBe(-10);
      expect(laneKey('pan', 'Home', false, 30)).toBe(-100);
      expect(laneKey('fine', 'End', false, 0)).toBe(100);
      expect(laneKey('chance', 'ArrowUp', false, 100), 'held at the top').toBe(100);
      expect(laneKey('pan', 'a', false, 0)).toBeNull();
    });

    it('⛔ the velocity lane’s keys are the drum grid’s, key for key — one table of them', () => {
      const keys = ['ArrowUp', 'ArrowRight', 'ArrowDown', 'ArrowLeft', 'PageUp', 'PageDown'];
      for (const key of [...keys, 'Home', 'End', 'a'])
        for (const shift of [false, true])
          for (const value of [1, 5, 64, 120, 127])
            expect(laneKey('velocity', key, shift, value), key).toBe(
              velocityKey(key, shift, value),
            );
    });

    it('says each value the way a producer reads it', () => {
      expect(LANE.pan.text(-50)).toBe('L50');
      expect(LANE.pan.text(0)).toBe('C');
      expect(LANE.fine.text(25)).toBe('+25 ¢');
      expect(LANE.fine.text(-25)).toBe('−25 ¢');
      expect(LANE.chance.text(40)).toBe('40 %');
      expect(LANE.spread.text(7)).toBe('±7');
    });
  });
});
