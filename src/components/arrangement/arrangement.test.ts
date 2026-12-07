/**
 * The arrangement's arithmetic — Phase 4.
 *
 * ⛔ **Everything asserted here is a pure function over plain numbers**, and
 * that is the whole reason `layout.ts`, `bars.ts` and `draw.ts` are shaped the
 * way they are. `getContext('2d')` in jsdom is a stub that records nothing, so
 * a test driven through the canvas would be asserting about the stub — which is
 * the "test that cannot fail" the Phase Gate 2 memory names.
 *
 * ⚠ So the canvas is tested through a **recording context** instead: a fake
 * that keeps every call, so "did the playhead get drawn, and where" is a
 * question with an answer.
 */

import { describe, expect, it } from 'vitest';

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import type { TimeSigMark } from '../../bindings/TimeSigMark';
import { fadeInAfter, fadeOutAfter } from './layout';
import {
  ADAPTIVE_MIN_PIXELS,
  barBeatAt,
  barsBetween,
  formatSeconds,
  signatureAt,
  snapTicks,
  snapTo,
  ticksPerBar,
} from '../../lib/bars';

import { paint, type Frame, type Palette } from './draw';
import {
  EDGE_GRAB,
  MAX_TRACK_HEIGHT,
  MIN_TRACK_HEIGHT,
  clipsInMarquee,
  hexOf,
  hitTest,
  landedTick,
  rowAt,
  rowsIn,
  rowsOf,
  tickToX,
  totalHeight,
  xToTick,
} from './layout';

const PPQ = 960;
const BAR = PPQ * 4;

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
    lengthTicks: BAR,
    contentOffsetTicks: 0,
    name: 'Verse',
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: true,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: 'midi',
    sourceId: 'source-a',
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
    ...overrides,
  };
}

const FOUR_FOUR: TimeSigMark[] = [{ tick: 0, numerator: 4, denominator: 4 }];

// ─────────────────────────────────────────────────────────────────────────────
// Bars and beats — TASK-045
// ─────────────────────────────────────────────────────────────────────────────

describe('the ruler', () => {
  it('counts bars from one, never from zero', () => {
    // ⚠ Bar 0 beat 0 is an off-by-one waiting to reach a ruler, a locator and a
    // bounce range. `wavelyne_audio::transport` counts from one too.
    expect(barBeatAt(0, PPQ, FOUR_FOUR)).toEqual({ bar: 1, beat: 1 });
    expect(barBeatAt(BAR, PPQ, FOUR_FOUR)).toEqual({ bar: 2, beat: 1 });
    expect(barBeatAt(BAR + PPQ * 2, PPQ, FOUR_FOUR)).toEqual({ bar: 2, beat: 3 });
  });

  it('⛔ keeps counting through a signature change', () => {
    // ⛔ The one a naive "tick / ticksPerBar" gets wrong. Two bars of 4/4 and
    // then 7/8: bar 3 starts where the metre changes, and bar 4 is seven
    // eighths later — not four quarters.
    const map: TimeSigMark[] = [
      { tick: 0, numerator: 4, denominator: 4 },
      { tick: BAR * 2, numerator: 7, denominator: 8 },
    ];
    const sevenEight = ticksPerBar({ tick: 0, numerator: 7, denominator: 8 }, PPQ);
    expect(sevenEight).toBe((PPQ * 4 * 7) / 8);

    expect(barBeatAt(BAR * 2, PPQ, map).bar).toBe(3);
    expect(barBeatAt(BAR * 2 + sevenEight, PPQ, map).bar).toBe(4);

    const lines = barsBetween(0, BAR * 2 + sevenEight * 2, PPQ, map);
    expect(lines.map((line) => line.bar)).toEqual([1, 2, 3, 4]);
    expect(lines[2]?.tick).toBe(BAR * 2);
    expect(lines[3]?.tick).toBe(BAR * 2 + sevenEight);
  });

  it('⛔ is bounded BY DEFAULT, so a zoomed-out project cannot hang the frame', () => {
    // ⛔ At the smallest zoom a two-hour project has thousands of bars in view,
    // most of them a pixel apart. Without the bound, one zoom gesture asks the
    // canvas for a hundred thousand lines inside one frame.
    //
    // ⚠ **No `limit` argument, deliberately.** This test passed one at first —
    // so it proved the parameter worked and said nothing about the default, and
    // it stayed green through a sabotage pass that raised the default to ten
    // million. Every caller in the product omits the argument, so the default
    // is the thing that has to be right. *"Does this fail if I revert the
    // fix?"* — it does now, and it did not before.
    const lines = barsBetween(0, BAR * 1_000_000, PPQ, FOUR_FOUR);
    expect(lines.length).toBeLessThanOrEqual(4096);

    // ⚠ And the parameter still works, for a caller that wants fewer.
    expect(barsBetween(0, BAR * 1_000_000, PPQ, FOUR_FOUR, 64)).toHaveLength(64);
  });

  it('answers for a project with no time-signature map at all', () => {
    // ⚠ A hostile file. Four-four is the answer, not a crash and not an empty
    // ruler.
    expect(signatureAt(0, []).numerator).toBe(4);
    expect(barBeatAt(BAR, PPQ, []).bar).toBe(2);
    expect(ticksPerBar({ tick: 0, numerator: 0, denominator: 0 }, PPQ)).toBeGreaterThan(0);
  });

  it('⛔ never divides by a zero bar, whatever the file says', () => {
    // ⛔ A bar of zero ticks is a `for` loop that never advances — the ruler
    // would hang the window rather than draw wrongly.
    const hostile: TimeSigMark[] = [{ tick: 0, numerator: 0, denominator: 0 }];
    const lines = barsBetween(0, BAR * 4, PPQ, hostile, 32);
    expect(lines.length).toBeGreaterThan(0);
    expect(lines.length).toBeLessThanOrEqual(32);
  });
});

describe('the snap grid', () => {
  it('⛔ follows the zoom when it is adaptive', () => {
    const signature = FOUR_FOUR[0] as TimeSigMark;
    // Zoomed right out, the finest legible division is the bar.
    const wideOut = snapTicks('adaptive', signature, PPQ, 0.001);
    expect(wideOut).toBe(BAR);
    // Zoomed right in, it is much finer.
    const wayIn = snapTicks('adaptive', signature, PPQ, 0.5);
    expect(wayIn).toBeLessThan(PPQ);
  });

  it('⛔ never chooses a division too fine to see', () => {
    // ⚠ Two grid lines a pixel apart make snapping a coin toss the producer
    // cannot see the result of until playback.
    const signature = FOUR_FOUR[0] as TimeSigMark;
    for (const zoom of [0.0008, 0.002, 0.01, 0.05, 0.2, 0.8]) {
      const grid = snapTicks('adaptive', signature, PPQ, zoom);
      expect(grid * zoom, `at ${zoom} px/tick`).toBeGreaterThanOrEqual(
        Math.min(ADAPTIVE_MIN_PIXELS, BAR * zoom),
      );
    }
  });

  it('gives every fixed division the value its name says', () => {
    const signature = FOUR_FOUR[0] as TimeSigMark;
    expect(snapTicks('bar', signature, PPQ, 0.05)).toBe(BAR);
    expect(snapTicks('quarter', signature, PPQ, 0.05)).toBe(PPQ);
    expect(snapTicks('eighth', signature, PPQ, 0.05)).toBe(PPQ / 2);
    expect(snapTicks('sixteenth', signature, PPQ, 0.05)).toBe(PPQ / 4);
    expect(snapTicks('triplet', signature, PPQ, 0.05)).toBe(Math.round(PPQ / 3));
    expect(snapTicks('off', signature, PPQ, 0.05)).toBe(0);
  });

  it('snaps nothing when it is off', () => {
    expect(snapTo(1234, 0)).toBe(1234);
    expect(snapTo(1234, 480)).toBe(1440);
  });
});

// ─────────────────────────────────────────────────────────────────────────────
// Where a drag lands — TASK-048
// ─────────────────────────────────────────────────────────────────────────────

describe('where a drag lands', () => {
  it('⛔ snaps the RESULT, not the delta', () => {
    // ⛔ THE test. A clip that starts off-grid at tick 100, dragged by roughly
    // one bar, must land ON the grid — not at 100 + one bar, which is still 100
    // ticks off it. Snapping the delta is the version that looks right in code
    // and is what "snap does nothing" means when a producer reports it.
    const landed = landedTick(100, 0, BAR + 30, { grid: BAR, from: 0 });
    expect(landed % BAR).toBe(0);
    expect(landed).toBe(BAR);
  });

  it('rounds to the nearest line rather than always down', () => {
    expect(landedTick(0, 0, BAR * 0.6, { grid: BAR, from: 0 })).toBe(BAR);
    expect(landedTick(0, 0, BAR * 0.4, { grid: BAR, from: 0 })).toBe(0);
  });

  it('⛔ never lands before the start of the timeline', () => {
    // ⚠ A negative tick is one the model refuses, and a drag that silently did
    // nothing would be worse than one that stops at the edge.
    expect(landedTick(0, BAR * 4, 0, { grid: BAR, from: 0 })).toBe(0);
  });

  it('moves by exactly what the pointer moved when the grid is off', () => {
    expect(landedTick(1000, 500, 800, { grid: 0, from: 0 })).toBe(1300);
  });
});

// ─────────────────────────────────────────────────────────────────────────────
// Rows and hit-testing — TASK-046, TASK-048
// ─────────────────────────────────────────────────────────────────────────────

describe('the track rows', () => {
  it('stacks them and clamps every height', () => {
    const rows = rowsOf([
      track({ id: 'a', height: 96 }),
      track({ id: 'b', height: 4 }),
      track({ id: 'c', height: 10_000 }),
    ]);
    expect(rows[0]?.height).toBe(96);
    expect(rows[1]?.height).toBe(MIN_TRACK_HEIGHT);
    expect(rows[2]?.height).toBe(MAX_TRACK_HEIGHT);
    expect(rows[1]?.top).toBe(96);
    expect(totalHeight(rows)).toBe(96 + MIN_TRACK_HEIGHT + MAX_TRACK_HEIGHT);
  });

  it('⛔ virtualises to what is on screen', () => {
    // ⛔ FR-013 is 200 tracks. Drawing them all is a layout pass no browser does
    // in a frame.
    const rows = rowsOf(Array.from({ length: 200 }, (_, at) => track({ id: `t${at}` })));
    const visible = rowsIn(rows, 0, 300);
    expect(visible.length).toBeLessThan(6);
    expect(visible[0]?.track.id).toBe('t0');

    const scrolled = rowsIn(rows, 96 * 50, 300);
    expect(scrolled[0]?.track.id).toBe('t50');
  });

  it('finds the row under a point, and none above or below the list', () => {
    const rows = rowsOf([track({ id: 'a' }), track({ id: 'b' })]);
    expect(rowAt(rows, 10, 0)?.track.id).toBe('a');
    expect(rowAt(rows, 100, 0)?.track.id).toBe('b');
    expect(rowAt(rows, 500, 0)).toBeNull();
    // ⚠ And it follows the scroll, or a clip is drawn one place and grabbed
    // from another.
    expect(rowAt(rows, 10, 96)?.track.id).toBe('b');
  });
});

describe('hit-testing a clip', () => {
  const rows = rowsOf([track({ id: 'track-a' })]);
  const zoom = 0.05;
  const clips = [clip({ id: 'one', startTick: 0, lengthTicks: BAR })];

  it('grabs the body in the middle', () => {
    const hit = hitTest(clips, rows, BAR * 0.5 * zoom, 50, 0, 0, zoom);
    expect(hit?.kind).toBe('body');
    expect(hit?.clip.id).toBe('one');
  });

  it('grabs an edge near an edge', () => {
    expect(hitTest(clips, rows, 1, 50, 0, 0, zoom)?.kind).toBe('trim-start');
    expect(hitTest(clips, rows, BAR * zoom - 1, 50, 0, 0, zoom)?.kind).toBe('trim-end');
  });

  it('grabs a fade in the top corners', () => {
    expect(hitTest(clips, rows, 2, 2, 0, 0, zoom)?.kind).toBe('fade-in');
    expect(hitTest(clips, rows, BAR * zoom - 2, 2, 0, 0, zoom)?.kind).toBe('fade-out');
  });

  it('⛔ gives a clip too narrow for three zones no edges at all', () => {
    // ⛔ An edge grab that covers the whole clip means the clip can never be
    // moved — which is what happens to every short clip when the zoom is out.
    const tiny = [clip({ id: 'tiny', startTick: 0, lengthTicks: 40 })];
    const width = 40 * zoom;
    expect(width).toBeLessThan(EDGE_GRAB * 3);
    expect(hitTest(tiny, rows, width / 2, 50, 0, 0, zoom)?.kind).toBe('body');
    expect(hitTest(tiny, rows, 0.5, 50, 0, 0, zoom)?.kind).toBe('body');
  });

  it('⛔ gives the one on top to a pointer over two that overlap', () => {
    // ⚠ They are drawn in tick order, so the visible one is the one that
    // started last. Grabbing the one you can see is the only defensible answer.
    const stacked = [
      clip({ id: 'under', startTick: 0, lengthTicks: BAR * 2 }),
      clip({ id: 'over', startTick: BAR, lengthTicks: BAR }),
    ];
    expect(hitTest(stacked, rows, BAR * 1.5 * zoom, 50, 0, 0, zoom)?.clip.id).toBe('over');
  });

  it('misses past the end of a clip and off the track list', () => {
    expect(hitTest(clips, rows, BAR * 2 * zoom, 50, 0, 0, zoom)).toBeNull();
    expect(hitTest(clips, rows, 10, 900, 0, 0, zoom)).toBeNull();
  });
});

describe('the marquee', () => {
  it('⛔ takes a clip it merely crosses, not only one it encloses', () => {
    // ⚠ A marquee that only took clips it fully enclosed would refuse the long
    // one a producer drew the box across — which is the one they were aiming at.
    const rows = rowsOf([track({ id: 'track-a' })]);
    const long = [clip({ id: 'long', startTick: 0, lengthTicks: BAR * 8 })];
    const inside = clipsInMarquee(long, rows, { x0: 10, y0: 10, x1: 30, y1: 60 }, 0, 0, 0.05);
    expect(inside).toEqual(['long']);
  });

  it('takes nothing from a row the box never touched', () => {
    const rows = rowsOf([track({ id: 'track-a' }), track({ id: 'track-b' })]);
    const clips = [clip({ id: 'b', trackId: 'track-b', startTick: 0 })];
    const inside = clipsInMarquee(clips, rows, { x0: 0, y0: 0, x1: 200, y1: 40 }, 0, 0, 0.05);
    expect(inside).toEqual([]);
  });
});

describe('the timeline mapping', () => {
  it('is its own inverse', () => {
    for (const tick of [0, 480, 3840, 1_000_000]) {
      expect(xToTick(tickToX(tick, 1200, 0.05), 1200, 0.05)).toBeCloseTo(tick, 6);
    }
  });

  it('survives a zoom of zero rather than dividing by it', () => {
    expect(Number.isFinite(xToTick(100, 0, 0))).toBe(true);
  });
});

describe('colours', () => {
  it('renders the project’s 0x00RRGGBB as CSS', () => {
    expect(hexOf(0x00c8_5a5a)).toBe('#c85a5a');
    // ⚠ Padded: a dark colour must not become a three-character hex.
    expect(hexOf(0x0000_0f)).toBe('#00000f');
  });
});

describe('the length readout', () => {
  it('reads as minutes and seconds, and never as NaN', () => {
    expect(formatSeconds(0)).toBe('0:00.0');
    expect(formatSeconds(61.25)).toBe('1:01.2');
    expect(formatSeconds(Number.NaN)).toBe('0:00.0');
    expect(formatSeconds(-5)).toBe('0:00.0');
  });
});

// ─────────────────────────────────────────────────────────────────────────────
// The painting — TASK-045A, TASK-047
// ─────────────────────────────────────────────────────────────────────────────

/** Every call a frame made, so the drawing can be asserted about. */
interface Recorded {
  readonly calls: string[];
  readonly fills: Array<{ style: string; x: number; y: number; w: number; h: number }>;
}

/**
 * A recording 2D context.
 *
 * ⛔ **Because jsdom's canvas records nothing.** A test driven through
 * `getContext('2d')` would assert about a stub — the "test that cannot fail"
 * the Phase Gate 2 memory names. This keeps every call, so "was the playhead
 * drawn, and where" has an answer.
 */
function recorder(): { ctx: CanvasRenderingContext2D; recorded: Recorded } {
  const recorded: Recorded = { calls: [], fills: [] };
  let fillStyle = '';
  const ctx = {
    get fillStyle() {
      return fillStyle;
    },
    set fillStyle(value: string) {
      fillStyle = value;
    },
    strokeStyle: '',
    lineWidth: 1,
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
    // ⛔ TASK-679I: a waveform is the fleet kit's paths (its band filled, its edges stroked).
    stroke: () => recorded.calls.push('stroke'),
    createLinearGradient: () => ({ addColorStop: () => undefined }),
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
    rows: rowsOf([track({ id: 'track-a' })]),
    clips: [],
    bars: [],
    beats: [],
    outlines: {},
    peaks: {},
    selection: new Set(),
    scrollTicks: 0,
    scrollY: 0,
    pixelsPerTick: 0.05,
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

describe('the playhead', () => {
  it('⛔ is drawn exactly where the engine said, and never elsewhere', () => {
    // ⛔ TASK-045A. It is drawn from the position the audio thread ACTUALLY
    // reached, never interpolated ahead of it — a playhead that predicts is
    // wrong every time a buffer is late, and it looks like the audio is
    // stuttering when it is not.
    const { ctx, recorded } = recorder();
    paint(ctx, frame({ playheadTick: BAR * 4 }));
    const expected = Math.round(tickToX(BAR * 4, 0, 0.05));
    const line = recorded.fills.find((call) => call.style === PALETTE.signal);
    expect(line, 'the playhead was not drawn at all').toBeDefined();
    expect(line?.x).toBe(expected);
    expect(line?.w).toBe(1);
    expect(line?.h).toBe(400);
  });

  it('⛔ draws nothing at all when there is no engine', () => {
    // ⚠ A playhead parked at bar 1 is a CLAIM. "No engine" is the truth, and
    // drawing nothing is how it is told.
    const { ctx, recorded } = recorder();
    paint(ctx, frame({ playheadTick: null }));
    expect(recorded.fills.some((call) => call.style === PALETTE.signal)).toBe(false);
  });

  it('is drawn last, so it is visible over a clip as well as over the ground', () => {
    // ⚠ The roadmap requires it visible against a clip body AND against the
    // ground, in both themes. Painting order is half of that; the backing line
    // under it is the other half.
    const { ctx, recorded } = recorder();
    paint(ctx, frame({ playheadTick: BAR, clips: [clip({ startTick: 0, lengthTicks: BAR * 8 })] }));
    const signalAt = recorded.fills.findIndex((call) => call.style === PALETTE.signal);
    const lastClipAt = recorded.fills.map((call) => call.style).lastIndexOf('#c85a5a');
    expect(signalAt).toBeGreaterThan(lastClipAt);
  });

  it('is not drawn when it is off the side of the canvas', () => {
    const { ctx, recorded } = recorder();
    paint(ctx, frame({ playheadTick: BAR * 10_000 }));
    expect(recorded.fills.some((call) => call.style === PALETTE.signal)).toBe(false);
  });
});

describe('painting clips', () => {
  it('draws nothing for a clip that is off screen', () => {
    const { ctx, recorded } = recorder();
    const before = recorder();
    paint(before.ctx, frame());
    paint(ctx, frame({ clips: [clip({ startTick: BAR * 10_000 })] }));
    expect(recorded.calls.length).toBe(before.recorded.calls.length);
  });

  it('⛔ clamps a clip wider than the canvas rather than asking for it', () => {
    // ⛔ A two-hour clip at full zoom is a rectangle a hundred thousand pixels
    // wide. Asking the rasteriser for one is how a frame budget disappears.
    const { ctx, recorded } = recorder();
    paint(ctx, frame({ clips: [clip({ startTick: 0, lengthTicks: BAR * 100_000 })] }));
    for (const call of recorded.fills) {
      expect(call.w).toBeLessThanOrEqual(802);
    }
  });

  it('draws a muted clip rather than hiding it', () => {
    // ⚠ A clip you cannot see is a clip you cannot un-mute.
    const { ctx, recorded } = recorder();
    paint(ctx, frame({ clips: [clip({ muted: true })] }));
    expect(recorded.fills.some((call) => call.style === '#c85a5a')).toBe(true);
  });

  it('⛔ draws a MIDI clip from its own notes, once the outline has arrived', () => {
    // ⛔ TASK-047: clips drawn from their own content. ⚠ Before the outline
    // arrives it draws its body and nothing else — a fake waveform is a lie
    // about audio, and the real one is one round trip away.
    const withoutOutline = recorder();
    paint(withoutOutline.ctx, frame({ clips: [clip()] }));

    const withOutline = recorder();
    paint(
      withOutline.ctx,
      frame({
        clips: [clip()],
        outlines: {
          'source-a': {
            sourceId: 'source-a',
            lengthTicks: BAR,
            lowPitch: 36,
            highPitch: 48,
            notes: [
              { startTick: 0, lengthTicks: 240, pitch: 36 },
              { startTick: 480, lengthTicks: 240, pitch: 48 },
            ],
            truncated: false,
          },
        },
      }),
    );
    expect(withOutline.recorded.fills.length).toBeGreaterThan(withoutOutline.recorded.fills.length);
  });

  it('⛔ draws an audio clip from its cached peaks', () => {
    const { ctx, recorded } = recorder();
    const bare = recorder();
    const audio = clip({ id: 'wave', content: 'audio', sourceId: 'take-1' });
    paint(bare.ctx, frame({ clips: [audio] }));
    paint(
      ctx,
      frame({
        clips: [audio],
        peaks: {
          'take-1': {
            framesPerPeak: 512,
            frames: 48_000,
            channels: 1,
            sampleRate: 48_000,
            low: [0, 40, 80, 120],
            high: [255, 200, 160, 140],
            rms: [],
            truncated: false,
            sha256: [],
          },
        },
      }),
    );
    // ⛔ TASK-679I: drawn in depth by the kit's pen, its band filled and its top and foot
    // stroked, lit: three more paths than the bare clip's frame.
    const count = (calls: string[], name: string) => calls.filter((call) => call === name).length;
    expect(count(recorded.calls, 'fill')).toBeGreaterThan(count(bare.recorded.calls, 'fill'));
    expect(count(recorded.calls, 'stroke') - count(bare.recorded.calls, 'stroke')).toBe(2);
  });

  it('⛔ lights the loudness the engine measured inside the band, and none it did not', () => {
    // ⛔ TASK-679I: the waveform in depth — the band soft, the loudness (each bucket's RMS) lit
    // inside it. ⚠ With no loudness measured (an older engine's peaks) the band is drawn alone:
    // the kit draws no loudness nobody measured.
    const audio = clip({ id: 'wave', content: 'audio', sourceId: 'take-1' });
    const fills = (rms: number[]) => {
      const { ctx, recorded } = recorder();
      paint(
        ctx,
        frame({
          clips: [audio],
          peaks: {
            'take-1': {
              framesPerPeak: 512,
              frames: 48_000,
              channels: 1,
              sampleRate: 48_000,
              low: [0, 40, 80, 120],
              high: [255, 200, 160, 140],
              rms,
              truncated: false,
              sha256: [],
            },
          },
        }),
      );
      return recorded.calls.filter((call) => call === 'fill').length;
    };
    expect(fills([200, 150, 90, 40]) - fills([])).toBe(1);
  });
});

// ─────────────────────────────────────────────────────────────────────────────
// The frame budget — TASK-052
// ─────────────────────────────────────────────────────────────────────────────

describe('the frame budget', () => {
  it('⛔ draws what is VISIBLE, not what is in the project', () => {
    // ⛔ **FR-013 is 200 tracks × 2 000 clips.** The cost of a frame has to be
    // proportional to the window, not to the session — and "proportional" is a
    // property with a number, so it is asserted rather than assumed.
    //
    // ⚠ **Draw calls rather than a wall clock**, deliberately. A millisecond
    // budget in CI is a flaky test on a loaded runner, and the failure it
    // produces teaches nobody anything. A call count is the same on every
    // machine and it catches the real regression: drawing every clip in the
    // project instead of the ones on screen.
    const tracks = Array.from({ length: 200 }, (_, at) => track({ id: `t${at}` }));
    const everything = tracks.flatMap((entry) =>
      Array.from({ length: 2_000 }, (_, at) =>
        clip({ id: `${entry.id}-${at}`, trackId: entry.id, startTick: at * BAR }),
      ),
    );
    expect(everything).toHaveLength(400_000);

    const rows = rowsOf(tracks);
    const height = 400;
    const zoom = 0.05;
    const scrollTicks = BAR * 900;

    // ⚠ The window the store would have fetched: the rows on screen, and the
    // clips inside the visible span. That IS the virtualisation — a frame that
    // was handed everything would be a frame the store had already lost.
    const visibleRows = rowsIn(rows, 0, height);
    const to = scrollTicks + 800 / zoom;
    const visibleClips = everything.filter(
      (entry) =>
        visibleRows.some((row) => row.track.id === entry.trackId) &&
        entry.startTick + entry.lengthTicks > scrollTicks &&
        entry.startTick < to,
    );

    const { ctx, recorded } = recorder();
    paint(
      ctx,
      frame({
        rows: visibleRows,
        clips: visibleClips,
        scrollTicks,
        pixelsPerTick: zoom,
        height,
      }),
    );

    // ⚠ A generous ceiling on purpose: the claim is "proportional to the
    // window", not an exact call count that would break on any drawing change.
    // Four hundred thousand clips at even one call each would be four hundred
    // thousand; this is three orders of magnitude below that.
    expect(visibleClips.length).toBeLessThan(100);
    expect(recorded.calls.length).toBeLessThan(2_000);
  });

  it('⛔ costs the same for a screenful whether the project is small or huge', () => {
    // ⛔ The other half of the same claim. Two frames showing the same number of
    // clips must issue the same number of calls, whatever else is in the
    // project — otherwise something is walking the session.
    const rows = rowsOf([track({ id: 'track-a' })]);
    const onScreen = Array.from({ length: 8 }, (_, at) =>
      clip({ id: `c${at}`, startTick: at * BAR }),
    );

    const small = recorder();
    paint(small.ctx, frame({ rows, clips: onScreen }));

    const huge = recorder();
    paint(huge.ctx, frame({ rows, clips: onScreen, endTick: BAR * 1_000_000 }));

    expect(huge.recorded.calls.length).toBe(small.recorded.calls.length);
  });
});

describe('the fades', () => {
  /** A clip with room for fades at both ends. */
  const clip = (fadeIn: number, fadeOut: number) =>
    ({ lengthTicks: 1000, fadeInTicks: fadeIn, fadeOutTicks: fadeOut }) as ArrangementClip;

  it('⛔ never lets the two ends cross each other', () => {
    // ⛔ Owner's requirement, 2026-08-26: *"ensure that both ends never go past
    // one another when you are trying to fade in and out at the same time."*
    // Each handle used to clamp to the whole clip on its own, so a long fade-out
    // did nothing to stop the fade-in being dragged straight through it.
    const withLongFadeOut = clip(0, 800);
    expect(fadeInAfter(withLongFadeOut, 5000)).toBe(200);

    const withLongFadeIn = clip(800, 0);
    expect(fadeOutAfter(withLongFadeIn, -5000)).toBe(200);
  });

  it('⚠ still lets a fade cover the whole clip when the other end is clear', () => {
    expect(fadeInAfter(clip(0, 0), 5000)).toBe(1000);
    expect(fadeOutAfter(clip(0, 0), -5000)).toBe(1000);
  });

  it('⚠ never goes negative, however far back it is dragged', () => {
    expect(fadeInAfter(clip(100, 0), -5000)).toBe(0);
    expect(fadeOutAfter(clip(0, 100), 5000)).toBe(0);
  });

  it('⚠ leaves a fade alone when the other one already fills the clip', () => {
    // ⚠ Zero room is a legitimate state — a clip that is entirely a fade-out —
    // and the answer is to refuse to grow, not to shrink the other one.
    expect(fadeInAfter(clip(0, 1000), 400)).toBe(0);
  });
});
