/**
 * ⛔⛔ **THE WHOLE SONG ON SCREEN, IN ONE PRESS** — owner's report, 2026-09-05.
 *
 * ▶ *"i forgot exactly how to zoom out, but i need to be able to zoom out
 * farther to see the entire song if it is only 3-5 minutes long, i should not
 * be able to see only a small portion of the entire track."*
 *
 * ## ⛔ Two complaints in one sentence, and only one of them is real
 *
 * **The floor is not too high, and the arithmetic is asserted below rather than
 * argued.** A new project is five minutes long (`length::DEFAULT_LENGTH_MINUTES`).
 * At 960 PPQ and 120 BPM a second is 1 920 ticks, so five minutes is
 * **576 000 ticks**; across an 800 px canvas that needs 800 / 576 000 =
 * **0.00139** pixels a tick, and `MIN_PIXELS_PER_TICK` is **0.0008**. The floor
 * already shows 800 / 0.0008 = **1 000 000 ticks — 8.7 minutes** — so a
 * producer who reached it would have seen the whole song and then some.
 *
 * **What they could not do is REACH it.** From the opening zoom to the floor is
 * `ln(0.05 / 0.0008) / ln(1.4)` ≈ **twelve presses** of a glyph button, and
 * `Ctrl`+wheel is written nowhere a producer looks. *"i forgot exactly how to
 * zoom out"* is a discoverability report; the answer that does not require
 * remembering a gesture is one control that does the whole job.
 *
 * ⚠ **So these drive the CONTROL, not the function.** A test that called
 * `zoomToFit` directly would be green the day the button stopped calling it —
 * which is this project's signature defect, fourteen instances deep.
 *
 * ## ⛔⛔ EVERY BOUND HERE IS TWO-SIDED, AND THAT IS NOT TIDINESS
 *
 * ▶ Found by the adversarial review of the first version of this file: every
 * assertion in it was a *lower* bound — `lastVisibleTick() >= FIVE_MINUTES`,
 * `pixelsPerTick <= MAX`, `pixelsPerTick >= MIN`. Replacing the whole body of
 * `zoomToFit` with `setState({ pixelsPerTick: MIN_PIXELS_PER_TICK,
 * scrollTicks: 0 })` — no `contentEndTick`, no margin, no arithmetic at all —
 * left **all six cases green**, because the floor shows 1 000 000 ticks and
 * every lower bound was satisfied by showing far too much.
 *
 * ⚠ That is not a hypothetical: it is *the owner's own complaint* with the gate
 * green over it. A thirty-second sketch fitted to the floor is a 5.8 %-wide
 * sliver at the far left — ▶ *"i should not be able to see only a small portion
 * of the entire track"* — so the assertions below say **the whole song and not
 * much more than the whole song**, and the two clamp cases name the exact zoom
 * rather than a direction.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementView } from '../../bindings/ArrangementView';

vi.mock('../../lib/backend', () => ({
  // ⚠ A mock must describe the whole module or every call is an undefined.
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

const {
  DEFAULT_PIXELS_PER_TICK,
  MAX_PIXELS_PER_TICK,
  MIN_PIXELS_PER_TICK,
  resetArrangementForTest,
  setCanvasWidth,
  useArrangement,
  visibleTickSpan,
} = await import('../../state/arrangement');
const { Arrangement } = await import('./Arrangement');

/** How wide the surface pretends to be. ⚠ jsdom measures everything as zero. */
const WIDTH = 800;

const PPQ = 960;
const BAR = PPQ * 4;

/**
 * ⛔ **The owner's song, in ticks.**
 *
 * Five minutes at 120 BPM: two beats a second, 960 ticks a beat, so 1 920 ticks
 * a second and 300 × 1 920 = 576 000. ⚠ Written as the multiplication rather
 * than as the number, so the derivation cannot come apart from the constant.
 */
const FIVE_MINUTES = 300 * 2 * PPQ;

function view(overrides: Partial<ArrangementView> = {}): ArrangementView {
  return {
    tracks: [],
    lengthTicks: FIVE_MINUTES,
    contentEndTicks: FIVE_MINUTES,
    maxLengthTicks: BAR * 4000,
    maxLengthMinutes: 120,
    ppq: PPQ,
    tempoMap: [{ tick: 0, bpm: 120, curve: 'instant' }],
    timeSigMap: [{ tick: 0, numerator: 4, denominator: 4 }],
    loopSpan: { start: 0, end: BAR * 4, enabled: false },
    markers: [],
    settings: { snapTicks: 0, metronome: false, scale: { root: 0, kind: 'major' }, seed: 0 },
    lengthSeconds: 300,
    ...overrides,
  };
}

/**
 * Seeds a project and puts the real toolbar on screen.
 *
 * ⚠ **`setCanvasWidth` AFTER the render.** `Timeline` publishes its holder's
 * `clientWidth` on mount, and jsdom lays nothing out — so mounting sets the
 * width to 1 px and every span assertion would be about a one-pixel canvas.
 */
function seed(overrides: Partial<ArrangementView> = {}): void {
  act(() => {
    useArrangement.setState({
      view: view(overrides),
      pixelsPerTick: DEFAULT_PIXELS_PER_TICK,
      scrollTicks: 0,
    });
  });
  render(<Arrangement />);
  setCanvasWidth(WIDTH);
}

/** Presses the control the owner is actually asking for. */
function pressFit(): void {
  act(() => {
    fireEvent.click(screen.getByTestId('arrangement-fit'));
  });
}

/** The last tick on screen right now. */
function lastVisibleTick(): number {
  return useArrangement.getState().scrollTicks + visibleTickSpan();
}

/**
 * ⛔ **How much of the screen the song fills, as a fraction.**
 *
 * ⚠ **This is the number both halves of the report are about**, which is why
 * every case asserts it rather than a bare *"the end is somewhere on screen"*.
 * `1` is a perfect fit; below `1` the song runs off the right-hand edge and the
 * producer cannot see the end of it; above `1` there is empty ground past the
 * end — and *far* above `1` is the sliver at the far left that the owner
 * reported in the first place.
 */
function songShareOfScreen(songTicks: number): number {
  return songTicks / visibleTickSpan();
}

beforeEach(() => {
  resetArrangementForTest();
});

afterEach(() => {
  resetArrangementForTest();
});

describe('the arithmetic behind the report', () => {
  it('⛔ the zoom floor was never what stopped them seeing a five-minute song', () => {
    // ⛔ **The measurement, as a gate.** 800 px at 0.0008 pixels a tick is
    // 1 000 000 ticks — 8.7 minutes at 120 BPM — against a song of 576 000.
    // Raising the floor would make the owner's report true, so this goes red
    // if anybody does.
    expect(WIDTH / MIN_PIXELS_PER_TICK).toBeGreaterThan(FIVE_MINUTES);
  });

  it('⚠ and the opening zoom shows 2.8% of it, which is the half that IS true', () => {
    // ▶ *"i should not be able to see only a small portion of the entire
    // track."* At the zoom a project opens at, that is exactly what happens.
    seed();
    expect(visibleTickSpan() / FIVE_MINUTES).toBeLessThan(0.05);
  });
});

describe('fitting the whole song on screen', () => {
  it('⛔⛔ one press puts the end of the song inside the view', () => {
    seed();
    expect(lastVisibleTick()).toBeLessThan(FIVE_MINUTES);

    pressFit();

    // ⛔ Bar 1 at the left edge and the end of the song on screen — both, or
    // the producer is looking at the whole song from the middle of it.
    expect(useArrangement.getState().scrollTicks).toBe(0);
    expect(lastVisibleTick()).toBeGreaterThanOrEqual(FIVE_MINUTES);
    // ⛔⛔ **AND NOT MUCH MORE THAN THE WHOLE SONG.** Without this bound the
    // case is green over a fit that ignores the song entirely and slams the
    // zoom to the floor — see the two-sided note in this file's header. The
    // real answer fills 96 % of the screen (a 4 % margin, so the end marker is
    // not half-clipped on the last column); the floor would fill 58 %.
    expect(songShareOfScreen(FIVE_MINUTES)).toBeGreaterThan(0.9);
    expect(songShareOfScreen(FIVE_MINUTES)).toBeLessThanOrEqual(1);
  });

  it('⛔⛔ a thirty-second sketch FILLS the screen — it is not a sliver at the far left', () => {
    // ▶ *"i should not be able to see only a small portion of the entire
    // track."* ⛔ This is the case that separates *fits the song* from *zooms
    // out a lot*: at the floor a thirty-second sketch is 5.8 % of the width,
    // which is the owner's complaint again with the word *fit* on the button.
    const THIRTY_SECONDS = 30 * 2 * PPQ;
    seed({ lengthTicks: THIRTY_SECONDS, contentEndTicks: THIRTY_SECONDS });

    pressFit();

    expect(songShareOfScreen(THIRTY_SECONDS)).toBeGreaterThan(0.9);
    expect(songShareOfScreen(THIRTY_SECONDS)).toBeLessThanOrEqual(1);
  });

  it('⛔ it measures the CONTENT end, not the declared length', () => {
    // ⚠ `contentEndTick()` is `max(lengthTicks, contentEndTicks)` — the same
    // number the canvas draws its end marker at. A fit that trusted
    // `lengthTicks` would leave every clip past the declared end off screen,
    // which is precisely the song a producer presses this to look at.
    seed({ lengthTicks: BAR * 8, contentEndTicks: FIVE_MINUTES });

    pressFit();

    expect(lastVisibleTick()).toBeGreaterThanOrEqual(FIVE_MINUTES);
    // ⛔ **Two-sided here too, and here it is the whole point of the case.**
    // The lower bound alone is satisfied by any zoom-out large enough,
    // including one that read no length at all — so it could not tell
    // `lengthTicks` from `contentEndTicks` from a constant.
    expect(songShareOfScreen(FIVE_MINUTES)).toBeGreaterThan(0.9);
    expect(songShareOfScreen(FIVE_MINUTES)).toBeLessThanOrEqual(1);
  });

  it('⚠ a song shorter than the window does not zoom past the ceiling', () => {
    // ⚠ `width / 8 ticks` is 100 pixels a tick, which is not a zoom — it is a
    // division nothing clamped. The ceiling is sample-level editing and the
    // fit stops there.
    seed({ lengthTicks: 8, contentEndTicks: 8 });

    pressFit();

    const { pixelsPerTick, scrollTicks } = useArrangement.getState();
    // ⛔ **The exact ceiling, not "at most the ceiling".** Every value in the
    // range satisfies a `<=`, including the floor — which is the opposite end
    // of the same scale and the substitution this file's header describes.
    expect(pixelsPerTick).toBe(MAX_PIXELS_PER_TICK);
    expect(scrollTicks).toBe(0);
  });

  it('⚠ it never zooms out past the floor the clip window is sized by', () => {
    // ⛔ **The floor is a memory budget, not an eyesight setting.**
    // `reloadClips` fetches the visible span plus half a screen either way, and
    // FR-013's project is 200 tracks × 2 000 clips. A fit that ignored the
    // floor to show a two-hour project would ask `invoke` for all four hundred
    // thousand of them at once — the shape this module's header names as the
    // mistake the window exists to avoid.
    seed({ lengthTicks: BAR * 4000, contentEndTicks: BAR * 4000 });

    pressFit();

    // ⚠ **The exact floor**, for the reason the ceiling case gives.
    expect(useArrangement.getState().pixelsPerTick).toBe(MIN_PIXELS_PER_TICK);
  });
});
