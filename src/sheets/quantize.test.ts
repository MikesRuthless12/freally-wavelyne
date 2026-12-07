import { describe, expect, it } from 'vitest';

import type { PlayedNote } from '../bindings/score';
import { barsOf, type Sig } from './metre';
import { quantize, type NotationEvent } from './quantize';

const BAR = 3840;
/** Equal bars of `sig` from tick 0 to `loop`: one metre's bars on the metre map. */
const even = (sig: Sig, loop: number) =>
  barsOf([{ tick: 0, numerator: sig[0], denominator: sig[1] }], loop);
let nextId = 0;
const n = (start: number, len: number, pitch = 60): PlayedNote => ({
  id: nextId++,
  startTick: start,
  lenTicks: len,
  pitch,
  vel: 90,
  slideTo: null,
  slideMs: null,
});
/** Each event as `value + dots + (r for a rest) + (~ when tied on)`. */
const shape = (events: NotationEvent[]) =>
  events.map(
    (e) =>
      `${e.triplet ? '3:' : ''}${e.value}${e.dots ? '.' : ''}${e.keys.length === 0 ? 'r' : ''}${e.tie ? '~' : ''}`,
  );

describe('display quantisation (PRD FR-025)', () => {
  it('ties a note across a bar line', () => {
    const m = quantize([n(3 * 960, 1920)], even([4, 4], 2 * BAR), 2 * BAR);
    // Three beats of rest in 4/4 are a half and a quarter: nothing crosses the middle.
    expect(shape(m[0]!.events)).toEqual(['hr', 'qr', 'q~']);
    expect(shape(m[1]!.events)).toEqual(['q', 'q', 'h'].map((v, i) => (i === 0 ? v : `${v}r`)));
  });

  it('writes a dotted quarter where it is exact, and rests after', () => {
    const m = quantize([n(0, 1440, 60), n(1440, 480, 62)], even([4, 4], BAR), BAR);
    expect(shape(m[0]!.events)).toEqual(['q.', '8', 'hr']);
  });

  it('finds a beat of eighth-note triplets', () => {
    const m = quantize(
      [n(0, 320, 60), n(320, 320, 62), n(640, 320, 64), n(960, 960, 65)],
      even([4, 4], BAR),
      BAR,
    );
    expect(shape(m[0]!.events)).toEqual(['3:8', '3:8', '3:8', 'q', 'hr']);
  });

  it('keeps straight sixteenths straight', () => {
    const m = quantize(
      [0, 240, 480, 720].map((t, i) => n(t, 240, 60 + i)),
      even([4, 4], BAR),
      BAR,
    );
    expect(shape(m[0]!.events)).toEqual(['16', '16', '16', '16', 'q.r'.replace('q.r', 'qr'), 'hr']);
  });

  it('fills an empty bar with one whole rest', () => {
    const m = quantize([n(0, 960)], even([4, 4], 2 * BAR), 2 * BAR);
    expect(shape(m[1]!.events)).toEqual(['wr']);
  });

  it('makes a chord of notes struck together, as long as the longest up to the next onset', () => {
    const notes = [n(0, 960, 60), n(5, 1920, 64), n(0, 480, 67), n(1920, 960, 72)];
    const m = quantize(notes, even([4, 4], BAR), BAR);
    const chord = m[0]!.events[0]!;
    expect(chord.keys.map((k) => k.pitch)).toEqual([60, 64, 67]);
    expect(chord.keys.flatMap((k) => k.ids).sort((a, b) => a - b)).toEqual(
      notes
        .slice(0, 3)
        .map((x) => x.id)
        .sort((a, b) => a - b),
    );
    expect(shape(m[0]!.events)).toEqual(['h', 'q', 'qr']);
  });

  it('snaps a humanised onset and carries its note id', () => {
    const late = n(478, 470, 62);
    const m = quantize([n(0, 470, 60), late], even([4, 4], BAR), BAR);
    const event = m[0]!.events.find((e) => e.keys.some((k) => k.pitch === 62))!;
    expect(event.tick).toBe(480);
    expect(event.keys[0]!.ids).toEqual([late.id]);
  });

  it('stops a duration at the next onset', () => {
    const m = quantize([n(0, 2000, 60), n(960, 960, 62)], even([4, 4], BAR), BAR);
    expect(m[0]!.events[0]!.dur).toBe(960);
  });

  it('never lets a half cross the middle of a bar of four', () => {
    const m = quantize([n(960, 1920)], even([4, 4], BAR), BAR);
    expect(shape(m[0]!.events)).toEqual(['qr', 'q~', 'q', 'qr']);
  });

  it('groups 6/8 by dotted quarters', () => {
    const m = quantize([n(0, 1440, 60), n(1440, 1440, 62)], even([6, 8], 2880), 2880);
    expect(shape(m[0]!.events)).toEqual(['q.', 'q.']);
  });

  it('accounts for every tick of every bar', () => {
    const notes = [n(10, 300, 60), n(700, 900, 62), n(2100, 3000, 64), n(5000, 20, 65)];
    for (const m of quantize(notes, even([4, 4], 2 * BAR), 2 * BAR)) {
      const total = m.events.reduce((sum, e) => sum + e.dur, 0);
      expect(total).toBe(m.length);
    }
  });
});
