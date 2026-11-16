import { describe, expect, it } from 'vitest';

import {
  VU_REST,
  advanceVu,
  settleVu,
  vuAmplitude,
  vuArrived,
  vuReading,
  type VuState,
} from './vuBallistics';

/** The far stop the tests use: a little past +3 VU, as the art's is. */
const PEG = 1.47;

/** Steps the movement to `seconds` in frames of `frameMs`, the input held. */
function run(from: VuState, input: number, seconds: number, frameMs: number): VuState {
  let state = from;
  let left = seconds * 1000;
  while (left > 1e-9) {
    const step = Math.min(frameMs, left);
    state = advanceVu(state, input, step, PEG);
    left -= step;
  }
  return state;
}

/** The step response to a tone at 0 VU, sampled every millisecond. */
function stepResponse(seconds: number): number[] {
  const out: number[] = [];
  let state = VU_REST;
  for (let ms = 0; ms <= seconds * 1000; ms += 1) {
    out.push(state.at);
    state = advanceVu(state, 1, 1, PEG);
  }
  return out;
}

/**
 * ⛔⛔ **THE STANDARD'S OWN TEST** (IEC 60268-17; TASK-865's Verify): a tone at
 * the reference level, switched on, reaches 99 % of its reading in 300 ms ± 10 %
 * and swings 1 to 1.5 % past it.
 */
describe('the VU movement against IEC 60268-17', () => {
  it('⛔ reaches 99 % of the reading in 300 ms, give or take a tenth', () => {
    const response = stepResponse(1);
    const reached = response.findIndex((at) => at >= 0.99);
    expect(reached).toBeGreaterThanOrEqual(270);
    expect(reached).toBeLessThanOrEqual(330);
    // ⚠ And it is built for the middle of that window, not its edge.
    expect(Math.abs(reached - 300)).toBeLessThanOrEqual(2);
  });

  it('⛔ swings between 1 and 1.5 % past the reading, once, and comes back to it', () => {
    const response = stepResponse(3);
    const peak = Math.max(...response);
    expect(peak).toBeGreaterThanOrEqual(1.01);
    expect(peak).toBeLessThanOrEqual(1.015);
    // It settles on the reading itself.
    expect(Math.abs((response.at(-1) ?? 0) - 1)).toBeLessThan(1e-4);
    // ⚠ One swing: after the peak it never rises again by more than rounding.
    const after = response.slice(response.indexOf(peak));
    for (let i = 1; i < after.length; i += 1) {
      expect((after[i] ?? 0) - (after[i - 1] ?? 0)).toBeLessThan(1e-4);
    }
  });

  it('falls the way it rises: from a held 0 VU it is 99 % of the way down in 300 ms', () => {
    const settled = run(VU_REST, 1, 5, 1);
    let state = settled;
    let reached = -1;
    for (let ms = 1; ms <= 1000 && reached < 0; ms += 1) {
      state = advanceVu(state, 0, 1, PEG);
      if (state.at <= 0.01) reached = ms;
    }
    expect(reached).toBeGreaterThanOrEqual(270);
    expect(reached).toBeLessThanOrEqual(330);
  });
});

describe('the VU movement is stepped exactly', () => {
  it('⛔ is in the same place after 300 ms whatever the frame rate', () => {
    const fine = run(VU_REST, 1, 0.3, 1);
    for (const frameMs of [1000 / 144, 1000 / 60, 1000 / 30, 100, 300]) {
      const coarse = run(VU_REST, 1, 0.3, frameMs);
      expect(coarse.at).toBeCloseTo(fine.at, 9);
      expect(coarse.speed).toBeCloseTo(fine.speed, 7);
    }
  });

  it('one long frame after a hidden window lands on the reading, never past the stops', () => {
    const state = advanceVu(VU_REST, 0.5, 60_000, PEG);
    expect(state.at).toBeCloseTo(0.5, 6);
    expect(Math.abs(state.speed)).toBeLessThan(1e-6);
    // ⚠ Time that ran backwards, or did not run, moves nothing.
    const moving = run(VU_REST, 1, 0.1, 1);
    expect(advanceVu(moving, 1, 0, PEG)).toBe(moving);
    expect(advanceVu(moving, 1, -50, PEG)).toBe(moving);
  });
});

describe('the VU needle and its stops', () => {
  it('⛔ stops on the far peg and loses its speed there', () => {
    // A signal far past the scale: the needle goes to the peg and waits.
    const slammed = run(VU_REST, 10, 2, 1000 / 60);
    expect(slammed.at).toBe(PEG);
    expect(slammed.speed).toBe(0);
    expect(vuArrived(slammed, 10, PEG)).toBe(true);
    // ⚠ And it leaves the peg at once when the signal drops: nothing wound up.
    const leaving = advanceVu(slammed, 0.5, 20, PEG);
    expect(leaving.at).toBeLessThan(PEG);
  });

  it('⛔ rests on the near peg, and never goes under it', () => {
    let state = run(VU_REST, 1, 1, 1000 / 60);
    for (let i = 0; i < 400; i += 1) {
      state = advanceVu(state, 0, 1000 / 60, PEG);
      expect(state.at).toBeGreaterThanOrEqual(0);
    }
    expect(state).toEqual(VU_REST);
    expect(vuArrived(state, 0, PEG)).toBe(true);
  });

  it('a reading that is not a number is no signal, not a needle at NaN', () => {
    for (const bad of [Number.NaN, -1, Number.NEGATIVE_INFINITY]) {
      expect(advanceVu(VU_REST, bad, 16, PEG)).toBe(VU_REST);
    }
    expect(run(VU_REST, Number.POSITIVE_INFINITY, 2, 16).at).toBe(PEG);
  });
});

describe('a VU meter at rest costs nothing', () => {
  it('⛔ hands the same object back once it has arrived, so its loop can stop', () => {
    const settled = run(VU_REST, 0.7, 6, 1000 / 60);
    expect(vuArrived(settled, 0.7, PEG)).toBe(true);
    expect(advanceVu(settled, 0.7, 16, PEG)).toBe(settled);
    expect(advanceVu(VU_REST, 0, 16, PEG)).toBe(VU_REST);
    // ⚠ And it has NOT arrived while the signal says somewhere else.
    expect(vuArrived(settled, 0.71, PEG)).toBe(false);
  });

  it('with reduced motion the needle is on the reading, with no swing', () => {
    const state = settleVu(VU_REST, 0.8, PEG);
    expect(state).toEqual({ at: 0.8, speed: 0 });
    expect(settleVu(state, 0.8, PEG)).toBe(state);
    expect(settleVu(state, 9, PEG).at).toBe(PEG);
    expect(settleVu(state, Number.NaN, PEG).at).toBe(0);
  });
});

describe('the reference level', () => {
  /** The RMS of a sine tone peaking at `db` dBFS. */
  const sine = (db: number): number => 10 ** (db / 20) / Math.SQRT2;

  it('⛔ a tone at the reference reads 0 VU, and the reference moves the zero', () => {
    expect(vuAmplitude(sine(-18), -18)).toBeCloseTo(1, 12);
    expect(vuReading(vuAmplitude(sine(-18), -18))).toBeCloseTo(0, 9);
    // The same tone against a hotter reference reads lower by the difference.
    expect(vuReading(vuAmplitude(sine(-18), -14))).toBeCloseTo(-4, 9);
    expect(vuReading(vuAmplitude(sine(-18), -20))).toBeCloseTo(2, 9);
    // ⚠ −20 VU is a tenth of the way: the scale is linear in amplitude.
    expect(vuAmplitude(sine(-38), -18)).toBeCloseTo(0.1, 12);
  });

  it('silence, and a reading that is not a number, are the rest peg', () => {
    expect(vuAmplitude(0, -18)).toBe(0);
    expect(vuAmplitude(Number.NaN, -18)).toBe(0);
    expect(vuAmplitude(0.5, Number.NaN)).toBe(0);
    expect(vuReading(0)).toBe(Number.NEGATIVE_INFINITY);
  });
});
