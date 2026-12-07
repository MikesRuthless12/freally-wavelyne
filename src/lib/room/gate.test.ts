/**
 * ⛔⛔ **THE NOISE GATE'S RULE, AND THE CHATTER IT EXISTS TO PREVENT** —
 * TASK-109, FR-C06.
 *
 * ⚠ Every case here drives a **computed output** — `gateDecision` over real
 * numbers, and `rmsDb` over a real buffer. ▶ Nothing asserts a constant against
 * itself, which is the shape recorded in `[[lesson-gates-that-match-their-own-text]]`.
 */

import { describe, expect, it } from 'vitest';

import { CLOSE_DB, OPEN_DB, gateDecision, rmsDb } from './gate';

describe('when the gate opens and closes', () => {
  it('⛔ opens for a voice and stays shut for a room', () => {
    expect(gateDecision(-20, false)).toBe(true);
    expect(gateDecision(-70, false)).toBe(false);
  });

  it('⛔⛔ ONE threshold would chatter, and this is the proof', () => {
    // ▶ **The whole reason there are two.** A level between the two thresholds
    // keeps whatever state it had — so a voice sitting exactly at the boundary
    // does not flap several times a second, which is far more distracting than
    // the noise the gate removes.
    const between = (OPEN_DB + CLOSE_DB) / 2;
    expect(gateDecision(between, true)).toBe(true);
    expect(gateDecision(between, false)).toBe(false);

    // ⛔ **THE NEGATIVE CONTROL.** With one threshold — open and close equal —
    // the same level gives the same answer regardless of where the gate was, so
    // a signal wobbling either side of it flips every frame.
    const flat = gateDecision(between, true, between, between);
    const flatAgain = gateDecision(between, false, between, between);
    expect(flat).toEqual(flatAgain);
  });

  it('⛔ a settled decision does not move on its own', () => {
    // ⚠ Well above and well below, in both prior states: hysteresis must not
    // mean "sticky for ever".
    expect(gateDecision(-5, false)).toBe(true);
    expect(gateDecision(-90, true)).toBe(false);
  });

  it('⛔ thresholds the wrong way round fall OPEN, not closed', () => {
    // ▶ A silenced producer cannot tell anybody they are silenced, so a bad
    // constant must fail towards audible. ⚠ And it must not throw: this runs
    // once per analysis frame.
    expect(gateDecision(-90, false, CLOSE_DB, OPEN_DB)).toBe(true);
    expect(() => gateDecision(-90, false, CLOSE_DB, OPEN_DB)).not.toThrow();
  });
});

describe('measuring a frame', () => {
  it('⛔ digital silence is -Infinity, never NaN', () => {
    // ⚠ `NaN` compares false against every threshold, so a NaN level would leave
    // the gate stuck in whatever state it happened to be in — silently.
    const level = rmsDb(new Float32Array(256));
    expect(level).toBe(Number.NEGATIVE_INFINITY);
    expect(Number.isNaN(level)).toBe(false);
    expect(gateDecision(level, true)).toBe(false);
  });

  it('⛔ a full-scale square wave is 0 dBFS', () => {
    const frame = new Float32Array(256).fill(1);
    expect(rmsDb(frame)).toBeCloseTo(0, 6);
  });

  it('⛔ halving the amplitude is about six decibels down', () => {
    // ▶ A real measurement of a real relationship, not a constant.
    const loud = rmsDb(new Float32Array(256).fill(0.5));
    const quiet = rmsDb(new Float32Array(256).fill(0.25));
    expect(loud - quiet).toBeCloseTo(6.02, 1);
  });

  it('⚠ an empty frame is silence rather than a divide by zero', () => {
    expect(rmsDb(new Float32Array(0))).toBe(Number.NEGATIVE_INFINITY);
  });
});
