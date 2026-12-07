/**
 * ⛔⛔ **A TRACE WITH NOTHING TO SCROLL IS NOT DRAWN AGAIN** — TASK-679D. The Voice Changer's
 * face took a point every 50 ms and made a new trace of it every time, silent or not: twenty
 * draws of the whole face a second for as long as it was open, to show the same picture.
 */
import { describe, expect, it } from 'vitest';

import { TRACE_LENGTH, traceAfter, type Point } from './voiceTrace';

const SILENT: Point = { heard: null, sung: null };
const note = (heard: number, sung = heard): Point => ({ heard, sung });

describe('⛔ the voice’s trace', () => {
  it('⛔ a silent voice adds nothing to an empty trace: the same list, not a new one', () => {
    const empty: readonly Point[] = [];
    expect(traceAfter(empty, SILENT)).toBe(empty);
  });

  it('takes each point of a voice that sounds, oldest first', () => {
    let trace: readonly Point[] = [];
    trace = traceAfter(trace, note(57));
    trace = traceAfter(trace, note(58, 57));
    expect(trace).toEqual([note(57), note(58, 57)]);
  });

  it('⛔ silence after a voice scrolls the voice out, and then rests', () => {
    let trace: readonly Point[] = [note(60)];
    // ⚠ The silence is time passing: it is taken, point by point, while a note is still on it…
    for (let at = 0; at < TRACE_LENGTH - 1; at += 1) {
      const next = traceAfter(trace, SILENT);
      expect(next).not.toBe(trace);
      trace = next;
    }
    expect(trace).toHaveLength(TRACE_LENGTH);
    expect(trace[0]).toEqual(note(60));
    // …the last of the note leaves…
    trace = traceAfter(trace, SILENT);
    expect(trace.every((point) => point.heard === null && point.sung === null)).toBe(true);
    // …and from there the same list is answered: nothing to draw.
    expect(traceAfter(trace, SILENT)).toBe(trace);
  });

  it('⛔ a note held dead still for the whole trace rests too, and moves again when it moves', () => {
    let trace: readonly Point[] = [];
    for (let at = 0; at < TRACE_LENGTH; at += 1) trace = traceAfter(trace, note(64));
    expect(trace).toHaveLength(TRACE_LENGTH);
    expect(traceAfter(trace, note(64))).toBe(trace);
    const moved = traceAfter(trace, note(64.5, 64));
    expect(moved).not.toBe(trace);
    expect(moved.at(-1)).toEqual(note(64.5, 64));
  });

  it('never holds more than its length', () => {
    let trace: readonly Point[] = [];
    for (let at = 0; at < TRACE_LENGTH * 2; at += 1) trace = traceAfter(trace, note(40 + at));
    expect(trace).toHaveLength(TRACE_LENGTH);
    expect(trace[0]).toEqual(note(40 + TRACE_LENGTH));
  });
});
