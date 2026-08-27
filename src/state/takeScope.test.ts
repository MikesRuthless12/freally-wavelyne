/**
 * The take's live envelope.
 *
 * ⛔ **Owner's requirement, asked for four times on 2026-08-26:** the waveform
 * has to draw *while* they are singing, not when Stop is pressed — *"I want to
 * see what my vocal levels are as I am recording."*
 *
 * ⚠ The claims worth testing are the ones that make it usable over a long take
 * rather than over a five-second demo: that it is **bounded**, that a second
 * take does not continue the first one's shape, and that a clipped channel
 * cannot draw outside the clip it is drawn in.
 */

import { afterEach, describe, expect, it } from 'vitest';

import { MAX_COLUMNS, clearTakeEnvelope, pushTakePeak, takeEnvelope } from './takeScope';

afterEach(() => {
  clearTakeEnvelope();
});

describe('the take envelope', () => {
  it('collects the level as it arrives', () => {
    pushTakePeak(0.25);
    pushTakePeak(0.5);
    expect(takeEnvelope().map((column) => column.peak)).toEqual([0.25, 0.5]);
  });

  it('⛔ is bounded, so a long take does not make the session slower the longer you sing', () => {
    // ⛔ Two hours at 60 Hz is 432 000 columns. A growing array behind a canvas
    // that redraws every frame is a take that gets more expensive to watch the
    // longer it goes on — which is exactly backwards.
    for (let index = 0; index < MAX_COLUMNS + 500; index += 1) {
      pushTakePeak(index / (MAX_COLUMNS + 500));
    }
    expect(takeEnvelope()).toHaveLength(MAX_COLUMNS);
    // ⚠ The *front* is dropped, so what is kept is the most recent audio.
    expect(takeEnvelope()[MAX_COLUMNS - 1]?.peak).toBeCloseTo(
      (MAX_COLUMNS + 499) / (MAX_COLUMNS + 500),
      5,
    );
  });

  it('⛔ starts clean for a second take, and the CALLER is what resets it', () => {
    // ⛔ Otherwise every take is drawn with the loudest thing you ever sang
    // still in it, and the second one looks like a performance it was not.
    //
    // ⛔ **The reset belongs to whoever knows a take began**, which is
    // `state/transport.ts` on the edge of `writing`. Keying it here on the
    // take's file path was the first version and it had a hole: the recorder
    // only reports a path once a take has *finished*, so the very first take of
    // a session had none — collection never started and the waveform appeared
    // only at Stop. Owner's report, 2026-08-27.
    pushTakePeak(0.9);
    pushTakePeak(0.8);
    clearTakeEnvelope();
    pushTakePeak(0.1);
    expect(takeEnvelope().map((column) => column.peak)).toEqual([0.1]);
  });

  it('⚠ clamps a clipped channel, so the drawing stays inside its clip', () => {
    // ⚠ A channel past unity reports past 1.0. The envelope is drawn as a
    // fraction of the clip's height, so an unclamped value paints over the row
    // above it.
    pushTakePeak(4.2);
    pushTakePeak(-0.3);
    expect(takeEnvelope().map((column) => column.peak)).toEqual([1, 0]);
  });

  it('is empty once the take is forgotten', () => {
    pushTakePeak(0.5);
    clearTakeEnvelope();
    expect(takeEnvelope()).toHaveLength(0);
  });
});
