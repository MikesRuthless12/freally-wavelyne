/**
 * ⛔⛔ **THE STAGE'S NOTE AT A TICK IS THE TRACK'S** — Phase M3, TASK-372 (PRD FR-092's own
 * check).
 *
 * A track's notes are ticks. The transport plays them through the tempo map and round its brace,
 * and the stage reads where it is from Wavelyne's one clock (`scoreClock`, fed by the meter
 * snapshot). These drive a [`VisualClock`] the way the feed does — a report a frame, the tempo at
 * the playhead with it — from a transport simulated tick by tick through **a tempo change
 * mid-song** and **a brace that starts at bar 2**, and ask the stage which keys are down
 * (`songIndex` at [`songMsAt`], what `Stage.placeKeys` reads) against what the track sounds at the
 * transport's tick.
 *
 * ⚠ The reports carry the exact tempo at the playhead. The feed asks it at most every 250 ms
 * (`TEMPO_ASK_MS`) and the clock leans or snaps to each report; that lag is the feed's, held by
 * `score/state/transport.test.ts`, and not what is tested here.
 */

import { describe, expect, it } from 'vitest';

import type { Arrangement, HandPlan, PlayedNote } from '../bindings/score';
import GENERATIONS from '../score/test/ipc-generations.json';
import { VisualClock, msPerTick } from '../score/state/transport';
import type { StageSong } from './input';
import { songIndex } from './noteIndex';
import { msAt, songMsAt } from './time';

const BAR = 3840;
const QUARTER = 960;
/** A frame of the page's clock, ms. */
const FRAME = 16;

/** ⛔ The tempo map: 120 for bar 1, then half that from bar 2 on. */
const tempoAt = (tick: number) => (tick < BAR ? 120 : 60);

/**
 * Four bars of quarter notes, each 600 ticks long, every pitch its own — so no key is struck
 * twice and a lit key names one note.
 */
const NOTES: PlayedNote[] = Array.from({ length: 16 }, (_, i) => ({
  id: i,
  startTick: Math.floor(i / 4) * BAR + (i % 4) * QUARTER,
  lenTicks: 600,
  pitch: 60 + i,
  vel: 90,
  slideTo: null,
  slideMs: null,
}));

/** The track as the bridge answers it (`stage_get`): one part, its plan a finger a note. */
function song(): StageSong {
  const record = GENERATIONS.records[0]!.playable as unknown as {
    arrangement: Arrangement;
    handPlan: HandPlan;
  };
  const part = { ...structuredClone(record.arrangement.parts[0]!), notes: NOTES };
  const arrangement: Arrangement = {
    ...structuredClone(record.arrangement),
    // ⚠ The opening tempo: the motions' feel. Every note is timed by its tick.
    bpm: 120,
    bars: 4,
    loopTicks: 0,
    parts: [part],
  };
  delete arrangement.drums;
  const handPlan: HandPlan = {
    ...structuredClone(record.handPlan),
    events: NOTES.map((note) => ({
      noteId: note.id,
      part: part.kind,
      startTick: note.startTick,
      lenTicks: note.lenTicks,
      pitch: note.pitch,
      vel: note.vel,
      hand: 'right' as const,
      finger: 1,
    })),
    anchors: [],
    unreachable: [],
  };
  return { arrangement, handPlan };
}

/** ⛔ What the track sounds at `tick`: every note from its start up to, not including, its end. */
const trackSounds = (tick: number) =>
  NOTES.filter((n) => n.startTick <= tick && tick < n.startTick + n.lenTicks).map((n) => n.pitch);

/** Whether `tick` is clear of every note's edges, so a frame's lateness cannot decide it. */
const clearOfEdges = (tick: number) =>
  NOTES.every((n) => Math.abs(tick - n.startTick) > 60 && Math.abs(tick - n.startTick - 600) > 60);

interface Brace {
  start: number;
  ticks: number;
}

/**
 * ⛔ The transport, a frame at a time: from `from`, through the tempo map, round `brace` once it
 * is inside it (Wavelyne's own rule: `Transport::loop_boundary` — straight on before the brace,
 * and after it).
 */
function* transport(from: number, frames: number, brace: Brace | null) {
  let tick = from;
  for (let frame = 0; frame < frames; frame++) {
    yield { now: frame * FRAME, tick };
    const inside = brace !== null && tick < brace.start + brace.ticks;
    tick += FRAME / msPerTick(tempoAt(tick));
    if (brace && inside && tick >= brace.start + brace.ticks) tick -= brace.ticks;
  }
}

/** The pitches the stage has down at `now`, every frame the transport is clear of an edge. */
function played(from: number, frames: number, brace: Brace | null) {
  const stage = song();
  const keys = songIndex(stage.handPlan, stage.arrangement.bpm, stage.arrangement);
  const clock = new VisualClock();
  const checked: { tick: number; stage: number[]; track: number[] }[] = [];
  for (const { now, tick } of transport(from, frames, brace)) {
    clock.report(
      {
        playing: true,
        tick,
        bpm: tempoAt(tick),
        loopStart: brace?.start ?? 0,
        loopTicks: brace?.ticks ?? 0,
      },
      now,
    );
    if (!clearOfEdges(tick)) continue;
    const ms = songMsAt(stage, clock, now);
    checked.push({ tick, stage: ms === null ? [] : keys.sounding(ms), track: trackSounds(tick) });
  }
  return checked;
}

describe('⛔⛔ the stage plays the track’s notes where the transport plays them (FR-092)', () => {
  it('unlooped, through a tempo change mid-song', () => {
    // Bar 1 at 120 is two seconds; bars 2–4 at 60, twelve more.
    const checked = played(0, Math.ceil(13_500 / FRAME), null);
    expect(checked.length).toBeGreaterThan(400);
    for (const { tick, stage, track } of checked) expect(stage, `at tick ${tick}`).toEqual(track);
    // ⚠ Both sides of the change were heard, and a gap was a gap.
    expect(checked.some(({ tick, track }) => tick < BAR && track.length > 0)).toBe(true);
    expect(checked.some(({ tick, track }) => tick > 2 * BAR && track.length > 0)).toBe(true);
    expect(checked.some(({ track }) => track.length === 0)).toBe(true);
  });

  it('looped, round a brace that starts at bar 2 — straight in from bar 1, then round it', () => {
    const brace = { start: BAR, ticks: BAR };
    // Bar 1, then the brace three times over.
    const checked = played(0, Math.ceil((2000 + 3 * 4000) / FRAME), brace);
    for (const { tick, stage, track } of checked) expect(stage, `at tick ${tick}`).toEqual(track);
    expect(checked.every(({ tick }) => tick < 2 * BAR)).toBe(true);
    expect(checked.filter(({ tick }) => tick >= BAR).length).toBeGreaterThan(300);
  });

  it('looped, from past the brace: straight on, as the transport plays it', () => {
    const brace = { start: BAR, ticks: BAR };
    const checked = played(2 * BAR + 100, Math.ceil(7000 / FRAME), brace);
    for (const { tick, stage, track } of checked) expect(stage, `at tick ${tick}`).toEqual(track);
    expect(checked.some(({ tick }) => tick > 3 * BAR)).toBe(true);
  });
});

describe('a seek and a scrub snap the stage to the new place', () => {
  it('lands on the notes at the tick the transport jumped to, in the frame it arrives', () => {
    const stage = song();
    const keys = songIndex(stage.handPlan, stage.arrangement.bpm, stage.arrangement);
    const clock = new VisualClock();
    const drawn = () => keys.sounding(songMsAt(stage, clock, 0) ?? Number.NaN);
    // Stopped, scrubbed across the song: each place is drawn as it is reported.
    for (const tick of [
      100,
      2 * BAR + QUARTER + 300,
      BAR + 2 * QUARTER + 50,
      3 * BAR + 3 * QUARTER,
    ]) {
      clock.report({ playing: false, tick, bpm: tempoAt(tick), loopTicks: 0 }, 0);
      expect(drawn(), `scrubbed to ${tick}`).toEqual(trackSounds(tick));
    }
    // Playing, a seek far away: the clock snaps rather than leaning there.
    clock.report({ playing: true, tick: 100, bpm: 120, loopTicks: 0 }, 0);
    const far = 3 * BAR + 2 * QUARTER + 100;
    clock.report({ playing: true, tick: far, bpm: 60, loopTicks: 0 }, FRAME);
    expect(keys.sounding(songMsAt(stage, clock, FRAME) ?? Number.NaN)).toEqual(trackSounds(far));
  });

  it('times a tick on the song’s own clock, which the hover preview asks for too', () => {
    const stage = song();
    expect(msAt(stage, BAR)).toBeCloseTo(2000, 6);
    // ⚠ The song's clock, not the tempo at the playhead: bar 3 is four seconds in at 120.
    expect(msAt(stage, 2 * BAR)).toBeCloseTo(4000, 6);
  });
});

describe('nothing to draw', () => {
  it('is nothing with no song or no clock', () => {
    const clock = new VisualClock();
    clock.report({ playing: true, tick: 0, bpm: 120, loopTicks: 0 }, 0);
    expect(songMsAt(null, clock, 0)).toBeNull();
    expect(songMsAt(song(), null, 0)).toBeNull();
  });
});
