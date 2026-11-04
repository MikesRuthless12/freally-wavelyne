/**
 * ⛔ **The audio clip editor's geometry** — TASK-055A.
 *
 * Every rule here is arithmetic, so it is asserted without mounting anything —
 * and each one is a place where a pointer lands somewhere other than where it
 * looks if it is wrong.
 */

import { describe, expect, it } from 'vitest';

import type { AudioEditorView } from '../../../bindings/AudioEditorView';
import { spanBetween } from '../ticks';
import {
  EDGE_GRAB,
  FADE_CORNER,
  clampFade,
  gripAt,
  tickToFrame,
  tickToX,
  xToTick,
  zoomedAt,
  type WaveLayout,
} from './layout';

const BAR = 3840;

function clip(over: Partial<AudioEditorView> = {}): AudioEditorView {
  return {
    clip: 'clip-1',
    sourceId: 'take-1',
    name: 'Vocal',
    lengthTicks: BAR,
    startTick: 0,
    looping: false,
    clipFrames: 96_000,
    sourceStartFrame: 0,
    contentOffsetTicks: 0,
    sourceFrames: 480_000,
    sourceRate: 48_000,
    sessionRate: 48_000,
    ppq: 960,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    gainDb: 0,
    reversed: false,
    normalized: false,
    gainPoints: [],
    dcOffset: 0,
    // ⚠ Unwarped and repitchable, which is what a dropped clip is.
    stretch: 'off',
    warpBars: 0,
    canRepitch: true,
    pitchMoves: [],
    ...over,
  };
}

/** The whole clip across a thousand pixels. */
const WHOLE: WaveLayout = { scrollTicks: 0, shownTicks: BAR, width: 1_000 };

/** ⚠ A press below the fades' top band — see [[FADE_CORNER]]. */
const BELOW = FADE_CORNER * 5;

describe('where a tick lands', () => {
  it('puts the start at the left and the end at the right', () => {
    expect(tickToX(0, WHOLE)).toBe(0);
    expect(tickToX(BAR, WHOLE)).toBe(1_000);
  });

  it('round-trips through the pixel it came from', () => {
    for (const tick of [0, 480, 1920, BAR]) {
      expect(xToTick(tickToX(tick, WHOLE), WHOLE)).toBeCloseTo(tick, 6);
    }
  });

  it('follows the scroll', () => {
    const scrolled: WaveLayout = { scrollTicks: 960, shownTicks: 960, width: 1_000 };
    expect(tickToX(960, scrolled)).toBe(0);
    expect(tickToX(1_920, scrolled)).toBe(1_000);
  });
});

describe('which sample a tick plays', () => {
  it('maps the clip across its own frame span', () => {
    const view = clip();
    expect(tickToFrame(0, view)).toBe(0);
    expect(tickToFrame(BAR, view)).toBe(96_000);
    expect(tickToFrame(BAR / 2, view)).toBe(48_000);
  });

  it('starts where the clip starts in the source, not at frame zero', () => {
    // ⛔ A trimmed clip plays from partway into its file. A waveform drawn from
    // frame zero would be a picture of audio the clip does not play.
    const view = clip({ sourceStartFrame: 24_000 });
    expect(tickToFrame(0, view)).toBe(24_000);
    expect(tickToFrame(BAR, view)).toBe(120_000);
  });
});

describe('what a press has hold of', () => {
  it('grabs the two edges', () => {
    const view = clip();
    expect(gripAt(1, BELOW, view, WHOLE).kind).toBe('start');
    expect(gripAt(999, BELOW, view, WHOLE).kind).toBe('end');
    expect(gripAt(500, BELOW, view, WHOLE).kind).toBe('surface');
  });

  it('grabs a fade handle where the fade ends', () => {
    const view = clip({ fadeInTicks: BAR / 4, fadeOutTicks: BAR / 4 });
    expect(gripAt(250, BELOW, view, WHOLE).kind).toBe('fadeIn');
    expect(gripAt(750, BELOW, view, WHOLE).kind).toBe('fadeOut');
  });

  it('⛔ gives the edge to the edge when a long fade reaches it', () => {
    // ⛔ A fade over the whole clip puts its handle on the far edge. A producer
    // pressing the very end of a clip means the end of the clip — so the edges
    // are tested first, and this is the assertion that says so.
    const view = clip({ fadeInTicks: BAR });
    expect(gripAt(1_000 - EDGE_GRAB / 2, BELOW, view, WHOLE).kind).toBe('end');
  });

  it('⛔ below the top band, a zero-length fade gives way to the edge', () => {
    // ⛔ A fade of zero sits exactly on the edge it starts from, so the edge
    // wins BELOW the band. ⚠ An earlier version guarded this with
    // `fadeInTicks > 0` and asserted the guard — the assertion went GREEN with
    // the guard removed, because the ORDERING is what protects it. The guard is
    // gone and this is the claim that is actually load-bearing.
    const view = clip();
    expect(gripAt(0, BELOW, view, WHOLE).kind).toBe('start');
    expect(gripAt(1_000, BELOW, view, WHOLE).kind).toBe('end');
    expect(gripAt(300, BELOW, view, WHOLE).kind).toBe('surface');
  });

  it('⛔ CRA13 — the top band hands a zero-length fade its own handle', () => {
    // ▶ Below the band the edge always won, so a fade could never be STARTED
    // from this editor. The top corners are the fades', as in the arrangement.
    const view = clip();
    expect(gripAt(0, FADE_CORNER - 1, view, WHOLE).kind).toBe('fadeIn');
    expect(gripAt(1_000, FADE_CORNER - 1, view, WHOLE).kind).toBe('fadeOut');
    // ⚠ And the band is only a band: the middle of the top is still surface.
    expect(gripAt(500, FADE_CORNER - 1, view, WHOLE).kind).toBe('surface');
  });
});

describe('a fade never crosses the other one', () => {
  it('clamps rather than refusing', () => {
    expect(clampFade(3_000, 1_000, BAR)).toBe(2_840);
    expect(clampFade(100, 0, BAR)).toBe(100);
  });

  it('never goes negative', () => {
    expect(clampFade(-50, 0, BAR)).toBe(0);
    expect(clampFade(100, BAR, BAR)).toBe(0);
  });
});

describe('zoom', () => {
  it('keeps the tick under the pointer under the pointer', () => {
    const under = xToTick(400, WHOLE);
    const next = zoomedAt(WHOLE, 2, 400, BAR);
    expect(xToTick(400, { ...WHOLE, ...next })).toBeCloseTo(under, 4);
  });

  it('never shows more than the clip, and never less than a tick', () => {
    expect(zoomedAt(WHOLE, 0.001, 500, BAR).shownTicks).toBe(BAR);
    expect(zoomedAt(WHOLE, 1e9, 500, BAR).shownTicks).toBe(1);
  });

  it('never scrolls past either end of the clip', () => {
    const zoomed = zoomedAt(WHOLE, 4, 990, BAR);
    expect(zoomed.scrollTicks).toBeGreaterThanOrEqual(0);
    expect(zoomed.scrollTicks + zoomed.shownTicks).toBeLessThanOrEqual(BAR + 1e-6);
  });
});

describe('a selected span', () => {
  it('is ordered however it was dragged', () => {
    expect(spanBetween(1_920, 960, BAR)).toEqual({ fromTick: 960, toTick: 1_920 });
    expect(spanBetween(960, 1_920, BAR)).toEqual({ fromTick: 960, toTick: 1_920 });
  });

  it('is held inside the clip', () => {
    expect(spanBetween(-500, 99_999, BAR)).toEqual({ fromTick: 0, toTick: BAR });
  });

  it('⛔ is undefined when it holds nothing', () => {
    // ⛔ A click rather than a drag selects nothing, and *Silence* is disabled
    // over nothing — a press that changes no sound is not an operation.
    expect(spanBetween(960, 960, BAR)).toBeUndefined();
  });
});
