/**
 * ⛔ **The snap grid follows the time signature the tick actually falls under.**
 *
 * `gridAt` read `timeSigMap[0]` — the signature the session STARTS in — and
 * used it for the whole two hours. A track that opens in 4/4 and changes to 6/8
 * at bar 33 snapped every gesture in the 6/8 section to 4/4 beats, so a clip a
 * producer dragged there landed between the bar lines they could see. Found by
 * the Phase Gate review, below the cut.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../lib/backend', () => ({
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

const { gridAt, snapTick } = await import('./arrangement');
const { useArrangement } = await import('./seam');

const PPQ = 960;

describe('the snap grid', () => {
  beforeEach(() => {
    useArrangement.setState({
      view: {
        ppq: PPQ,
        tracks: [],
        // ⚠ 4/4 from the top, 6/8 from bar 33 — tick 32 × 4 × 960.
        timeSigMap: [
          { tick: 0, numerator: 4, denominator: 4 },
          { tick: 32 * 4 * PPQ, numerator: 6, denominator: 8 },
        ],
      } as never,
      snap: 'bar',
      pixelsPerTick: 0.2,
    });
  });

  it('⛔ snaps to the signature in force where the gesture lands', () => {
    // A bar of 4/4 is four quarter notes; a bar of 6/8 is six eighths — three
    // quarters. ⚠ Different numbers, which is the whole point.
    const early = gridAt(0).grid;
    const late = gridAt(32 * 4 * PPQ + 1).grid;

    expect(early).toBe(4 * PPQ);
    expect(late).toBe(3 * PPQ);
    expect(late).not.toBe(early);
  });

  it('⛔ a tick in the 6/8 section snaps to a 6/8 bar line', () => {
    const change = 32 * 4 * PPQ;
    // Two 6/8 bars past the change, plus a nudge.
    const landed = snapTick(change + 2 * 3 * PPQ + 100);
    expect(landed).toBe(change + 2 * 3 * PPQ);

    // ⚠ And the old behaviour would have put it on a 4/4 bar line, which is not
    // a bar line anywhere in this section.
    expect((landed - change) % (4 * PPQ)).not.toBe(0);
  });
});
