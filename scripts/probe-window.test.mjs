/**
 * ⛔ **The release-window probes' four pure measures** (`lib/probe-window.mjs`,
 * Phase M3): a percentile, a run of frames, the audio thread's load over its
 * one-second windows, and how much of a picture changed. `probe-m3.mjs` holds
 * the stage and the audio thread to their budgets and asks whether the hands
 * moved with these, in a window no unit test reaches, so each is pinned here on
 * numbers worked out by hand. ⚠ And its verdicts from round three of the
 * closeout review: the audio thread's over a whole measurement (`audioKept`)
 * and an audition's answer (`newestAsked`, `heardTheTrack`).
 *
 * ▶ And the verdicts its sections (10) to (12) give over the Pattern Rack,
 * pattern mode and the knob (TASK-387B, 387C, 387D, 2026-10-31): a key's glyph
 * on its label's line, steps landed in a part, a pattern's shape, placements
 * made and undone, the part the editor opened, the playhead looping inside the
 * pattern, the rack's playhead ring, the song's playhead given back, a refusal
 * for the reason asked, and the knob's art loaded. ⛔ Each is held here against
 * the vacuous pass — nothing read, nothing moved, a stale answer.
 */

import { describe, expect, it } from 'vitest';

import {
  auditionHeard,
  auditionsSince,
  audioKept,
  backWhereItWas,
  bridgeCommandOf,
  bridgeRefusals,
  changedFraction,
  clipBox,
  drawnWithin,
  faceMoved,
  frameStats,
  glyphInline,
  headerGround,
  heardTheTrack,
  interceptorOf,
  isMainWindowUrl,
  knobArtLoaded,
  loadStats,
  loopedInside,
  newestAsked,
  openedPart,
  openPanelCard,
  percentile,
  placedAt,
  pressable,
  processAlive,
  refusedFor,
  revealPlan,
  ringWalked,
  samePlace,
  shapeIs,
  standSaid,
  stepsLanded,
  undone,
  wheelKeptRuler,
} from './lib/probe-window.mjs';
import { encodePng } from './lib/png.mjs';

/** A `width` × `height` PNG of one colour, with `paint` given each pixel's index to change it. */
function picture(width, height, [r, g, b], paint = () => null) {
  const data = Buffer.alloc(width * height * 4);
  for (let at = 0; at < width * height; at += 1) {
    const [red, green, blue] = paint(at) ?? [r, g, b];
    data[at * 4] = red;
    data[at * 4 + 1] = green;
    data[at * 4 + 2] = blue;
    data[at * 4 + 3] = 255;
  }
  return encodePng({ width, height, data });
}

/** `count` timestamps a steady `ms` apart, from `from`. */
function steady(count, ms, from = 1000) {
  return Array.from({ length: count }, (_, at) => from + at * ms);
}

describe('percentile, by nearest rank', () => {
  it('answers a value that is in the list, whatever its order', () => {
    expect(percentile([4, 1, 3, 2], 50)).toBe(2);
    expect(percentile([4, 1, 3, 2], 100)).toBe(4);
    expect(percentile([4, 1, 3, 2], 75)).toBe(3);
  });

  it('⛔ takes the next value up where the rank falls between two, never the nearer one', () => {
    // ▶ 94 % of ten is 9.4: nine values (90 %) are not enough, so the tenth.
    const ten = Array.from({ length: 10 }, (_, at) => at + 1);
    expect(percentile(ten, 94)).toBe(10);
    expect(percentile(ten, 91)).toBe(10);
    expect(percentile(ten, 90)).toBe(9);
  });

  it('⚠ never reads below the first or past the last', () => {
    expect(percentile([7, 9], 0)).toBe(7);
    expect(percentile([7, 9], 1)).toBe(7);
    expect(percentile([7, 9], 99.9)).toBe(9);
  });

  it('the 95th of twenty is the 19th, so one slow frame in twenty is not the 95th', () => {
    const times = [...Array.from({ length: 19 }, () => 16), 50];
    expect(percentile(times, 95)).toBe(16);
    expect(percentile([...times, 50], 95)).toBe(50);
  });

  it('⚠ leaves the list it was given in its own order', () => {
    const values = [3, 1, 2];
    percentile(values, 50);
    expect(values).toEqual([3, 1, 2]);
  });

  it('is NaN for nothing, never a made-up number', () => {
    expect(percentile([], 50)).toBeNaN();
  });
});

describe('frameStats, from the timestamps that began each frame', () => {
  it('a steady 60 Hz run is 60 fps at the median, the mean and the 5th percentile', () => {
    const stats = frameStats(steady(301, 1000 / 60));
    expect(stats.frames).toBe(300);
    expect(stats.seconds).toBeCloseTo(5, 6);
    expect(stats.meanFps).toBeCloseTo(60, 6);
    expect(stats.medianFps).toBeCloseTo(60, 6);
    expect(stats.p5Fps).toBeCloseTo(60, 6);
    expect(stats.longestMs).toBeCloseTo(1000 / 60, 6);
  });

  it('⛔ the slow end is the 95th-percentile frame time, and its rate the 5th percentile', () => {
    // ▶ 90 frames of 10 ms and 10 of 40 ms: the median holds 100 fps, and the
    // slowest tenth sets the 5th percentile at 25 fps.
    const times = [0];
    for (let at = 0; at < 100; at += 1) times.push(times[at] + (at % 10 === 9 ? 40 : 10));
    const stats = frameStats(times);
    expect(stats.frames).toBe(100);
    expect(stats.medianMs).toBe(10);
    expect(stats.medianFps).toBe(100);
    expect(stats.p95Ms).toBe(40);
    expect(stats.p5Fps).toBe(25);
    expect(stats.longestMs).toBe(40);
    // ⚠ The mean counts every frame: 100 of them over 1.3 s.
    expect(stats.seconds).toBeCloseTo(1.3, 9);
    expect(stats.meanFps).toBeCloseTo(100 / 1.3, 9);
  });

  it('one hitch in a long run moves the longest frame, not the 5th percentile', () => {
    const times = steady(201, 1000 / 60);
    for (let at = 101; at < times.length; at += 1) times[at] += 100;
    const stats = frameStats(times);
    expect(stats.longestMs).toBeCloseTo(1000 / 60 + 100, 6);
    expect(stats.p5Fps).toBeCloseTo(60, 6);
  });

  it('is null for fewer than two timestamps, which is no frame at all', () => {
    expect(frameStats([])).toBeNull();
    expect(frameStats([12.5])).toBeNull();
  });
});

describe("loadStats, over audio_status's one-second windows", () => {
  /** One window: `blocks` blocks of `meanUs` on average, the longest `peakUs`, `late` of them late. */
  const second = (meanUs, peakUs, blocks, late = 0, budgetUs = 2667) => ({
    meanUs,
    peakUs,
    budgetUs,
    blocks,
    late,
  });

  it('⛔ weighs each window by its blocks, keeps the longest block, and sums the late ones', () => {
    // ▶ 375 blocks at 1,000 µs and 125 at 2,000: (375 000 + 250 000) / 500 = 1,250 µs.
    const stats = loadStats([second(1000, 1800, 375), second(2000, 2900, 125, 2)]);
    expect(stats.windows).toBe(2);
    expect(stats.blocks).toBe(500);
    expect(stats.meanUs).toBe(1250);
    expect(stats.peakUs).toBe(2900);
    expect(stats.late).toBe(2);
    expect(stats.budgetUs).toBe(2667);
    expect(stats.meanShare).toBeCloseTo(1250 / 2667, 12);
    expect(stats.peakShare).toBeCloseTo(2900 / 2667, 12);
  });

  it('⚠ a window read twice in a row is counted once, so a late block never doubles', () => {
    const late = second(900, 3000, 375, 1);
    const stats = loadStats([late, { ...late }, second(800, 1200, 375)]);
    expect(stats.windows).toBe(2);
    expect(stats.blocks).toBe(750);
    expect(stats.late).toBe(1);
  });

  it('skips a reading with no window: before the first one, or no stream running', () => {
    const stats = loadStats([undefined, null, second(500, 700, 375), second(0, 0, 0)]);
    expect(stats.windows).toBe(1);
    expect(stats.meanUs).toBe(500);
  });

  it('is null when nothing was measured, never a made-up 0 %', () => {
    expect(loadStats([])).toBeNull();
    expect(loadStats([undefined, null])).toBeNull();
  });
});

/**
 * ⛔⛔ **F3P-5, M3's closeout round three (2026-10-31): the audio thread's two
 * checks hold only over a stream that ran the whole measurement.** ▶ They asked
 * for a stream running at the START and any one window: a stream that died
 * after its first second passed both — its one window under budget, and no new
 * xrun from a stream no longer counting them.
 */
describe('audioKept, over a measurement of the audio thread', () => {
  const second = (meanUs, late = 0) => ({
    meanUs,
    peakUs: meanUs,
    budgetUs: 2667,
    blocks: 375,
    late,
  });
  const running = (xruns) => ({ running: true, xruns });
  /** Three distinct windows, each well inside the block. */
  const three = loadStats([second(900), second(1000), second(1100)]);

  it('holds a stream that ran throughout: no late block, the mean under the share, no new xrun', () => {
    const kept = audioKept({ before: running(4), after: running(4), load: three, meanShare: 0.5 });
    expect(kept.ranThrough).toBe(true);
    expect(kept.load).toBe(true);
    expect(kept.xruns).toBe(0);
    expect(kept.timeKept).toBe(true);
  });

  it('⛔ a stream that stopped before the end holds neither check, however its first second went', () => {
    const one = loadStats([second(900)]);
    const died = audioKept({
      before: running(4),
      after: { running: false, xruns: 4 },
      load: one,
      meanShare: 0.5,
    });
    expect(died.ranThrough).toBe(false);
    expect(died.load, 'one good second passed the load check').toBe(false);
    expect(died.timeKept, 'a stream no longer counting xruns passed the xrun check').toBe(false);
    expect(died.why).toMatch(/stopped/);
  });

  it('⛔ too few windows measured holds neither check, even with the stream still running', () => {
    const two = loadStats([second(900), second(1000)]);
    const short = audioKept({ before: running(0), after: running(0), load: two, meanShare: 0.5 });
    expect(short.ranThrough).toBe(false);
    expect(short.load).toBe(false);
    expect(short.timeKept).toBe(false);
    expect(short.why).toMatch(/2 of 3/);
    expect(
      audioKept({ before: running(0), after: running(0), load: two, meanShare: 0.5, minWindows: 2 })
        .timeKept,
    ).toBe(true);
  });

  it('no stream at the start, or no reading at all, is nothing measured', () => {
    expect(
      audioKept({
        before: { running: false, xruns: 0 },
        after: running(0),
        load: three,
        meanShare: 0.5,
      }).why,
    ).toMatch(/no audio device/);
    const none = audioKept({ before: running(0), after: running(0), load: null, meanShare: 0.5 });
    expect(none.load).toBe(false);
    expect(none.timeKept).toBe(false);
    expect(none.xruns).toBeNull();
  });

  it('⚠ over a whole run, a late block or a mean at the share fails the load, and a new xrun the time', () => {
    const late = loadStats([second(900), second(1000, 1), second(1100)]);
    expect(
      audioKept({ before: running(0), after: running(0), load: late, meanShare: 0.5 }).load,
    ).toBe(false);
    const heavy = loadStats([second(1400), second(1400), second(1400)]);
    expect(
      audioKept({ before: running(0), after: running(0), load: heavy, meanShare: 0.5 }).load,
    ).toBe(false);
    const slipped = audioKept({
      before: running(4),
      after: running(6),
      load: three,
      meanShare: 0.5,
    });
    expect(slipped.load).toBe(true);
    expect(slipped.xruns).toBe(2);
    expect(slipped.timeKept).toBe(false);
  });
});

/**
 * ⛔⛔ **F3P-2, M3's closeout round three (2026-10-31): an audition is heard
 * when its answer carries the music.** ▶ The probe passed on the call not being
 * refused — and since F2P-1 an overtaken audition answers `{ stale: true }` and
 * "nothing to play" answers `null`, both with a 200: a click that sounded
 * nothing passed as heard.
 */
describe('heardTheTrack, from a preview_on_track call on the wire', () => {
  const answered = (value) => ({
    command: 'preview_on_track',
    ok: true,
    status: 200,
    body: JSON.stringify(value),
  });
  const MUSIC = {
    seconds: 8,
    shape: {
      notes: [{ start: 0, length: 0.5, pitch: 48, velocity: 90 }],
      seconds: 8,
      lowKey: 48,
      highKey: 48,
    },
  };

  it("holds a rendered phrase: its length and the track's notes in its shape", () => {
    const heard = heardTheTrack(answered(MUSIC));
    expect(heard.ok).toBe(true);
    expect(heard.why).toMatch(/1 note/);
  });

  it('⛔ an overtaken audition and "nothing to play" are not heard, though neither was refused', () => {
    for (const [value, why] of [
      [{ stale: true }, /overtaken/],
      [null, /nothing to play/],
    ]) {
      const heard = heardTheTrack(answered(value));
      expect(heard.ok, `${JSON.stringify(value)} passed as heard`).toBe(false);
      expect(heard.why).toMatch(why);
    }
  });

  it('⛔ a phrase of no length or no notes is not the track heard', () => {
    expect(heardTheTrack(answered({ ...MUSIC, seconds: 0 })).ok).toBe(false);
    expect(heardTheTrack(answered({ ...MUSIC, shape: { ...MUSIC.shape, notes: [] } })).ok).toBe(
      false,
    );
    expect(heardTheTrack(answered({ seconds: 8 })).ok).toBe(false);
  });

  it('a refused call, a body that is not JSON, or no call at all is not heard', () => {
    expect(heardTheTrack({ ...answered(MUSIC), ok: false }).ok).toBe(false);
    expect(heardTheTrack({ ...answered(MUSIC), body: 'not json' }).ok).toBe(false);
    expect(heardTheTrack(null).why).toMatch(/never asked/);
    expect(heardTheTrack(undefined).ok).toBe(false);
  });

  it('⛔ the newest audition is the one asked last, even when the one it overtook answers after it', () => {
    const hover = { ...answered({ stale: true }), askedAt: 3 };
    const click = { ...answered(MUSIC), askedAt: 7 };
    const other = { command: 'browser_home', ok: true, status: 200, body: '{}', askedAt: 9 };
    // ⚠ On the wire in the order they ANSWERED: the click's render first.
    const newest = newestAsked([click, other, hover], 'preview_on_track');
    expect(newest, 'the overtaken hover, answering last, was taken as the audition').toBe(click);
    expect(heardTheTrack(newest).ok).toBe(true);
    expect(newestAsked([other], 'preview_on_track')).toBeNull();
    // ⚠ Of places unknown, the last answered.
    const first = { ...answered(null), askedAt: -1 };
    const second = { ...answered(MUSIC), askedAt: -1 };
    expect(newestAsked([first, second], 'preview_on_track')).toBe(second);
  });
});

/**
 * ⛔⛔ **R5C-11, M3's closeout round five (2026-10-31): the click's audition,
 * and only the click's.** ▶ The wait counted the asks made since the click but
 * every ANSWER since — so the hover's render, asked before the click and
 * answering after it, made the two agree before the click's own audition had
 * answered; and a wait that never settled was judged as if it had.
 */
describe('the audition a click asked for', () => {
  const MUSIC = {
    seconds: 8,
    shape: { notes: [{ start: 0, length: 0.5, pitch: 48, velocity: 90 }], seconds: 8 },
  };
  const call = (askedAt, value) => ({
    command: 'preview_on_track',
    ok: true,
    status: 200,
    body: JSON.stringify(value),
    askedAt,
  });

  it('⛔⛔ counts only the answers to what was asked since the click', () => {
    // ⚠ The pointer rested on the row: its render asked at 4; the click at 6.
    const ears = {
      asked: ['browser_home', 'x', 'y', 'z', 'preview_on_track', 'w', 'preview_on_track'],
      // ⚠ The hover's answer came in AFTER the click — the click's has not.
      calls: [call(4, { stale: true })],
    };
    const { asked, answered } = auditionsSince(ears, 6, 'preview_on_track');
    expect(asked).toBe(1);
    expect(
      answered,
      '⛔⛔ the hover’s answer counted as the click’s, so the wait settled before it',
    ).toEqual([]);
    ears.calls.push(call(6, MUSIC));
    expect(
      auditionsSince(ears, 6, 'preview_on_track').answered.map((each) => each.askedAt),
    ).toEqual([6]);
  });

  it('⛔⛔ a wait that never settled is a failure, whatever has answered', () => {
    const heard = auditionHeard(false, [call(6, MUSIC)], 'preview_on_track');
    expect(heard.ok, '⛔⛔ a wait that timed out was judged as heard').toBe(false);
    expect(heard.why).toMatch(/settle/);
    expect(auditionHeard(true, [call(6, MUSIC)], 'preview_on_track').ok).toBe(true);
  });
});

describe('changedFraction, between two screenshots', () => {
  it('is 0 for the same picture', () => {
    const a = picture(4, 4, [10, 20, 30]);
    expect(changedFraction(a, picture(4, 4, [10, 20, 30]))).toBe(0);
  });

  it('counts the pixels that moved, as a fraction of all of them', () => {
    const still = picture(4, 4, [10, 20, 30]);
    const moved = picture(4, 4, [10, 20, 30], (at) => (at < 4 ? [200, 20, 30] : null));
    expect(changedFraction(still, moved)).toBe(0.25);
    expect(changedFraction(moved, still)).toBe(0.25);
  });

  it('⚠ reads any one channel past the threshold as a change, and none at it', () => {
    const base = picture(2, 1, [100, 100, 100]);
    const at = picture(2, 1, [100, 100, 100], (index) => (index === 0 ? [100, 124, 100] : null));
    const past = picture(2, 1, [100, 100, 100], (index) => (index === 0 ? [100, 100, 125] : null));
    expect(changedFraction(base, at)).toBe(0);
    expect(changedFraction(base, past)).toBe(0.5);
    expect(changedFraction(base, at, 0)).toBe(0.5);
  });

  it('pictures of two sizes are wholly different', () => {
    expect(changedFraction(picture(4, 4, [0, 0, 0]), picture(4, 2, [0, 0, 0]))).toBe(1);
  });
});

/**
 * ⛔⛔ **TASK-387B: *New pattern*'s glyph on its label's line** (owner,
 * 2026-10-31: *"the "New Pattern" button in the first image has the glyph above
 * the "New Pattern" text"*). ▶ Tailwind's preflight made the svg a block, so it
 * stood on a line of its own above the words.
 */
describe("glyphInline, a key's glyph beside its words", () => {
  const WORDS = { x: 24, y: 9, width: 84, height: 16 };

  it("holds a glyph on the words' line, before them", () => {
    const inline = glyphInline({ x: 8, y: 11, width: 12, height: 12 }, WORDS);
    expect(inline.ok, inline.why).toBe(true);
  });

  it("⛔⛔ the owner's picture: a glyph on a line of its own above the words is not inline", () => {
    const above = glyphInline(
      { x: 58, y: 1, width: 12, height: 12 },
      { x: 20, y: 15, width: 84, height: 16 },
    );
    expect(above.ok, '⛔⛔ a glyph above its words passed as inline').toBe(false);
    expect(above.why).toMatch(/above/);
  });

  it('⛔ a glyph drawn over the words is not beside them', () => {
    const over = glyphInline({ x: 40, y: 11, width: 12, height: 12 }, WORDS);
    expect(over.ok).toBe(false);
    expect(over.why).toMatch(/over/);
  });

  it('a glyph after the words (a right-to-left label) is still beside them', () => {
    expect(glyphInline({ x: 112, y: 11, width: 12, height: 12 }, WORDS).ok).toBe(true);
  });

  it('⛔ no glyph, no words, or a box of no size is nothing to judge — never a pass', () => {
    expect(glyphInline(null, WORDS).why).toMatch(/no glyph/);
    expect(glyphInline({ x: 8, y: 11, width: 12, height: 12 }, null).why).toMatch(/no words/);
    expect(glyphInline({ x: 8, y: 11, width: 0, height: 12 }, WORDS).ok).toBe(false);
    expect(glyphInline({ x: 8, y: 11, width: 12, height: 12 }, { ...WORDS, height: 0 }).ok).toBe(
      false,
    );
  });
});

/** ⛔ TASK-387B: steps clicked in a row are notes in its part, read back from the backend. */
describe('stepsLanded, the steps clicked as notes in the part', () => {
  const note = (startTick, pitch = 60) => ({ id: `n${startTick}-${pitch}`, startTick, pitch });
  const WANT = { pitch: 60, stepTicks: 240, steps: [0, 4, 8, 12] };

  it('holds one note at the step note on each step asked for, and nothing else', () => {
    const landed = stepsLanded([note(0), note(960), note(1920), note(2880)], WANT);
    expect(landed.ok, landed.why).toBe(true);
  });

  it('⛔ a step that did not land fails, and is named', () => {
    const short = stepsLanded([note(0), note(960), note(2880)], WANT);
    expect(short.ok).toBe(false);
    expect(short.why).toMatch(/step 9/);
  });

  it('⛔ a step written twice (R5C-5: the second press added the same note again) fails', () => {
    const twice = stepsLanded([note(0), note(0), note(960), note(1920), note(2880)], WANT);
    expect(twice.ok, '⛔ a doubled note passed').toBe(false);
    expect(twice.why).toMatch(/twice/);
  });

  it('⛔ a note at another pitch, or one nobody asked for, fails', () => {
    expect(stepsLanded([note(0, 62), note(960), note(1920), note(2880)], WANT).ok).toBe(false);
    const extra = stepsLanded([note(0), note(240), note(960), note(1920), note(2880)], WANT);
    expect(extra.ok).toBe(false);
    expect(extra.why).toMatch(/not asked/);
  });

  it('⛔ no read, or no steps asked for, is never a pass', () => {
    expect(stepsLanded(null, WANT).ok).toBe(false);
    expect(stepsLanded(undefined, WANT).ok).toBe(false);
    expect(stepsLanded([], { ...WANT, steps: [] }).ok).toBe(false);
    expect(stepsLanded([note(0)], { ...WANT, stepTicks: 0 }).ok).toBe(false);
  });
});

/** ⛔ TASK-387B: the pattern's length and grid, every number the backend answers for them. */
describe('shapeIs, a pattern of so many bars on so fine a grid', () => {
  const WANT = { bars: 2, grid: 16, barTicks: 3840, ppq: 960 };

  it('holds two bars of sixteenths: 7,680 ticks in 32 steps of 240', () => {
    const shape = { bars: 2, grid: 16, lengthTicks: 7680, stepTicks: 240, steps: 32 };
    expect(shapeIs(shape, WANT).ok).toBe(true);
    const eighths = { bars: 2, grid: 8, lengthTicks: 7680, stepTicks: 480, steps: 16 };
    expect(shapeIs(eighths, { ...WANT, grid: 8 }).ok).toBe(true);
  });

  it('⛔ Bars taken but the pattern not made longer fails, saying what is wrong', () => {
    const shape = { bars: 2, grid: 16, lengthTicks: 3840, stepTicks: 240, steps: 16 };
    const held = shapeIs(shape, WANT);
    expect(held.ok, '⛔ a length that never changed passed').toBe(false);
    expect(held.why).toMatch(/length/);
    expect(held.why).toMatch(/steps/);
  });

  it('⛔ the grid not taken fails', () => {
    const shape = { bars: 2, grid: 16, lengthTicks: 7680, stepTicks: 240, steps: 32 };
    expect(shapeIs(shape, { ...WANT, grid: 8 }).ok).toBe(false);
  });

  it('⛔ no pattern read back is never a pass', () => {
    expect(shapeIs(null, WANT).ok).toBe(false);
    expect(shapeIs(undefined, WANT).ok).toBe(false);
  });
});

/**
 * ⛔⛔ TASK-387B: *Place* and *Place pattern* put each row's PART on its own
 * track at the playhead — a reference, not a copy — and one undo takes the
 * whole placement back.
 */
describe('placedAt and undone, the placements the rack made', () => {
  const clip = (id, trackId, sourceId, startTick) => ({ id, trackId, sourceId, startTick });
  /** The song's clips, there before the rack placed anything. */
  const SONG = [clip('s1', 'grand', 'song-grand', 0), clip('s2', 'steel', 'song-steel', 0)];
  const ROWS = [
    { track: 'grand', part: 'p-grand' },
    { track: 'steel', part: 'p-steel' },
  ];
  const PLACED = [
    ...SONG,
    clip('c1', 'grand', 'p-grand', 11520),
    clip('c2', 'steel', 'p-steel', 11520),
  ];

  it("holds every row's part on its own track at the playhead, each a new clip", () => {
    const placed = placedAt({ rows: ROWS, before: SONG, after: PLACED, at: 11520 });
    expect(placed.ok, placed.why).toBe(true);
    expect(placed.placed).toEqual(['grand', 'steel']);
    expect(placed.missing).toEqual([]);
  });

  it('⛔ a row left off, put at another tick, or placed as a copy (another source) is missing', () => {
    const one = placedAt({ rows: ROWS, before: SONG, after: PLACED.slice(0, 3), at: 11520 });
    expect(one.ok).toBe(false);
    expect(one.missing).toEqual(['steel']);
    const late = [
      ...SONG,
      clip('c1', 'grand', 'p-grand', 11520),
      clip('c2', 'steel', 'p-steel', 0),
    ];
    expect(placedAt({ rows: ROWS, before: SONG, after: late, at: 11520 }).missing).toEqual([
      'steel',
    ]);
    const copy = [...SONG, clip('c1', 'grand', 'p-grand', 11520), clip('c2', 'steel', 'x', 11520)];
    expect(placedAt({ rows: ROWS, before: SONG, after: copy, at: 11520 }).ok).toBe(false);
  });

  it('⛔ a clip that was already there is not a placement', () => {
    const already = [...SONG, clip('c1', 'grand', 'p-grand', 11520)];
    const placed = placedAt({
      rows: [ROWS[0]],
      before: already,
      after: already,
      at: 11520,
    });
    expect(placed.ok, '⛔ a clip from before passed as the one placed').toBe(false);
  });

  it('⛔ no rows to place, or a row with no part, is never a pass', () => {
    expect(placedAt({ rows: [], before: SONG, after: PLACED, at: 11520 }).ok).toBe(false);
    const partless = [{ track: 'grand', part: null }];
    expect(placedAt({ rows: partless, before: SONG, after: PLACED, at: 11520 }).ok).toBe(false);
  });

  it('holds an undo that leaves exactly the clips there were', () => {
    const placed = placedAt({ rows: ROWS, before: SONG, after: PLACED, at: 11520 });
    const back = undone({ placed, before: SONG, after: [...SONG] });
    expect(back.ok, back.why).toBe(true);
  });

  it('⛔⛔ one undo that took back only one row (a step per row) fails', () => {
    const placed = placedAt({ rows: ROWS, before: SONG, after: PLACED, at: 11520 });
    const half = undone({ placed, before: SONG, after: PLACED.slice(0, 3) });
    expect(half.ok, '⛔⛔ a placement of two undo steps passed as one').toBe(false);
    expect(half.why).toMatch(/still/);
  });

  it("⛔ an undo that also took one of the song's own clips fails", () => {
    const placed = placedAt({ rows: ROWS, before: SONG, after: PLACED, at: 11520 });
    const greedy = undone({ placed, before: SONG, after: [SONG[0]] });
    expect(greedy.ok).toBe(false);
    expect(greedy.why).toMatch(/gone/);
  });

  it('⛔ nothing placed is nothing undone — the same clips before and after are no pass', () => {
    const placed = placedAt({ rows: ROWS, before: SONG, after: SONG, at: 11520 });
    const back = undone({ placed, before: SONG, after: SONG });
    expect(back.ok, '⛔ an undo of nothing passed').toBe(false);
    expect(back.why).toMatch(/nothing was placed/);
  });
});

/** ⛔ TASK-387B: a row's *Edit* opens ITS part in the piano roll — a part has no clip. */
describe('openedPart, what the editor shows after Edit', () => {
  const DRUMS = { kind: 'drums', name: 'Machine' };

  it('holds the piano roll on the part, where it showed something else', () => {
    const opened = openedPart({
      before: DRUMS,
      after: { kind: 'roll', name: 'Pattern 1' },
      name: 'Pattern 1',
    });
    expect(opened.ok, opened.why).toBe(true);
  });

  it('⛔ the editor unchanged, the drum grid, or another part in the roll fails', () => {
    expect(openedPart({ before: DRUMS, after: DRUMS, name: 'Pattern 1' }).ok).toBe(false);
    const other = openedPart({
      before: DRUMS,
      after: { kind: 'roll', name: 'Grand' },
      name: 'Pattern 1',
    });
    expect(other.ok).toBe(false);
    expect(other.why).toMatch(/not the part/);
  });

  it('⛔ that part already open is a press that cannot be told from nothing', () => {
    const roll = { kind: 'roll', name: 'Pattern 1' };
    const same = openedPart({ before: roll, after: roll, name: 'Pattern 1' });
    expect(same.ok, '⛔ a roll already on the part passed as opened').toBe(false);
    expect(same.why).toMatch(/already/);
  });

  it('⛔ no name to look for is never a pass', () => {
    expect(openedPart({ before: DRUMS, after: { kind: 'roll', name: '' }, name: '' }).ok).toBe(
      false,
    );
    expect(openedPart({ before: DRUMS, after: { kind: 'roll', name: 'x' }, name: null }).ok).toBe(
      false,
    );
  });
});

/**
 * ⛔⛔ TASK-387C: *Pattern* + Play loops the open pattern — the playhead, read
 * over several snapshots, stays inside the pattern's length and comes round.
 */
describe('loopedInside, the playhead over a run of snapshots', () => {
  const LENGTH = 7680;

  it('holds a playhead that moves inside the pattern and comes round', () => {
    const looped = loopedInside([0, 1000, 3000, 5000, 7000, 500, 2500], LENGTH);
    expect(looped.ok, looped.why).toBe(true);
    expect(looped.wraps).toBe(1);
  });

  it('⛔⛔ a playhead that ran on past the pattern (the song played) fails', () => {
    const song = loopedInside([0, 2000, 4000, 6000, 8000, 10000, 500], LENGTH);
    expect(song.ok, '⛔⛔ the song passed as the pattern looping').toBe(false);
    expect(song.why).toMatch(/left the pattern/);
  });

  it('⛔ a playhead that never moved, or never came round, is no loop', () => {
    expect(loopedInside([0, 0, 0, 0, 0, 0], LENGTH).why).toMatch(/never moved/);
    const once = loopedInside([0, 1000, 2000, 3000, 4000, 5000], LENGTH);
    expect(once.ok).toBe(false);
    expect(once.why).toMatch(/round/);
  });

  it('⛔ too few snapshots, a snapshot with no playhead, or no length is never a pass', () => {
    expect(loopedInside([0, 7000, 100], LENGTH).ok).toBe(false);
    expect(loopedInside([0, 1000, Number.NaN, 7000, 100, 200], LENGTH).ok).toBe(false);
    expect(loopedInside([0, 1000, 3000, 7000, 100, 200], 0).ok).toBe(false);
  });
});

/** ⛔ TASK-387C: the rack's playhead ring — `data-playing` and `--rack-step` — walks its steps. */
describe("ringWalked, the rack's playhead ring over a run of snapshots", () => {
  const at = (step, playing = 'true') => ({ playing, step });

  it('holds a ring drawn in every snapshot, on steps of the pattern, moving', () => {
    const walked = ringWalked([at('0'), at('3'), at('7'), at('12')], 32);
    expect(walked.ok, walked.why).toBe(true);
  });

  it('⛔ a snapshot with no ring drawn fails', () => {
    const idle = ringWalked([at('0'), at('', 'false'), at('7')], 32);
    expect(idle.ok).toBe(false);
    expect(idle.why).toMatch(/no ring/);
  });

  it('⛔⛔ an empty --rack-step is no step, never step 0', () => {
    const blank = ringWalked([at(''), at('3'), at('7')], 32);
    expect(blank.ok, '⛔⛔ an empty custom property read as step 0').toBe(false);
  });

  it('⛔ a ring that stood still, or on a step past the pattern, fails', () => {
    expect(ringWalked([at('4'), at('4'), at('4')], 32).why).toMatch(/still/);
    expect(ringWalked([at('4'), at('32'), at('5')], 32).ok).toBe(false);
  });

  it('⛔ too few snapshots is never a pass', () => {
    expect(ringWalked([at('1'), at('2')], 32).ok).toBe(false);
    expect(ringWalked([], 32).ok).toBe(false);
  });
});

/** ⛔ TASK-387C: *Song* puts the playhead back where the song had it. */
describe("backWhereItWas, the song's playhead given back", () => {
  const LOOP_END = 7680 * 65536;
  const SONG_AT = 11520 * 65536;

  it("holds the song's place, which pattern mode could never have put it at", () => {
    const back = backWhereItWas({ songAt: SONG_AT, after: SONG_AT, loopEnd: LOOP_END });
    expect(back.ok, back.why).toBe(true);
  });

  it('⛔ a playhead left in the pattern, or anywhere else, fails', () => {
    expect(backWhereItWas({ songAt: SONG_AT, after: 0, loopEnd: LOOP_END }).ok).toBe(false);
    expect(backWhereItWas({ songAt: SONG_AT, after: SONG_AT + 1, loopEnd: LOOP_END }).ok).toBe(
      false,
    );
  });

  it("⛔ a song's place inside the pattern cannot be told from staying — never a pass", () => {
    const inside = backWhereItWas({ songAt: 960 * 65536, after: 960 * 65536, loopEnd: LOOP_END });
    expect(inside.ok, '⛔ a return that cannot be told from staying passed').toBe(false);
    expect(inside.why).toMatch(/cannot be told/);
  });

  it('⛔ no reading, or no pattern length, is never a pass', () => {
    expect(backWhereItWas({ songAt: Number.NaN, after: Number.NaN, loopEnd: LOOP_END }).ok).toBe(
      false,
    );
    expect(backWhereItWas({ songAt: SONG_AT, after: SONG_AT, loopEnd: 0 }).ok).toBe(false);
  });
});

/** ⛔ TASK-387C: a refusal that says the reason asked about — not another one. */
describe('refusedFor, a command refused for the reason asked', () => {
  const PHRASE = 'Pattern mode is for listening';
  const call = (ok, body) => ({ command: 'transport_toggle_record', ok, status: 200, body });

  it('holds a refusal in those words', () => {
    const said = refusedFor(
      call(false, JSON.stringify(`${PHRASE}. Switch to Song to record into the arrangement.`)),
      PHRASE,
    );
    expect(said.ok, said.why).toBe(true);
  });

  it('⛔⛔ a command that was TAKEN fails — Record ran in pattern mode', () => {
    const taken = refusedFor(call(true, '{"audio":{}}'), PHRASE);
    expect(taken.ok).toBe(false);
    expect(taken.why).toMatch(/taken/);
  });

  it('⛔ a refusal for another reason ("nothing is armed") is not this one', () => {
    const other = refusedFor(call(false, '"nothing is armed"'), PHRASE);
    expect(other.ok, '⛔ the wrong refusal passed').toBe(false);
    expect(other.why).toMatch(/another reason/);
  });

  it('⛔ a command never asked is never a pass', () => {
    expect(refusedFor(null, PHRASE).why).toMatch(/never asked/);
    expect(refusedFor(undefined, PHRASE).ok).toBe(false);
  });
});

/**
 * ⛔⛔ TASK-387D: the knob's art loaded — its atlas and its pointer, the
 * theme's own files, decoded, on every surface photographed.
 */
describe("knobArtLoaded, the knob's renders on each surface", () => {
  const url = (theme, layer) => `http://tauri.localhost/ui/fader/${theme}/${layer}.webp`;
  const surface = (name, theme, { knobs = 4, width = 256 } = {}) => ({
    name,
    knobs,
    layers: [
      { layer: 'knob_atlas', url: url(theme, 'knob_atlas'), width: width * 4 },
      { layer: 'knob_pointer', url: url(theme, 'knob_pointer'), width },
    ],
  });
  const OK = [{ url: url('dark', 'knob_atlas'), status: 200 }];

  it("holds the theme's atlas and pointer, decoded, on every surface", () => {
    const loaded = knobArtLoaded({
      theme: 'dark',
      surfaces: [surface('the mixer', 'dark'), surface('the face', 'dark')],
      responses: OK,
    });
    expect(loaded.ok, loaded.why).toBe(true);
  });

  it("⛔ the other theme's files fail", () => {
    const wrong = knobArtLoaded({
      theme: 'light',
      surfaces: [surface('the mixer', 'dark')],
      responses: [],
    });
    expect(wrong.ok, "⛔ the dark theme's knob passed in the light").toBe(false);
    expect(wrong.why).toMatch(/not the light/);
  });

  it('⛔⛔ a render that did not decode (natural width 0), or never resolved, fails', () => {
    const broken = knobArtLoaded({
      theme: 'dark',
      surfaces: [surface('the mixer', 'dark', { width: 0 })],
      responses: [],
    });
    expect(broken.ok, '⛔⛔ a knob image that never loaded passed').toBe(false);
    expect(broken.why).toMatch(/did not load/);
    const bare = surface('the mixer', 'dark');
    const unresolved = { ...bare, layers: [{ ...bare.layers[0], url: null }, bare.layers[1]] };
    expect(knobArtLoaded({ theme: 'dark', surfaces: [unresolved], responses: [] }).ok).toBe(false);
    const pointerless = { ...bare, layers: [bare.layers[0]] };
    expect(knobArtLoaded({ theme: 'dark', surfaces: [pointerless], responses: [] }).ok).toBe(false);
  });

  it('⛔ a request for the knob answered with an error fails, though the picture decoded', () => {
    const refused = knobArtLoaded({
      theme: 'dark',
      surfaces: [surface('the mixer', 'dark')],
      responses: [...OK, { url: url('dark', 'knob_pointer'), status: 404 }],
    });
    expect(refused.ok).toBe(false);
    expect(refused.why).toMatch(/404/);
  });

  it('⛔ a surface with no knob, or no surface at all, is never a pass', () => {
    expect(
      knobArtLoaded({
        theme: 'dark',
        surfaces: [surface('the mixer', 'dark', { knobs: 0 })],
        responses: OK,
      }).why,
    ).toMatch(/no knob/);
    expect(knobArtLoaded({ theme: 'dark', surfaces: [], responses: OK }).ok).toBe(false);
  });
});

describe('isMainWindowUrl', () => {
  // ⛔⛔ The 0.9.0 release window, 2026-10-31: the splash's page was still
  // `about:blank` when the probe looked, so it was taken for the main window
  // and closed under the probe's first wait.
  it("takes the app's own page, never a page not yet navigated or the splash", () => {
    expect(isMainWindowUrl('http://tauri.localhost/'), '⛔⛔ the main window was refused').toBe(
      true,
    );
    expect(isMainWindowUrl('tauri://localhost/index.html')).toBe(true);
    expect(
      isMainWindowUrl('about:blank'),
      '⛔⛔ a page not yet navigated passed as the main window',
    ).toBe(false);
    expect(isMainWindowUrl(''), '⛔⛔ a page with no address passed').toBe(false);
    expect(isMainWindowUrl('http://tauri.localhost/splash.html'), '⛔⛔ the splash passed').toBe(
      false,
    );
  });
});

describe("headerGround, where a press on a track's header lands on the header itself", () => {
  // ⛔⛔ The 0.9.0 release window, 2026-10-31, at ×1.5 (1707 × 1019 css px): the
  // File Explorer's splitter is 24 px of hit target over 6 px of hairline, its
  // box 311–335, and the first header began at 326.67 — so a press at the
  // header's corner (4, 4) landed on the splitter, and the click waited 30 s.
  const SPLITTER_REACH = 335;
  const header = { x: 326.67, y: 176.4, width: 195.33, height: 96 };
  const line = { x: 357.64, y: 194.46, width: 160.36, height: 24 };
  const fill = { x: 441.18, y: 206.46, width: 48.82, height: 0 };

  it("answers the middle of the name line's empty stretch, as an offset into the header", () => {
    const at = headerGround({ header, line, fill });
    expect(at?.x).toBeCloseTo(441.18 + 48.82 / 2 - 326.67, 2);
    expect(at?.y).toBeCloseTo(194.46 + 12 - 176.4, 2);
  });

  it("⛔⛔ never the header's corner: the press lands past the splitter's reach", () => {
    const at = headerGround({ header, line, fill });
    expect(header.x + (at?.x ?? 4), '⛔⛔ the press is under the splitter').toBeGreaterThan(
      SPLITTER_REACH,
    );
  });

  it('⚠ takes the height from the name line: the stretch is an empty span with none', () => {
    const atTop = headerGround({ header, line, fill: { ...fill, y: line.y } });
    expect(atTop?.y).toBeCloseTo(line.y + line.height / 2 - header.y, 2);
  });

  it('⚠ only the part of the stretch inside the header: it hides what runs past its edge', () => {
    const wide = { ...fill, width: 200 };
    const at = headerGround({ header, line, fill: wide });
    expect(at?.x).toBeCloseTo((441.18 + header.x + header.width) / 2 - header.x, 2);
  });

  it('⛔ no room to press (a long name squeezes the stretch out) or nothing measured is null', () => {
    expect(headerGround({ header, line, fill: { ...fill, width: 0 } })).toBeNull();
    expect(headerGround({ header, line, fill: { ...fill, width: 3 } })).toBeNull();
    expect(headerGround({ header, line, fill: null })).toBeNull();
    expect(headerGround({ header, line: null, fill })).toBeNull();
    expect(headerGround({ header: null, line, fill })).toBeNull();
    expect(
      headerGround({ header, line, fill: { ...fill, x: header.x + header.width + 10 } }),
      'a stretch outside the header passed',
    ).toBeNull();
  });
});

describe('standSaid, a stand in a few words', () => {
  // ⛔ The 0.9.0 release window, 2026-10-31: each guitar's check was named
  // through the bridge's shape — a guitar's asset on its card — from what the
  // probe EXPECTS, which carries it directly: "guitar/undefined on undefined".
  it("says the bridge's answer, a guitar by its card's asset and model", () => {
    expect(standSaid({ kind: 'guitar', card: { asset: 'overdriven', model: 'rock' } })).toBe(
      'guitar/overdriven on rock',
    );
    expect(standSaid({ kind: 'piano', piano: 'grand' })).toBe('piano/grand');
    expect(standSaid({ kind: 'pads' })).toBe('pads');
  });

  it('⛔⛔ says what is expected of one, a guitar by its asset — never "undefined"', () => {
    const said = standSaid({ kind: 'guitar', asset: 'pluckBass' });
    expect(said, "⛔⛔ the expectation was said through the answer's shape").toBe(
      'guitar/pluckBass',
    );
    expect(said).not.toMatch(/undefined/);
  });

  it('no answer is said so', () => {
    expect(standSaid(null)).toBe('no answer');
    expect(standSaid(undefined)).toBe('no answer');
  });
});

describe('interceptorOf and pressable, whether the pointer can press a control', () => {
  // ⛔⛔ The 0.9.0 release window, 2026-10-31: PACK's ✕ sat under the pack's
  // own sticky heading, and the probe's click waited 30 s and threw.
  const RUN3 = [
    'locator.click: Timeout 30000ms exceeded.',
    'Call log:',
    "\u001b[2m  - waiting for getByTestId('pack-remove-0')\u001b[22m",
    '\u001b[2m      - <h3 class="wavelyne-browser-heading">…</h3> intercepts pointer events\u001b[22m',
    '\u001b[2m    - retrying click action\u001b[22m',
  ].join('\n');

  it('names what covers the control, its colours taken off', () => {
    expect(interceptorOf(RUN3)).toBe('<h3 class="wavelyne-browser-heading">…</h3>');
  });

  it('⚠ the last element named, where the cover changed while it waited', () => {
    const changed = `${RUN3}\n      - <div class="wavelyne-splitter">…</div> intercepts pointer events`;
    expect(interceptorOf(changed)).toBe('<div class="wavelyne-splitter">…</div>');
  });

  it('is null where nothing covered it (another reason, or no message)', () => {
    expect(
      interceptorOf('locator.click: Timeout 5000ms exceeded.\n  - element is not visible'),
    ).toBe(null);
    expect(interceptorOf('')).toBe(null);
    expect(interceptorOf(undefined)).toBe(null);
  });

  /** A locator whose trial click answers `outcome`, keeping what it was asked. */
  const fake = (outcome) => {
    const asked = [];
    return {
      asked,
      click: async (options) => {
        asked.push(options);
        if (outcome instanceof Error) throw outcome;
      },
    };
  };

  it('⛔ asks a TRIAL click, so nothing is pressed, and holds one that would land', async () => {
    const key = fake(null);
    expect(await pressable(key, 1234)).toEqual({ ok: true, why: '' });
    expect(key.asked).toEqual([{ trial: true, timeout: 1234 }]);
  });

  it('⛔⛔ a covered control is not pressable, and says what covers it', async () => {
    const said = await pressable(fake(new Error(RUN3)));
    expect(said.ok).toBe(false);
    expect(said.why).toBe(
      'out of the pointer\'s reach: <h3 class="wavelyne-browser-heading">…</h3> intercepts pointer events',
    );
  });

  it('any other refusal is not pressable either, with its first line', async () => {
    const said = await pressable(fake(new Error('locator.click: Timeout 5000ms exceeded.\nmore')));
    expect(said).toEqual({ ok: false, why: 'locator.click: Timeout 5000ms exceeded.' });
  });
});

describe("wheelKeptRuler, a wheel over the timeline and the arrangement's ruler", () => {
  // ⛔⛔ The 0.9.0 release window, 2026-10-31, the stage open: one notch
  // scrolled the arrangement's own tracks 120 px AND its region 120 px, so the
  // toolbar and the ruler left the screen (the ruler's top 148 → 28).
  const clip = { top: 107, bottom: 239 };
  const before = { tracks: 0, ruler: { top: 148, bottom: 176 }, clip };

  it('holds a wheel that scrolled the tracks and left the ruler where it was', () => {
    const said = wheelKeptRuler({ before, after: { ...before, tracks: 120 } });
    expect(said.ok).toBe(true);
  });

  it("⛔⛔ the run's own numbers: the region scrolled too, and the ruler left the screen", () => {
    const after = { tracks: 120, ruler: { top: 28, bottom: 56 }, clip };
    const said = wheelKeptRuler({ before, after });
    expect(said.ok).toBe(false);
    expect(said.why).toMatch(/ruler/);
    expect(said.why).toMatch(/120 px/);
  });

  it('⛔ a ruler that moved but stayed on screen still moved: the region scrolled', () => {
    const after = {
      tracks: 120,
      ruler: { top: 140, bottom: 168 },
      clip: { top: 107, bottom: 239 },
    };
    expect(wheelKeptRuler({ before, after }).ok).toBe(false);
  });

  it('⛔ a wheel that scrolled no tracks is no pass, the ruler held or not', () => {
    const said = wheelKeptRuler({ before, after: { ...before } });
    expect(said.ok).toBe(false);
    expect(said.why).toMatch(/no track/);
  });

  it('⛔ a ruler not on screen before the wheel, or nothing measured, is never a pass', () => {
    const hidden = { ...before, ruler: { top: 28, bottom: 56 } };
    expect(wheelKeptRuler({ before: hidden, after: { ...hidden, tracks: 120 } }).ok).toBe(false);
    expect(wheelKeptRuler({ before: null, after: before }).ok).toBe(false);
    expect(wheelKeptRuler({ before, after: null }).ok).toBe(false);
  });
});

describe('clipBox, the part of a box every scroller around it shows', () => {
  it('is the intersection of the boxes', () => {
    const column = { x: 326, y: 176, width: 196, height: 1152 };
    const region = { x: 320, y: 107, width: 1310, height: 132 };
    expect(clipBox([column, region])).toEqual({ x: 326, y: 176, width: 196, height: 63 });
  });

  it('is null where the boxes do not meet, or there are none', () => {
    expect(
      clipBox([
        { x: 0, y: 0, width: 10, height: 10 },
        { x: 0, y: 20, width: 10, height: 10 },
      ]),
    ).toBeNull();
    expect(clipBox([])).toBeNull();
    expect(clipBox(null)).toBeNull();
  });
});

describe("revealPlan, how a point of a track's row is brought beside the timeline and on screen", () => {
  // ⛔⛔ The 0.9.0 release window, 2026-10-31. ▶ Run 5: the headers column was
  // every track tall, so the old test (the header inside the column) passed a
  // row 800 px below the region. ▶ Run 10, the arrangement held to its region:
  // the wheel moves the tracks alone (its own `scrollY`, over the timeline or
  // the headers), and the region scrolls only by its own scrollbar — which it
  // has with the stage open, its tracks floored at one 64 px row in 132 px.
  const ROW = 96;
  const box = (y, height, x = 326, width = 196) => ({ x, y, width, height });

  /** The fixed arrangement, the stage open: toolbar 70, ruler 28, tracks 64, bar 12, Session Rewind 53 in 132 px. */
  function stageOpen(row) {
    const BODY = { top: 107, height: 132 };
    const TRACKS = 107 + 70 + 28;
    const state = { B: 0, S: 0 };
    const look = () => {
      const top = TRACKS - state.B;
      const shownTop = Math.max(top, BODY.top);
      const shownBottom = Math.min(top + 64, BODY.top + BODY.height);
      return {
        header: box(top + row * ROW - state.S, ROW),
        canvas: box(top, 64, 522, 851),
        clip: shownBottom > shownTop ? box(shownTop, shownBottom - shownTop) : null,
      };
    };
    const act = (plan) => {
      if (plan.over === 'timeline') {
        state.S = Math.max(0, Math.min(12 * ROW - 64, state.S + plan.wheel));
      } else if (plan.scroll === 'tracks') {
        // ⚠ The row brought wholly into the region, as the region's own scroll does.
        const top = TRACKS - state.B;
        if (top < BODY.top) state.B -= BODY.top - top;
        else if (top + 64 > BODY.top + BODY.height) state.B += top + 64 - (BODY.top + BODY.height);
      }
    };
    return { look, act };
  }

  /** The region that fits (the stage closed): 295 px of tracks, the region never scrolls. */
  function stageClosed(row) {
    const state = { S: 0 };
    const look = () => ({
      header: box(205 + row * ROW - state.S, ROW),
      canvas: box(205, 295, 522, 851),
      clip: box(205, 295),
    });
    const act = (plan) => {
      if (plan.over === 'timeline') {
        state.S = Math.max(0, Math.min(12 * ROW - 295, state.S + plan.wheel));
      }
    };
    return { look, act };
  }

  it("⛔⛔ run 5's numbers: a row drawn far below the timeline is not shown, and the timeline's wheel turns to it", () => {
    const plan = revealPlan({
      header: box(176 + 11 * ROW, ROW),
      canvas: box(176, 431),
      clip: box(176, 63),
      below: true,
    });
    expect(plan.shown, '⛔⛔ a row with no timeline beside it passed as shown').toBeFalsy();
    expect(plan).toMatchObject({ over: 'timeline' });
    expect(plan.wheel).toBeGreaterThan(0);
  });

  it('⛔⛔ brings the point aimed at to rest, for every row and every aim, the stage open or closed', () => {
    for (const world of [stageOpen, stageClosed]) {
      for (let row = 0; row < 12; row += 1) {
        for (const aim of [30, ROW / 2]) {
          const { look, act } = world(row);
          let plan = revealPlan({ ...look(), aim, below: true });
          let steps = 0;
          while (plan !== null && !plan.shown && steps < 20) {
            act(plan);
            steps += 1;
            plan = revealPlan({ ...look(), aim, below: true });
          }
          const where = `${world.name}, row ${row + 1}, aim ${aim}`;
          expect(plan?.shown, `${where}: not shown after ${steps}`).toBe(true);
          const { header, canvas, clip } = look();
          const point = header.y + aim;
          expect(point, `${where}: off the timeline`).toBeGreaterThanOrEqual(canvas.y);
          expect(point).toBeLessThanOrEqual(canvas.y + canvas.height);
          expect(point, `${where}: off the region`).toBeGreaterThanOrEqual(clip.y);
          expect(point).toBeLessThanOrEqual(clip.y + clip.height);
        }
      }
    }
  });

  it("⚠ aims at the row's middle unless told otherwise", () => {
    const at = { canvas: box(205, 64), clip: box(205, 64) };
    // The middle at 205 + 32: shown. The top 10 px only: not.
    expect(revealPlan({ header: box(205 + 32 - ROW / 2, ROW), ...at })).toEqual({ shown: true });
    expect(revealPlan({ header: box(205 + 32 - ROW / 2, ROW), aim: 10, ...at }).shown).toBeFalsy();
  });

  it("a point beside the timeline but off the region is brought on by the region's own scroll, never the wheel", () => {
    const plan = revealPlan({ header: box(205, ROW), canvas: box(205, 64), clip: box(205, 20) });
    expect(plan).toEqual({ scroll: 'tracks' });
  });

  it('⚠ tracks scrolled wholly off the region are scrolled back first', () => {
    expect(revealPlan({ header: box(400, ROW), canvas: box(400, 64), clip: null })).toEqual({
      scroll: 'tracks',
    });
  });

  it("with no header drawn (virtualised away), turns by the track's place in the order", () => {
    const at = { canvas: box(205, 64), clip: box(205, 64) };
    expect(revealPlan({ header: null, ...at, below: true })).toEqual({
      over: 'timeline',
      wheel: 60,
    });
    expect(revealPlan({ header: null, ...at, below: false })).toEqual({
      over: 'timeline',
      wheel: -60,
    });
  });

  it('no timeline on the page is nothing to reveal into', () => {
    expect(revealPlan({ header: box(0, ROW), canvas: null, clip: box(0, 63) })).toBeNull();
  });
});

describe('drawnWithin, a surface drawn inside its own box', () => {
  // ⛔⛔ The 0.9.0 release window, 2026-10-31: the drum grid opened 0 px tall
  // in the 260 px editor, its automation lane (197 px) and take lanes (98 px)
  // keeping theirs, and its toolbar and rows were painted over those lanes.
  const grid = { x: 383, y: 629, width: 1059, height: 0 };
  const parts = [
    { name: 'wavelyne-roll-tools', box: { x: 383, y: 629, width: 1059, height: 68 } },
    { name: 'wavelyne-drums-body', box: { x: 383, y: 697, width: 1059, height: 400 } },
  ];

  it("⛔⛔ the run's own numbers: a grid of no height, its parts spilling, is not drawn within", () => {
    const said = drawnWithin(grid, parts);
    expect(said.ok, '⛔⛔ a grid painted over the lanes passed').toBe(false);
    expect(said.why).toMatch(/0 px tall/);
    expect(said.why).toMatch(/wavelyne-roll-tools/);
  });

  it('holds a grid with room, every part inside it', () => {
    const roomy = { ...grid, height: 300 };
    const fits = [
      { name: 'wavelyne-roll-tools', box: { x: 383, y: 629, width: 1059, height: 68 } },
      { name: 'wavelyne-drums-body', box: { x: 383, y: 697, width: 1059, height: 232 } },
    ];
    expect(drawnWithin(roomy, fits)).toEqual({
      ok: true,
      why: '300 px tall, its 2 parts inside it',
    });
  });

  it('⛔ one part past its foot is a spill, though it has height', () => {
    const said = drawnWithin({ ...grid, height: 100 }, parts);
    expect(said.ok).toBe(false);
    expect(said.why).toMatch(/wavelyne-drums-body/);
    expect(said.why).not.toMatch(/wavelyne-roll-tools/);
  });

  it('⛔ no surface, or no parts to judge, is never a pass', () => {
    expect(drawnWithin(null, parts).ok).toBe(false);
    expect(drawnWithin(grid, []).ok).toBe(false);
  });
});

describe('openPanelCard, the card whose panel the rack has open', () => {
  // ⛔⛔ The 0.9.0 release window, run 11 (2026-10-31): a stock device's Open
  // closes its panel when it is already open (`DeviceRack.tsx`), so (13)'s
  // Open on the drum machine — left open by (12) — shut the face it came for.
  it('is the card drawn just before the panel, the panel sitting under its card', () => {
    expect(
      openPanelCard(['device-card-a', 'device-card-b', 'device-panel-bench', 'device-card-c']),
    ).toBe('b');
  });

  it('is null with no panel open, or a panel under no card', () => {
    expect(openPanelCard(['device-card-a', 'device-card-b'])).toBeNull();
    expect(openPanelCard(['device-panel-bench', 'device-card-a'])).toBeNull();
    expect(openPanelCard([])).toBeNull();
  });
});

// ── Phases M5 and M6 (425.5b, `probe-m5.mjs`) ─────────────────────────────

describe('bridgeRefusals: the score bridge’s refusals, which arrive as answers', () => {
  const score = (answer, extra = {}) => ({
    command: 'score',
    ok: true,
    status: 200,
    body: JSON.stringify(answer),
    askedAt: 0,
    ...extra,
  });

  it('finds a refusal the page asked for and nobody saw (a 200, no error header)', () => {
    const found = bridgeRefusals([
      score({ id: 1, ok: { open: true } }),
      score({ id: 2, error: { key: 'bridge.lessonInRoom' } }),
      { command: 'mixer_state', ok: true, status: 200, body: '{"error":"a field"}', askedAt: 1 },
    ]);
    expect(found.map((each) => each.refusal.key)).toEqual(['bridge.lessonInRoom']);
  });

  it('leaves out a refusal the probe asked for, by its own excuse', () => {
    const calls = [
      score({ id: 1, error: { key: 'bridge.lessonInRoom' } }),
      score({ id: 2, error: { key: 'bridge.badArgs' } }),
    ];
    const found = bridgeRefusals(calls, (_, answer) => answer.error.key === 'bridge.lessonInRoom');
    expect(found.map((each) => each.refusal.key)).toEqual(['bridge.badArgs']);
  });

  it('tells which command an answer answers, from what the call sent', () => {
    const sent = JSON.stringify({ body: JSON.stringify({ id: 7, command: 'listen_open' }) });
    expect(bridgeCommandOf(score({ id: 7, error: { key: 'x' } }, { sent }))).toBe('listen_open');
    expect(bridgeCommandOf({ command: 'mixer_state', sent: '{"track":"1"}' })).toBeNull();
    expect(bridgeCommandOf({ command: 'score', sent: '' })).toBeNull();
    expect(bridgeCommandOf({ command: 'score' })).toBeNull();
  });

  it('⛔ is not fooled: an answer of null, a call the IPC refused and a body that is not JSON are not bridge refusals', () => {
    expect(
      bridgeRefusals([
        score({ id: 1, ok: null }),
        score({ id: 2, error: { key: 'x' } }, { ok: false }),
        { command: 'score', ok: true, status: 200, body: 'not json', askedAt: 3 },
      ]),
    ).toEqual([]);
  });
});

describe('samePlace: a window back where it was left (TASK-408A)', () => {
  const place = (x, y, width = 640, height = 480) => ({ x, y, width, height });

  it('is a pass within the slack on every edge', () => {
    expect(samePlace(place(100, 200), place(102, 197)).ok).toBe(true);
  });

  it('names what moved past the slack', () => {
    const verdict = samePlace(place(100, 200), place(100, 260, 700));
    expect(verdict.ok).toBe(false);
    expect(verdict.why).toContain('y, width moved');
  });

  it('⛔ is never a pass with nothing read either side', () => {
    expect(samePlace(null, place(1, 1)).ok).toBe(false);
    expect(samePlace(place(1, 1), null).why).toBe('it did not come back');
    expect(samePlace(place(1, 1), { x: 1, y: 1 }).ok).toBe(false);
  });
});

describe('faceMoved: a live face drawing the sound as it moves (TASK-414)', () => {
  it('is a pass when the readings drew different pictures', () => {
    expect(faceMoved(['M0 1', 'M0 2', 'M0 3', 'M0 3']).ok).toBe(true);
  });

  it('⛔ a face drawing one picture over and over stood still', () => {
    const verdict = faceMoved(Array.from({ length: 10 }, () => 'M0 0 L1 1'));
    expect(verdict.ok).toBe(false);
    expect(verdict.why).toContain('stood still');
  });

  it('⛔ a face not drawn, or drawn empty, is no reading', () => {
    expect(faceMoved([null, null, '', 'M0 1']).ok).toBe(false);
    expect(faceMoved([]).ok).toBe(false);
  });
});

describe('processAlive', () => {
  it('is this process, and is no process that cannot exist', () => {
    expect(processAlive(process.pid)).toBe(true);
    // ⚠ Above any pid Windows or Linux hands out.
    expect(processAlive(2 ** 31 - 2)).toBe(false);
  });
});
