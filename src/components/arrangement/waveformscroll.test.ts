/**
 * ⛔⛔ **A CLIP'S CONTENT SCROLLS WITH THE CLIP.**
 *
 * Owner's report, 2026-09-05: *"scrolling with the horizontal scrollbar on the
 * arrangement view should scroll and show the rest of the midi/audio clips, not
 * just keep the same first part of the audio/midi clip showing as you are
 * scrolling horizontally across the arrangement view."*
 *
 * ⚠ **The property asserted here is WHICH PART OF THE FILE reaches the canvas's
 * left edge**, not whether a waveform was drawn at all. `arrangement.test.ts`
 * already asserts the latter — *"draws an audio clip from its cached peaks"* —
 * and it stayed green through the entire life of this defect, because a waveform
 * squeezed into a sliver is still a waveform. The only question that separates
 * the two is *which peak is at x = 0*, so that is the question this file asks.
 *
 * ⚠ **Through a recording context**, for the reason `arrangement.test.ts` gives:
 * jsdom's `getContext('2d')` records nothing, so a test driven through it would
 * be asserting about a stub.
 */

import { describe, expect, it } from 'vitest';

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import type { Peaks } from '../../bindings/Peaks';
import { WAVE_LOOK, withAlpha } from '../../plot-kit/core/plot';
import type { LiveTake } from '../../state/takeScope';

import { paint, type Frame, type Palette } from './draw';
import { rowsOf } from './layout';

const PPQ = 960;
const BAR = PPQ * 4;

/**
 * ⛔ **A power of two, so every number in this file is exact.**
 *
 * The assertions compare a column drawn at one scroll against the same column
 * drawn at another, and they name the columns by canvas `x`. At 0.05 px/tick —
 * the zoom the other tests use — `3840 * 0.05` is not exactly 192 in binary, the
 * columns land a quadrillionth of a pixel off the integers, and the test starts
 * failing for a reason that has nothing to do with scrolling. 1/16 is exact.
 */
const ZOOM = 0.0625;

/** How wide one bar is at [[ZOOM]]. ⚠ 240 px, exactly. */
const BAR_PX = BAR * ZOOM;

/** How many peaks the take has — one per pixel of the clip at [[ZOOM]]. */
const PEAK_COUNT = 480;

/** The colour `hexOf` gives the track below, which is what a clip is drawn in. */
const CLIP_COLOUR = '#c85a5a';

function track(overrides: Partial<ArrangementTrack> = {}): ArrangementTrack {
  return {
    id: 'track-a',
    kind: 'audio',
    name: 'Vocal',
    color: 0x00c8_5a5a,
    height: 96,
    parentId: null,
    depth: 0,
    muted: false,
    soloed: false,
    armed: false,
    monitor: false,
    frozen: false,
    hasGenerator: false,
    clipCount: 0,
    drumKit: false,
    comp: [],
    ...overrides,
  };
}

function clip(overrides: Partial<ArrangementClip> = {}): ArrangementClip {
  return {
    id: 'clip-a',
    trackId: 'track-a',
    startTick: 0,
    // ⚠ Two bars — 480 px at [[ZOOM]], so the clip is exactly [[PEAK_COUNT]]
    // columns wide and one column is one peak. That is what lets a failure say
    // "peak 0 was drawn where peak 240 belongs" rather than "the heights differ".
    lengthTicks: BAR * 2,
    contentOffsetTicks: 0,
    name: 'Verse',
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: true,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: 'audio',
    sourceId: 'take-1',
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
    ...overrides,
  };
}

/**
 * ⛔ **How loud peak `index` is — a ramp, so every peak is telling you its own
 * index.**
 *
 * A file of identical peaks cannot fail this test: squeezing it into a sliver
 * and spreading it across two bars draw the same picture. The ramp is what makes
 * "the same first part keeps showing" a *measurable* difference rather than an
 * impression, because the height of a column names the peak that drew it.
 */
function amplitudeAt(index: number): number {
  return Math.round((index / (PEAK_COUNT - 1)) * 120);
}

/** The take: 480 peaks, rising from silence at peak 0 to full at peak 479. */
const RAMP: Peaks = {
  framesPerPeak: 512,
  frames: PEAK_COUNT * 512,
  channels: 1,
  sampleRate: 48_000,
  low: Array.from({ length: PEAK_COUNT }, (_, at) => 128 - amplitudeAt(at)),
  high: Array.from({ length: PEAK_COUNT }, (_, at) => 128 + amplitudeAt(at)),
  rms: [],
  truncated: false,
  sha256: [],
};

/** Every call a frame made. ⚠ Same shape as `arrangement.test.ts`'s. */
interface Recorded {
  readonly calls: string[];
  readonly fills: Array<{ style: string; x: number; y: number; w: number; h: number }>;
  /** ⛔ TASK-679I: every path stroked, with the style it was stroked in. */
  readonly strokes: Array<{ style: string; d: string }>;
}

/**
 * A recording 2D context.
 *
 * ⚠ **`clip()` is a no-op here, deliberately.** The real context would discard
 * everything outside the clip rectangle, so a fake that dropped those calls would
 * hide a fix that "works" by drawing a hundred thousand columns and letting the
 * rasteriser throw most of them away. Recording them is what lets
 * *"rasterises a canvas-width of columns"* below have teeth.
 */
function recorder(): { ctx: CanvasRenderingContext2D; recorded: Recorded } {
  const recorded: Recorded = { calls: [], fills: [], strokes: [] };
  let fillStyle = '';
  let strokeStyle = '';
  const ctx = {
    get fillStyle() {
      return fillStyle;
    },
    set fillStyle(value: string) {
      fillStyle = value;
    },
    get strokeStyle() {
      return strokeStyle;
    },
    set strokeStyle(value: string) {
      strokeStyle = value;
    },
    lineWidth: 1,
    shadowBlur: 0,
    shadowColor: '',
    lineJoin: '',
    lineCap: '',
    createLinearGradient: () => ({ addColorStop: () => undefined }),
    stroke: (path?: { d?: string }) => {
      recorded.calls.push('stroke');
      recorded.strokes.push({ style: strokeStyle, d: path?.d ?? '' });
    },
    globalAlpha: 1,
    font: '',
    textBaseline: '',
    save: () => recorded.calls.push('save'),
    restore: () => recorded.calls.push('restore'),
    clearRect: () => recorded.calls.push('clearRect'),
    fillRect: (x: number, y: number, w: number, h: number) => {
      recorded.calls.push('fillRect');
      recorded.fills.push({ style: fillStyle, x, y, w, h });
    },
    strokeRect: () => recorded.calls.push('strokeRect'),
    fillText: () => recorded.calls.push('fillText'),
    beginPath: () => recorded.calls.push('beginPath'),
    moveTo: () => recorded.calls.push('moveTo'),
    lineTo: () => recorded.calls.push('lineTo'),
    closePath: () => recorded.calls.push('closePath'),
    fill: () => recorded.calls.push('fill'),
    rect: () => recorded.calls.push('rect'),
    clip: () => recorded.calls.push('clip'),
    setLineDash: () => recorded.calls.push('setLineDash'),
  } as unknown as CanvasRenderingContext2D;
  return { ctx, recorded };
}

const PALETTE: Palette = {
  bg: '#000000',
  surface: '#111111',
  surface2: '#181818',
  border: '#222222',
  gridBar: '#333333',
  gridBeat: '#444444',
  text: '#eeeeee',
  textMuted: '#888888',
  primary: '#91f029',
  primaryInk: '#2d6a06',
  signal: '#22d3ee',
  trackAudio: '#22d3ee',
  trackMidi: '#a855f7',
  trackGroup: '#999999',
  error: '#f00',
};

function frame(overrides: Partial<Frame> = {}): Frame {
  return {
    rows: rowsOf([track()]),
    clips: [],
    bars: [],
    beats: [],
    outlines: {},
    peaks: {},
    selection: new Set(),
    scrollTicks: 0,
    scrollY: 0,
    pixelsPerTick: ZOOM,
    width: 800,
    height: 400,
    palette: PALETTE,
    playheadTick: null,
    endTick: BAR * 64,
    marquee: null,
    drawing: null,
    blade: null,
    recording: null,
    dropTarget: null,
    ...overrides,
  };
}

/**
 * The waveform's columns, out of everything the frame drew.
 *
 * ⚠ **One pixel wide is what identifies them**, not the colour: the clip body
 * and its name bar are painted in the same colour and would drown the signal.
 * The body is `width` px wide and a note is its own length; only a waveform
 * column is exactly 1.
 */
function waveformColumns(recorded: Recorded): Recorded['fills'] {
  return columnsOf(recorded, CLIP_COLOUR);
}

/** `M x y L x y …`, as `waveLayers` writes an edge, as its points. */
function pointsOf(d: string): Array<{ x: number; y: number }> {
  return [...d.matchAll(/[ML]\s*(-?[\d.]+)\s+(-?[\d.]+)/g)].map((match) => ({
    x: Number(match[1]),
    y: Number(match[2]),
  }));
}

/**
 * ⛔ TASK-679I: **the waveform's columns, read off its two lit edges** — the fleet kit's pen
 * draws a waveform as the band between each column's lowest and highest sample, its top and
 * foot each a lit line with one point a column at the column's middle. A column is where its
 * point stands (less the half pixel) and as tall as the band there; ⚠ silence, a band a hair
 * thick, reads as the one pixel the old columns were floored at. Edges are told by their
 * colour, the wave's own lit edge (`WAVE_LOOK.played.edge` of it).
 */
function columnsOf(recorded: Recorded, colour: string): Recorded['fills'] {
  const lit = withAlpha(colour, WAVE_LOOK.played.edge);
  const edges = recorded.strokes.filter((call) => call.style === lit);
  const out: Recorded['fills'] = [];
  for (let at = 0; at + 1 < edges.length; at += 2) {
    const top = pointsOf(edges[at]?.d ?? '');
    const foot = pointsOf(edges[at + 1]?.d ?? '');
    top.forEach((point, index) => {
      const under = foot[index];
      if (under === undefined) return;
      out.push({
        style: colour,
        x: point.x - 0.5,
        y: point.y,
        w: 1,
        h: Math.max(1, under.y - point.y),
      });
    });
  }
  return out;
}

/** The height of the column drawn at canvas `x`, or `undefined` if none was. */
function heightAt(columns: Recorded['fills'], x: number): number | undefined {
  return columns.find((call) => Math.abs(call.x - x) < 1e-6)?.h;
}

/** One painted frame of the ramp take, scrolled to `scrollTicks`. */
function painted(scrollTicks: number, overrides: Partial<Frame> = {}): Recorded {
  const { ctx, recorded } = recorder();
  paint(ctx, frame({ clips: [clip()], peaks: { 'take-1': RAMP }, scrollTicks, ...overrides }));
  return recorded;
}

/**
 * ⛔ **The take's own peaks so far**, as `state/takeScope.ts` holds them (TASK-900): the very
 * ramp the committed clip above draws — [[RAMP]]'s bytes — standing over `lengthTicks` from
 * `startTick`. ⚠ The same shape for the same reason: a flat take would draw the same picture
 * squeezed or spread, which is exactly the difference this file exists to measure.
 */
function shapeRamp(lengthTicks: number = BAR * 2, startTick = 0): LiveTake {
  return {
    framesPerPeak: 512,
    sampleRate: 48_000,
    frames: RAMP.frames,
    startTick,
    lengthTicks,
    low: RAMP.low,
    high: RAMP.high,
  };
}

/** How many peaks the take below has — one per pixel of it at [[ZOOM]]. */
const TAKE_COLUMNS = PEAK_COUNT;

/** One painted frame of a take being recorded, scrolled to `scrollTicks`. */
function paintedTake(
  scrollTicks: number,
  take: Partial<NonNullable<Frame['recording']>> = {},
): Recorded {
  const { ctx, recorded } = recorder();
  paint(
    ctx,
    frame({
      scrollTicks,
      recording: {
        trackId: 'track-a',
        startTick: 0,
        // ⚠ Two bars, matching the committed clip above, so both halves of this
        // file are measuring the same rectangle in the same units.
        endTick: BAR * 2,
        shape: shapeRamp(),
        ...take,
      },
    }),
  );
  return recorded;
}

/**
 * The take's waveform columns, out of everything the frame drew.
 *
 * ⚠ **`error` and one pixel wide.** The take's body, its bar and its dashed
 * outline are the same colour; only a waveform column is exactly 1 px. The
 * playhead is 1 px too but is drawn in `signal`, and the grid in `gridBar` /
 * `gridBeat` — neither of which this frame has any of.
 */
function takeColumns(recorded: Recorded): Recorded['fills'] {
  return columnsOf(recorded, PALETTE.error);
}

/**
 * A MIDI clip's notes, out of everything the frame drew.
 *
 * ⚠ **Four pixels tall is what identifies them.** `paintNotes` caps a note's lane
 * at 4 px; the clip body is the row's height and its name bar is 14. Filtering on
 * the WIDTH would not survive the sub-pixel-pattern case below, where a note is
 * one pixel wide and a grid line is too.
 */
function noteRects(recorded: Recorded): Recorded['fills'] {
  return recorded.fills.filter((call) => call.style === CLIP_COLOUR && call.h === 4);
}

/** How many of them landed on the canvas at all. */
function onCanvas(fills: Recorded['fills'], width = 800): Recorded['fills'] {
  return fills.filter((call) => call.x >= 0 && call.x < width);
}

describe('an audio clip scrolled off the left edge', () => {
  it('⛔ draws the peaks that are actually under the canvas, not the file from the top', () => {
    // ⛔ **The defect, stated as a number.** The clip starts at tick 0 and is two
    // bars long — 480 px at this zoom, one column per peak. Scrolling one bar
    // puts its first 240 px off the left of the canvas, so the peak sitting on
    // the canvas's left edge is peak 240, and the peak sitting 100 px in is peak
    // 340.
    //
    // ⚠ **Asserted against the SAME FRAME parked at zero** rather than against a
    // height computed here. A literal would be asserting my arithmetic about
    // `Peaks`' 0…255 encoding and the clip's inner height; comparing two paints
    // asserts the only thing the owner can see — that scrolling moved the file
    // under the window instead of re-squeezing it.
    const parked = waveformColumns(painted(0));
    const scrolled = waveformColumns(painted(BAR));

    expect(parked.length, 'the parked frame drew no waveform at all').toBeGreaterThan(0);
    expect(scrolled.length, 'the scrolled frame drew no waveform at all').toBeGreaterThan(0);

    for (const offset of [0, 100, 200]) {
      const wanted = heightAt(parked, offset + BAR_PX);
      expect(wanted, `the parked frame drew nothing at x=${offset + BAR_PX}`).toBeDefined();
      expect(
        heightAt(scrolled, offset),
        `at x=${offset}, one bar in: the column belonging to x=${offset + BAR_PX} of the clip`,
      ).toBeCloseTo(wanted ?? Number.NaN, 6);
    }
  });

  it('⛔ does not keep the first peak nailed to the left edge', () => {
    // ⛔ The owner's words, as a negative: *"not just keep the same first part of
    // the audio/midi clip showing"*. The take ramps from silence at peak 0, so
    // the first column of the parked frame is a flat line and the column a bar in
    // is not — if the two agree, the file is being re-squeezed into whatever is
    // still on screen.
    const parked = waveformColumns(painted(0));
    const scrolled = waveformColumns(painted(BAR));

    const first = heightAt(parked, 0);
    const edge = heightAt(scrolled, 0);
    expect(first, 'the parked frame drew nothing at its own start').toBeDefined();
    expect(edge, 'the scrolled frame drew nothing at the canvas edge').toBeDefined();
    expect(edge ?? 0).toBeGreaterThan((first ?? 0) * 4);
  });

  it('keeps drawing from peak zero when the clip has not been scrolled past', () => {
    // ⚠ The other half: the fix must not turn into an offset that is applied
    // always. A clip whose start is on screen still begins at its first peak.
    const parked = waveformColumns(painted(0));
    expect(heightAt(parked, 0)).toBeDefined();
    // ⚠ Peak 0 is silence in this ramp, and silence is drawn as the one-pixel
    // line `paintWaveform` floors every column at.
    expect(heightAt(parked, 0)).toBe(1);
    // ⚠ …and the far end of the clip is the loud end of the file.
    expect(heightAt(parked, PEAK_COUNT - 1) ?? 0).toBeGreaterThan(1);
  });
});

describe('the frame budget the clamp was there for', () => {
  it('⛔ rasterises a canvas-width of columns, never the true width of the clip', () => {
    // ⛔ **Why the rectangle was clamped in the first place**, and the trap in
    // fixing this: a two-hour clip at full zoom is a rectangle a hundred thousand
    // pixels wide, and mapping the peaks across it is only correct if the LOOP
    // still runs over the visible columns. Two thousand bars is 480 000 px here.
    //
    // ⚠ This one is a guard, not the red gate — it passed before the fix too,
    // because the old code was paying for it with the wrong picture. It goes red
    // the moment someone buys the right picture by iterating the true rectangle.
    const wide = clip({ lengthTicks: BAR * 2_000 });
    const { ctx, recorded } = recorder();
    paint(ctx, frame({ clips: [wide], peaks: { 'take-1': RAMP }, scrollTicks: BAR * 500 }));

    const columns = waveformColumns(recorded);
    expect(columns.length).toBeGreaterThan(0);
    // ⚠ The canvas is 800 wide; a column or two of slop on each edge is the
    // rounding, not a walk of the clip.
    expect(columns.length).toBeLessThanOrEqual(804);
    for (const column of columns) {
      expect(column.x, 'a column was rasterised off the canvas').toBeGreaterThan(-4);
      expect(column.x, 'a column was rasterised off the canvas').toBeLessThan(804);
    }
    // ⚠ And the body rectangle is still clamped — `arrangement.test.ts` asserts
    // this too, and it must not be the thing the fix broke.
    for (const call of recorded.fills) expect(call.w).toBeLessThanOrEqual(802);
  });
});

describe('a MIDI clip scrolled off the left edge', () => {
  it('was ALREADY right, and this pins it', () => {
    // ⚠ **A characterisation test: it was green before the fix and it is green
    // after.** `paintNotes` derives its own `clipStartX` from the unclamped
    // `tickToX` and ignores the clamped rectangle it is handed — which is why the
    // owner's report was true of audio and would not have been of MIDI. It is
    // pinned rather than assumed, because the obvious tidy-up of `paintContent`
    // is to make the two content kinds share the rectangle again, and that would
    // put the bug back into notes.
    const notes = clip({ content: 'midi', sourceId: 'pattern-a' });
    const { ctx, recorded } = recorder();
    paint(
      ctx,
      frame({
        clips: [notes],
        scrollTicks: BAR,
        outlines: {
          'pattern-a': {
            sourceId: 'pattern-a',
            lengthTicks: BAR * 2,
            lowPitch: 36,
            highPitch: 48,
            notes: [
              // ⚠ Different pitches, so the two are told apart by where they are
              // drawn rather than by counting them.
              { startTick: 0, lengthTicks: 480, pitch: 36 },
              { startTick: BAR, lengthTicks: 480, pitch: 48 },
            ],
            truncated: false,
          },
        },
      }),
    );

    // ⚠ 480 ticks at this zoom is 30 px, and nothing else in the frame is.
    const drawn = recorded.fills.filter((call) => call.style === CLIP_COLOUR && call.w === 30);
    expect(drawn, 'the outline drew no notes').toHaveLength(2);

    const early = drawn.find((call) => call.x < -1);
    const late = drawn.find((call) => Math.abs(call.x) < 1e-6);
    expect(early, 'the note at the clip start should be off the left edge').toBeDefined();
    expect(late, 'the note one bar in should be AT the left edge').toBeDefined();
    // ⚠ Pitch 48 is the top of the outline's range, so the note that reached the
    // edge is the later one and not the first one redrawn there.
    expect((late?.y ?? 0) < (early?.y ?? 0)).toBe(true);
  });
});

/**
 * ⛔⛔ **A LOOPED MIDI CLIP IS THE OTHER HALF OF THE OWNER'S REPORT.**
 *
 * ▶ *"should scroll and show the rest of the midi/audio clips"* — **midi**, and
 * the block above only proves it for a clip whose pattern is the whole clip.
 * `paintNotes`' `clipStartX` was always unclamped and always right; the SECOND
 * way a MIDI clip stops showing the rest of itself is the repeat bound, which
 * used to draw the first 512 repetitions of the pattern and stop. On a one-beat
 * loop under a two-hundred-bar clip that is bar 128, and everything past it was
 * blank however far you scrolled.
 */
describe('a looped MIDI clip scrolled past its 512th repeat', () => {
  /** ⚠ One beat. 800 repeats under the clip below, and the old cap was 512. */
  const BEAT_LOOP = PPQ;

  function loopedPattern(lengthTicks: number, noteTicks: number): Frame['outlines'] {
    return {
      'pattern-a': {
        sourceId: 'pattern-a',
        lengthTicks,
        // ⚠ One pitch, so `rowHeight` is the 4 px cap and [[noteRects]] can find
        // the notes by height without also matching the body or the name bar.
        lowPitch: 60,
        highPitch: 60,
        notes: [{ startTick: 0, lengthTicks: noteTicks, pitch: 60 }],
        truncated: false,
      },
    };
  }

  function paintedLoop(patternTicks: number, noteTicks: number): Recorded {
    const looped = clip({
      content: 'midi',
      sourceId: 'pattern-a',
      lengthTicks: BAR * 200,
      loopEnabled: true,
    });
    const { ctx, recorded } = recorder();
    paint(
      ctx,
      frame({
        clips: [looped],
        // ⚠ Bar 150 of 200 — repeat 600 of 800 at a one-beat pattern, well past
        // where the old bound stopped emitting anything.
        scrollTicks: BAR * 150,
        outlines: loopedPattern(patternTicks, noteTicks),
      }),
    );
    return recorded;
  }

  it('⛔ draws the repeats that are under the canvas, not the first 512 of them', () => {
    // ⛔ **The defect, stated as a number.** 200 bars at a one-beat pattern is
    // 800 repeats; scrolled to bar 150 the canvas covers repeats 600 to 613, and
    // the old bound emitted 0 to 511 — every one of them thirty-six thousand
    // pixels to the left. The clip's body and outline still painted, so what a
    // producer saw was an empty clip that stayed empty.
    const notes = noteRects(paintedLoop(BEAT_LOOP, 240));
    expect(notes.length, 'the outline drew no notes at all').toBeGreaterThan(0);

    const visible = onCanvas(notes);
    expect(visible.length, 'every note was drawn off the canvas').toBeGreaterThan(0);
    // ⚠ One repeat every 60 px across an 800 px canvas: fourteen of them, at
    // x = 0, 60, … 780. Named exactly, because "some notes appeared" would also
    // pass for a fix that drew the wrong repeats.
    expect(visible.map((call) => call.x)).toEqual(Array.from({ length: 14 }, (_, at) => at * 60));
  });

  it('⛔ stays bounded — the fix is a WINDOW on the repeats, not a raised cap', () => {
    // ⛔ Why the bound is there at all: *"a one-tick pattern under a two-hour clip
    // is ten million repetitions, and a hostile file can ask for exactly that."*
    // Moving the window must not turn into removing the bound — and the honest
    // test of that is a pattern so short that the window itself would overflow.
    //
    // ⚠ At a sixteenth of a pixel per repeat, 512 of them span 32 px. That the
    // picture is a smear at this zoom is fine; that it is a smear IN THE RIGHT
    // PLACE is what the owner reported.
    const notes = noteRects(paintedLoop(1, 1));
    expect(notes.length, 'the bound was removed, not moved').toBeLessThanOrEqual(512);
    expect(onCanvas(notes).length, 'the whole smear was drawn off the canvas').toBeGreaterThan(400);
  });

  it('⛔ a note LONGER than the pattern still reaches the canvas from off-screen left', () => {
    // ⛔ **The trap in windowing the repeats**, and the reason this is a gate
    // rather than a comment. A window that starts at the leftmost repetition the
    // canvas can see drops any note that STARTED earlier and is still sounding —
    // a held pad or a four-beat tie over a one-beat loop — and it drops it
    // silently, because the notes around it still draw. The old code could not
    // hit this (it always started at repetition 0) so windowing is the change
    // that introduces it, and the window has to be widened by the longest note
    // the outline actually contains.
    //
    // ⚠ A one-bar note on a one-beat pattern: four repetitions of overhang. The
    // rectangles that touch the canvas are the ones from repeats 597 to 613 —
    // seventeen of them. A window with no overhang starts at 599 and draws
    // fifteen, and the two missing notes are the two that were already sounding
    // when the view began.
    const notes = noteRects(paintedLoop(BEAT_LOOP, BAR));
    const touching = notes.filter((call) => call.x + call.w > 0 && call.x < 800);
    expect(touching, 'the notes already sounding at the left edge were dropped').toHaveLength(17);
    // ⚠ …and the earliest of them starts off the canvas, which is the whole
    // point: it is a note the producer can see the tail of.
    expect(Math.min(...touching.map((call) => call.x))).toBeLessThan(0);
  });

  it('a clip that is not looped still draws its one pass, exactly as before', () => {
    // ⚠ The other half, same as the audio case: the window must not become an
    // offset that is applied always. `loopEnabled: false` is one repeat at
    // repeat index 0, wherever the clip has been scrolled to.
    const once = clip({
      content: 'midi',
      sourceId: 'pattern-a',
      lengthTicks: BAR * 200,
      loopEnabled: false,
    });
    const { ctx, recorded } = recorder();
    paint(
      ctx,
      frame({
        clips: [once],
        scrollTicks: 0,
        outlines: loopedPattern(BEAT_LOOP, 240),
      }),
    );
    const notes = noteRects(recorded);
    expect(notes, 'a non-looped clip draws its pattern once').toHaveLength(1);
    expect(notes[0]?.x).toBe(0);
  });
});

/**
 * ⛔⛔ **THE TAKE BEING RECORDED IS A CLIP TOO, AND IT SCROLLS.**
 *
 * ▶ *"scroll and show the rest of the midi/audio clips"* — a take in flight is
 * drawn as *"a clip that grows"* (`paintRecording`'s own words) and it is the one
 * clip on screen a producer is actually staring at. It carried the identical
 * clamped-rectangle defect: the whole envelope spread across whatever sliver of
 * the take was still on the canvas, always starting from the oldest column at
 * x = 0.
 *
 * ⚠ **`useFollowPlayhead` defaults to `following: true`** (`state/arrangement.ts`)
 * and `keepPlayheadInView` explicitly follows while the transport is
 * `'recording'` — so on any take longer than one screen the view scrolls past the
 * take's start with no user action at all, and this is reached without anyone
 * touching the scrollbar.
 */
describe('a take being recorded, scrolled off the left edge', () => {
  it('⛔ draws the waveform that is actually under the canvas, not the take from the top', () => {
    // ⚠ Asserted against the SAME take parked at zero, for the reason the audio
    // case gives: comparing two paints asserts the only thing the owner can see.
    const parked = takeColumns(paintedTake(0));
    const scrolled = takeColumns(paintedTake(BAR));

    expect(parked.length, 'the parked take drew no waveform at all').toBeGreaterThan(0);
    expect(scrolled.length, 'the scrolled take drew no waveform at all').toBeGreaterThan(0);

    for (const offset of [0, 100, 200]) {
      const wanted = heightAt(parked, offset + BAR_PX);
      expect(wanted, `the parked take drew nothing at x=${offset + BAR_PX}`).toBeDefined();
      expect(
        heightAt(scrolled, offset),
        `at x=${offset}, one bar in: the peak belonging to x=${offset + BAR_PX}`,
      ).toBeCloseTo(wanted ?? Number.NaN, 6);
    }
  });

  it('⛔ does not keep the first peak nailed to the left edge', () => {
    // ⛔ The owner's words again, as a negative. The take ramps from silence at
    // peak 0, so if the two frames agree at x = 0 the take is being re-squeezed
    // into whatever is still on screen.
    const first = heightAt(takeColumns(paintedTake(0)), 0);
    const edge = heightAt(takeColumns(paintedTake(BAR)), 0);
    expect(first, 'the parked take drew nothing at its own start').toBeDefined();
    expect(edge, 'the scrolled take drew nothing at the canvas edge').toBeDefined();
    expect(edge ?? 0).toBeGreaterThan((first ?? 0) * 4);
  });

  it('keeps drawing from the first peak when the take has not scrolled past', () => {
    const parked = takeColumns(paintedTake(0));
    // ⚠ Peak 0 is silence in this ramp, and a silent column is one pixel: the
    // line a waveform is at rest.
    expect(heightAt(parked, 0)).toBe(1);
    expect(heightAt(parked, TAKE_COLUMNS - 1) ?? 0).toBeGreaterThan(2);
  });

  it('⛔ rasterises a canvas-width of columns, never the true length of the take', () => {
    // ⚠ The same guard the committed clip has, and for the same reason: a take
    // is unbounded in length, and mapping its peaks across the true rectangle
    // is only affordable if the LOOP still runs over the visible columns.
    // 2 000 bars is 480 000 px here.
    const recorded = paintedTake(BAR * 500, {
      endTick: BAR * 2_000,
      shape: shapeRamp(BAR * 2_000),
    });
    const columns = takeColumns(recorded);
    expect(columns.length).toBeGreaterThan(0);
    expect(columns.length).toBeLessThanOrEqual(804);
    for (const column of columns) {
      expect(column.x, 'a column was rasterised off the canvas').toBeGreaterThan(-4);
      expect(column.x, 'a column was rasterised off the canvas').toBeLessThan(804);
    }
  });
});

/**
 * ⛔⛔ **THE TAKE'S OWN WAVEFORM, WHILE IT IS BEING WRITTEN** — TASK-900 (the owner,
 * 2026-11-16: *"ensure that when you record a vocal take, that it shows the waveform as it
 * is recording it, not waiting until after the vocal take is done recording to show you the
 * waveform that is being drawn"*).
 *
 * ▶ The growing clip drew a level borrowed from the armed track's meter — silence unless the
 * track monitors its input — so the take grew as a flat line and its waveform appeared at Stop
 * (measured on the release build). It draws the take's own peaks now, the ones the finished
 * clip will draw, where the finished clip will be.
 */
describe('⛔ a take being recorded draws its own waveform', () => {
  it('⛔ the peaks heard so far are drawn before the take has ended', () => {
    const columns = takeColumns(paintedTake(0));
    // ⚠ One column a peak at this zoom, and each as tall as its own peak: the ramp.
    expect(columns.length).toBe(TAKE_COLUMNS);
    expect(heightAt(columns, TAKE_COLUMNS - 1) ?? 0).toBeGreaterThan(
      (heightAt(columns, TAKE_COLUMNS / 2) ?? 0) * 1.5,
    );
  });

  it('⛔ stands where the finished clip’s waveform will, column for column', () => {
    // ⛔ "No jump in height or position": the take with these peaks over these ticks, and
    // the clip it becomes with the same peaks over the same ticks, draw the same columns —
    // the same x, the same top, the same height. Only the colour is the take's.
    const live = takeColumns(paintedTake(0));
    const landed = waveformColumns(painted(0));
    expect(live.length).toBe(landed.length);
    for (const at of [0, 1, 37, 240, 479]) {
      const before = live[at];
      const after = landed[at];
      expect(before, `no live column ${at}`).toBeDefined();
      expect(after, `no landed column ${at}`).toBeDefined();
      expect(Math.abs((before?.x ?? 0) - (after?.x ?? -9)), `x of column ${at}`).toBeLessThan(1);
      expect(Math.abs((before?.y ?? 0) - (after?.y ?? -9)), `top of column ${at}`).toBeLessThan(1);
      expect(Math.abs((before?.h ?? 0) - (after?.h ?? -9)), `height of column ${at}`).toBeLessThan(
        1,
      );
    }
  });

  it('⛔ lays the peaks over the ticks they cover, never stretched to the playhead', () => {
    // ⚠ The peaks trail the playhead by the moment they take to cross the seam: here they
    // cover the first bar, and the take's rectangle already reaches the second. Stretching
    // them to the playhead is what would make the finished clip jump when it lands.
    const columns = takeColumns(paintedTake(0, { endTick: BAR * 2, shape: shapeRamp(BAR) }));
    expect(columns.length).toBeGreaterThan(0);
    for (const column of columns) {
      expect(column.x, 'a peak was drawn past the ticks the peaks cover').toBeLessThan(BAR_PX);
    }
  });

  it('⛔ begins at the take’s own first tick, wherever the punch-in is', () => {
    // ⚠ A count-in or a punch-in: the take begins a bar in, and so does its waveform.
    const columns = takeColumns(
      paintedTake(0, { startTick: BAR, endTick: BAR * 3, shape: shapeRamp(BAR * 2, BAR) }),
    );
    expect(Math.min(...columns.map((column) => column.x))).toBeGreaterThanOrEqual(BAR_PX);
  });

  it('⚠ draws the growing clip and no waveform until the first peaks arrive', () => {
    // ⚠ Never an invented shape: the first read has not answered yet.
    const recorded = paintedTake(0, { shape: null });
    expect(takeColumns(recorded)).toHaveLength(0);
    // The take's body is there all the same: Record shows something at once.
    expect(recorded.fills.some((call) => call.style === PALETTE.error && call.w > 1)).toBe(true);
  });
});

/**
 * ⛔⛔ **KNOWN GAP, PINNED SO IT CANNOT BE FORGOTTEN: THE PEAKS ARE ASSUMED TO
 * SPAN THE CLIP'S RECTANGLE EXACTLY.**
 *
 * `paintWaveform` maps `peaks.low.length` peaks across `x1 - x0` and nothing
 * carries the source's real duration into the frame, so a clip that does not
 * play its whole file draws the whole file anyway, scaled to fit. TWO edits
 * reach that state and only one of them was written down the first time:
 *
 * - a LEFT trim, which raises `contentOffsetTicks` (`Timeline.tsx`, `trim-start`);
 * - a RIGHT trim, which shortens `lengthTicks` and leaves `contentOffsetTicks`
 *   completely alone (`Timeline.tsx`, `trim-end`: `lengthTicks: Math.max(1,
 *   clip.lengthTicks + g.deltaTicks)`).
 *
 * ⚠ **These tests assert what the product DOES, not what it should do.** They are
 * here so the gap is a measurement rather than a paragraph, and so that whoever
 * lands the plumbing (`ppq` and `tempoMap` on [[Frame]], populated by
 * `Timeline.tsx`) is told by a red test that they have changed it. ⛔ When that
 * happens these two must be rewritten, not deleted.
 */
describe('⛔ KNOWN GAP: a trimmed clip draws the whole file, scaled to fit', () => {
  it('a RIGHT trim compresses the file rather than cutting its tail off', () => {
    // The clip is two bars and the file is 480 peaks — one per pixel. Trim it to
    // one bar and the rectangle halves while the peak count does not, so the
    // file's LAST peak is drawn at the trimmed clip's right edge, where the file
    // is silent in the audio that actually plays.
    const trimmed = waveformColumns(painted(0, { clips: [clip({ lengthTicks: BAR })] }));
    const whole = waveformColumns(painted(0));

    const atTrimmedEnd = heightAt(trimmed, BAR_PX - 1);
    const atFileEnd = heightAt(whole, PEAK_COUNT - 1);
    expect(atTrimmedEnd, 'the trimmed clip drew nothing at its right edge').toBeDefined();
    expect(atFileEnd, 'the whole clip drew nothing at its right edge').toBeDefined();
    // ⛔ Equal — which is the gap. Correct behaviour would draw the file's
    // MIDPOINT here, because a clip trimmed to half its length plays half a file.
    expect(atTrimmedEnd).toBeCloseTo(atFileEnd ?? Number.NaN, 6);
  });

  it('a LEFT trim still starts the picture at peak zero', () => {
    // `contentOffsetTicks` is ignored outright, so a clip that plays from one bar
    // into its source still draws that source from its very first peak.
    const offset = waveformColumns(
      painted(0, { clips: [clip({ contentOffsetTicks: BAR, lengthTicks: BAR })] }),
    );
    // ⛔ 1 px is `paintWaveform`'s floor, and peak 0 of this ramp is silence.
    // Correct behaviour would draw the file's midpoint at the clip's left edge.
    expect(heightAt(offset, 0)).toBe(1);
  });
});
