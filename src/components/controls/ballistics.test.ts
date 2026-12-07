/**
 * Meter ballistics.
 *
 * ⛔ *"A readout that can lie will."* A meter is the readout most likely to be
 * quietly wrong — nobody notices a meter that under-reads by 3 dB, and everybody
 * trusts it. Every rule `product-vision.md` states about it is checked here,
 * frame by frame, against a clock the test owns.
 */

import { describe, expect, it } from 'vitest';

import {
  CLIP_DB,
  DECAY_DB_PER_SECOND,
  FLOOR_DB,
  LED_COUNT,
  LED_STEP_DB,
  PEAK_HOLD_MS,
  SILENT,
  advance,
  bandOf,
  clearClip,
  ledsLit,
  peakLed,
  settle,
} from './ballistics';

/** Runs `frames` frames of `input`, 16 ms apart, from `state`. */
function run(state = SILENT, input: number, frames: number, startAt = 1000) {
  let current = state;
  let now = startAt;
  for (let frame = 0; frame < frames; frame += 1) {
    now += 16;
    current = advance(current, input, now, 16);
  }
  return { state: current, now };
}

describe('the attack', () => {
  it('is instant', () => {
    // ⛔ Not an optimisation. A meter that eases upward under-reads a transient
    // — exactly the moment a producer is looking at it — and the number they
    // are trying to see is the peak.
    const next = advance(SILENT, -6, 1016, 16);
    expect(next.level).toBe(-6);
    expect(next.peak).toBe(-6);
  });

  it('reaches a loud signal in a single frame from silence', () => {
    expect(advance(SILENT, -1, 1016, 16).level).toBe(-1);
  });
});

describe('the decay', () => {
  it('falls 20 dB in 300 ms', () => {
    // ⚠ "300 ms decay" is the industry's shorthand for 20 dB in 300 ms, not for
    // "reaches silence in 300 ms" — a meter that fell 60 dB that fast would
    // flicker too hard to read.
    const loud = advance(SILENT, -6, 1016, 16);
    const after = advance(loud, FLOOR_DB, 1316, 300);
    expect(after.level).toBeCloseTo(-6 - 20, 5);
    expect(DECAY_DB_PER_SECOND).toBeCloseTo(66.67, 1);
  });

  it('never falls below the floor', () => {
    const { state } = run(advance(SILENT, -6, 1016, 16), FLOOR_DB, 400);
    expect(state.level).toBe(FLOOR_DB);
  });

  it('does not fall while the signal holds', () => {
    const { state } = run(SILENT, -12, 60);
    expect(state.level).toBe(-12);
  });
});

describe('the peak marker', () => {
  it('holds for 1.5 seconds, then falls', () => {
    const peaked = advance(SILENT, -3, 1016, 16);
    expect(peaked.peak).toBe(-3);
    expect(peaked.peakHeldUntil).toBe(1016 + PEAK_HOLD_MS);

    // Still held just before the hold expires…
    const held = advance(peaked, FLOOR_DB, 1016 + PEAK_HOLD_MS - 1, 16);
    expect(held.peak).toBe(-3);

    // …and falling after it.
    const falling = advance(held, FLOOR_DB, 1016 + PEAK_HOLD_MS + 100, 100);
    expect(falling.peak).toBeLessThan(-3);
  });

  it('never ends up below the level it is marking', () => {
    // ⚠ Once its hold expires the marker falls at the same rate as the level,
    // so a marker under its own bar is impossible — which would look like a
    // rendering bug and read as a broken meter.
    let state = advance(SILENT, -3, 1016, 16);
    let now = 1016;
    for (let frame = 0; frame < 300; frame += 1) {
      now += 16;
      state = advance(state, frame % 20 === 0 ? -10 : FLOOR_DB, now, 16);
      expect(state.peak).toBeGreaterThanOrEqual(state.level - 1e-9);
    }
  });

  it('jumps straight up to a new peak', () => {
    const first = advance(SILENT, -20, 1016, 16);
    const second = advance(first, -2, 1032, 16);
    expect(second.peak).toBe(-2);
  });
});

describe('the clip indicator', () => {
  it('latches at 0 dBFS and stays latched', () => {
    // ⛔ A clip that clears itself is a clip nobody sees. A producer who looked
    // away has no way to know it happened.
    const clipped = advance(SILENT, CLIP_DB, 1016, 16);
    expect(clipped.clipped).toBe(true);

    const { state } = run(clipped, FLOOR_DB, 400);
    expect(state.clipped, 'the clip cleared itself').toBe(true);
  });

  it('does not latch below 0 dBFS', () => {
    expect(advance(SILENT, -0.1, 1016, 16).clipped).toBe(false);
  });

  it('clears only when asked', () => {
    const clipped = advance(SILENT, 1, 1016, 16);
    expect(clearClip(clipped).clipped).toBe(false);
    // …and clearing keeps everything else.
    expect(clearClip(clipped).level).toBe(clipped.level);
  });
});

describe('the LED column', () => {
  it("is Flipcopy's 24 LEDs sharing the floor-to-clip span", () => {
    expect(LED_COUNT).toBe(24);
    expect(LED_STEP_DB * LED_COUNT).toBe(CLIP_DB - FLOOR_DB);
  });

  it('lights each LED from the level it stands for, at the boundary exactly', () => {
    expect(ledsLit(FLOOR_DB)).toBe(0);
    expect(ledsLit(FLOOR_DB + LED_STEP_DB - 0.01)).toBe(0);
    expect(ledsLit(FLOOR_DB + LED_STEP_DB)).toBe(1);
    expect(ledsLit(-20)).toBe(16);
    expect(ledsLit(CLIP_DB)).toBe(LED_COUNT);
  });

  it('never lights more than it has, nor fewer than none', () => {
    // ⚠ The ballistics clamp at `CLIP_DB + 6`, past the top LED.
    expect(ledsLit(CLIP_DB + 6)).toBe(LED_COUNT);
    expect(ledsLit(-200)).toBe(0);
    expect(ledsLit(Number.NaN)).toBe(0);
  });

  it('⛔ holds the peak on the top LED when the peak is over 0 dBFS', () => {
    // ▶ The marker went DARK for any peak above +1.25 dBFS — a nearest-LED
    // search that found nothing within half a step of the top — so a held +3
    // dBFS over was marked by nothing, exactly when the hottest moment should
    // be. The bar meter it replaced clamped the marker to the top.
    expect(peakLed(1.5)).toBe(LED_COUNT - 1);
    expect(peakLed(3)).toBe(LED_COUNT - 1);
    expect(peakLed(CLIP_DB + 6)).toBe(LED_COUNT - 1);
  });

  it('⚠ marks every peak from half a step up, with no gap between two LEDs', () => {
    // ▶ A peak exactly between two LEDs was within half a step of neither, and
    // flickered dark for a frame as it fell through each one.
    expect(peakLed(-20)).toBe(15);
    expect(peakLed(-21.25)).toBe(15);
    for (let db = FLOOR_DB + LED_STEP_DB / 2; db <= CLIP_DB + 6; db += 0.25) {
      expect(peakLed(db), `${db} dBFS`).toBeGreaterThanOrEqual(0);
    }
  });

  it('marks no peak at the floor', () => {
    expect(peakLed(FLOOR_DB)).toBe(-1);
    expect(peakLed(Number.NaN)).toBe(-1);
  });
});

describe('the bands', () => {
  it("bands at the owner's colours' boundaries", () => {
    // ⚠ The thresholds `bandOf` documents for the LED column:
    // −∞…−12 low, −12…−3 mid, −3…0 hot.
    expect(bandOf(-40)).toBe('low');
    expect(bandOf(-12)).toBe('mid');
    expect(bandOf(-4)).toBe('mid');
    expect(bandOf(-3)).toBe('hot');
    expect(bandOf(0)).toBe('hot');
  });
});

describe('the unsmoothed step, for reduced motion', () => {
  it('shows the value rather than easing toward it', () => {
    // ⚠ `product-vision.md`'s own wording: reduced motion stops the ballistics
    // smoothing. It does not stop the meter.
    const fallen = settle({ ...SILENT, level: -6 }, -40, 1000);
    expect(fallen.level).toBe(-40);
  });

  it("still clamps to the meter's range", () => {
    expect(settle(SILENT, -200, 0).level).toBe(FLOOR_DB);
    expect(settle(SILENT, 99, 0).level).toBe(CLIP_DB + 6);
  });

  it('still latches the clip', () => {
    // ⛔ A clip that clears itself is a clip nobody sees. Reduced motion is a
    // motion preference, not a licence to hide a readout.
    const clipped = settle(SILENT, 1, 0);
    expect(clipped.clipped).toBe(true);
    expect(settle(clipped, -60, 500).clipped).toBe(true);
  });

  it('still raises the peak marker and holds it', () => {
    const peaked = settle(SILENT, -12, 1000);
    expect(peaked.peak).toBe(-12);
    expect(peaked.peakHeldUntil).toBe(1000 + PEAK_HOLD_MS);
  });

  it('⛔ lets the peak marker go once its hold has run out', () => {
    // ⛔ `settle` raised the marker and held it, and nothing ever let it down:
    // a producer with reduced motion on saw the loudest moment of the session
    // marked on every meter for the rest of it. ⚠ It steps down to the level —
    // no fall to animate — which is what reduced motion asks for.
    const peaked = settle(SILENT, -12, 1000);
    expect(settle(peaked, -40, 1000 + PEAK_HOLD_MS - 1).peak).toBe(-12);
    const released = settle(peaked, -40, 1000 + PEAK_HOLD_MS);
    expect(released.peak).toBe(-40);
    expect(settle(released, FLOOR_DB, 1000 + PEAK_HOLD_MS + 16).peak).toBe(FLOOR_DB);
  });

  it('hands back the same object when nothing moved', () => {
    // ⚠ Not cosmetic. Without identity, a silent meter costs one React render
    // per frame per meter for as long as it is mounted — and a mixer is a rack
    // of them.
    const state = settle(SILENT, FLOOR_DB, 0);
    expect(settle(state, FLOOR_DB, 16)).toBe(state);
  });
});

describe('advancing costs nothing when nothing changed', () => {
  it('hands back the same object for a meter sitting at the floor', () => {
    const resting = advance(SILENT, FLOOR_DB, 1000, 16);
    expect(advance(resting, FLOOR_DB, 1016, 16)).toBe(resting);
  });

  it('still hands back a new one the moment anything moves', () => {
    const resting = advance(SILENT, FLOOR_DB, 1000, 16);
    expect(advance(resting, -6, 1016, 16)).not.toBe(resting);
  });
});
