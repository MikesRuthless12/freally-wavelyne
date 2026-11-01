/**
 * Handscore's transport tests (its TASK-026 and TASK-041), carried — and the
 * feed that puts the clock on Wavelyne's one transport (TASK-366, TASK-352).
 *
 * ⛔ **And the one that waited for the stage**: *draws each key down on the
 * frame its note is due* times a hand plan through the stage's note index
 * (`stage/noteIndex`) on the song's own clock (`stage/time`) — back with
 * TASK-372, which put the stage on this clock.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { Arrangement, HandPlan } from '../../bindings/score';
import type { MeterSnapshot } from '../../lib/meterBridge';
import { songIndex } from '../../stage/noteIndex';
import { msAt } from '../../stage/time';
import type { TransportState } from '../lib/bridge-types';
import GENERATIONS from '../test/ipc-generations.json';
import {
  PPQ,
  TEMPO_ASK_MS,
  VisualClock,
  followTransport,
  msPerTick,
  reportOf,
  useScoreTransport,
} from './transport';

const { invoke, listeners } = vi.hoisted(() => ({
  invoke: vi.fn(),
  listeners: new Set<(snapshot: unknown) => void>(),
}));

vi.mock('../lib/ipc', () => ({ invoke }));
vi.mock('../../state/meters', () => ({
  onSnapshot: (listener: (snapshot: unknown) => void) => {
    listeners.add(listener);
    return () => listeners.delete(listener);
  },
}));

describe('the transport between reports (TASK-026)', () => {
  it('knows how long a tick lasts', () => {
    expect(msPerTick(120) * PPQ).toBeCloseTo(500, 6);
  });
});

/** A small seeded generator: the same noise every run. */
function rng(seed: number) {
  let s = seed;
  return () => {
    s = (s * 1664525 + 1013904223) % 2 ** 32;
    return s / 2 ** 32;
  };
}

/**
 * The transport, simulated: it runs from `t0` at `bpm`; it is read every
 * 33 ms, and each reading lands 2–12 ms after the asking — late by a different
 * amount each time.
 */
function simulate(bpm: number, loopTicks: number, latencyMs = 0) {
  const clock = new VisualClock();
  clock.latencyMs = latencyMs;
  const random = rng(7);
  const t0 = 1000;
  const truth = (t: number) => ((((t - t0) / msPerTick(bpm)) % loopTicks) + loopTicks) % loopTicks;
  const pending: { asked: number; arrives: number; tick: number }[] = [];
  let nextAsk = t0;
  const frames: { now: number; drawn: number; truth: number }[] = [];
  clock.report({ playing: true, tick: 0, bpm, loopTicks }, t0);
  for (let now = t0; now < t0 + 6000; now += 1000 / 60) {
    while (nextAsk <= now) {
      const trip = 2 + random() * 10;
      // Read somewhere on the way: not always the middle.
      const read = nextAsk + trip * (0.3 + random() * 0.4);
      pending.push({ asked: nextAsk, arrives: nextAsk + trip, tick: truth(read) });
      nextAsk += 33;
    }
    // Each answer is read when it lands, as the page's promise resolves.
    while (pending.length && pending[0]!.arrives <= now) {
      const { tick, arrives, asked } = pending.shift()!;
      clock.report({ playing: true, tick, bpm, loopTicks }, arrives, asked);
    }
    frames.push({ now, drawn: clock.tick(now), truth: truth(now - latencyMs) });
  }
  return { frames, clock };
}

describe('the visual clock (TASK-041)', () => {
  it('keeps time to well under 2 ms of jitter from late, uneven reports', () => {
    const bpm = 96;
    const loop = 7680;
    const { frames } = simulate(bpm, loop);
    // After a second to settle: the error, the short way round the loop, in ms.
    const errors = frames.slice(60).map(({ drawn, truth }) => {
      let d = drawn - truth;
      if (d > loop / 2) d -= loop;
      if (d < -loop / 2) d += loop;
      return d * msPerTick(bpm);
    });
    const mean = errors.reduce((a, b) => a + b, 0) / errors.length;
    const jitter = Math.max(...errors.map((e) => Math.abs(e - mean)));
    expect(jitter).toBeLessThan(2);
    // And on time, within a couple of milliseconds.
    expect(Math.abs(mean)).toBeLessThan(2);
  });

  it('draws each key down on the frame its note is due, within one frame (TASK-372)', () => {
    // ▶ Handscore's, carried: a generated song's plan, as the page receives it, timed on the
    // song's own clock — where the stage times every note (`stage/time.ts`).
    const song = GENERATIONS.records[0]!.playable as unknown as {
      arrangement: Arrangement;
      handPlan: HandPlan;
    };
    const plan = song.handPlan;
    const bpm = song.arrangement.bpm;
    const loop = song.arrangement.loopTicks;
    const index = songIndex(plan, bpm);
    const latency = 40;
    const { frames } = simulate(bpm, loop, latency);
    const frameMs = 1000 / 60;
    // ⚠ The notes due inside the six simulated seconds: this song runs longer than
    // Handscore's scale did.
    const due = (tick: number) => 1000 + tick * msPerTick(bpm) + latency;
    const heard = plan.events.filter((e) => e.startTick > 0 && due(e.startTick) < 6900);
    expect(heard.length).toBeGreaterThan(40);
    for (const event of heard) {
      // The frame it is due: its tick in the music, plus the visual latency.
      const down = frames.find(
        ({ drawn }) =>
          index.press(event.pitch, msAt(song, drawn)) > 0 &&
          drawn >= event.startTick &&
          drawn < event.startTick + event.lenTicks,
      );
      expect(down, `pitch ${event.pitch} at ${event.startTick}`).toBeDefined();
      expect(Math.abs(down!.now - due(event.startTick))).toBeLessThanOrEqual(frameMs + 1);
    }
  });

  it('snaps on a jump, wraps at the loop, and holds the start for the latency', () => {
    const clock = new VisualClock();
    clock.latencyMs = 50;
    clock.report({ playing: true, tick: 0, bpm: 120, loopTicks: 3840 }, 0);
    // The latency behind a start, the start is drawn — not the loop's end.
    expect(clock.tick(20)).toBe(0);
    expect(clock.tick(550)).toBeCloseTo(PPQ, 3);
    // A seek is a jump: it snaps.
    clock.report({ playing: true, tick: 2000, bpm: 120, loopTicks: 3840 }, 600);
    expect(clock.tick(650)).toBeCloseTo(2000, 3);
    // Past the loop's end it wraps.
    expect(clock.tick(650 + 2 * 500)).toBeCloseTo(2000 + 2 * PPQ - 3840, 3);
    // Stopped, it holds.
    clock.report({ playing: false, tick: 0, bpm: 120, loopTicks: 3840 }, 3000);
    expect(clock.tick(9000)).toBe(0);
    expect(clock.running).toBe(false);
  });

  it('keeps the visual latency within 0–200 ms', () => {
    const clock = new VisualClock();
    clock.latencyMs = 500;
    expect(clock.latencyMs).toBe(200);
    clock.latencyMs = -3;
    expect(clock.latencyMs).toBe(0);
  });
});

describe('⛔ Wavelyne’s loop, which starts anywhere (TASK-366)', () => {
  const BAR = 3840;

  it('plays straight on up to a brace at bar 3, and only then goes round it', () => {
    const clock = new VisualClock();
    // A two-bar loop over bars 3 and 4, the music starting at bar 1.
    clock.report({ playing: true, tick: 0, bpm: 120, loopTicks: 2 * BAR, loopStart: 2 * BAR }, 0);
    // One bar in (two seconds at 120): before the brace, not wrapped.
    expect(clock.tick(2000)).toBeCloseTo(BAR, 3);
    // Four and a half bars in: past the brace's end, round to bar 3½.
    expect(clock.tick(9000)).toBeCloseTo(2 * BAR + BAR / 2, 3);
  });

  it('plays straight on from past the brace’s end, as the transport does (TASK-372)', () => {
    // ⛔ `Transport::loop_boundary`: the wrap applies only to a playhead inside the brace (or
    // before it, on its way in). Located past bar 5 with a brace over bars 3–4, it plays on.
    const clock = new VisualClock();
    clock.report(
      { playing: true, tick: 5 * BAR, bpm: 120, loopTicks: 2 * BAR, loopStart: 2 * BAR },
      0,
    );
    expect(clock.tick(2000)).toBeCloseTo(6 * BAR, 3);
    // Located back inside it, it goes round again.
    clock.report(
      { playing: true, tick: 3 * BAR, bpm: 120, loopTicks: 2 * BAR, loopStart: 2 * BAR },
      2000,
    );
    expect(clock.tick(2000 + 4000)).toBeCloseTo(3 * BAR, 3);
  });

  it('takes a report inside the loop as the place it is, not a jump', () => {
    const clock = new VisualClock();
    const loop = { playing: true, bpm: 120, loopTicks: 2 * BAR, loopStart: 2 * BAR };
    clock.report({ ...loop, tick: 4 * BAR - 10 }, 0);
    // Just round the loop, a little late: the clock leans, it does not snap
    // half a loop away.
    clock.report({ ...loop, tick: 2 * BAR + 5 }, 10);
    expect(clock.tick(10)).toBeGreaterThanOrEqual(2 * BAR);
    expect(clock.tick(10)).toBeLessThan(2 * BAR + 100);
  });
});

/** A meter snapshot with only what the feed reads. */
function snapshot(position: number, state: string, seam: number): MeterSnapshot {
  return {
    transport: { position, state, xruns: 0, seconds: 0, countIn: 0 },
    signals: { seam },
  } as unknown as MeterSnapshot;
}

/** Every listener the feed registered, told about one snapshot. */
function publish(next: MeterSnapshot): void {
  for (const listener of listeners) listener(next);
}

const ANSWER: TransportState = {
  playing: true,
  tick: 0,
  bpm: 90,
  loopStart: 3840,
  loopTicks: 7680,
  arrangementId: '7',
};

describe('⛔⛔ the feed: Wavelyne’s pushed playhead, and transport_get only for the rest (TASK-352)', () => {
  beforeEach(() => {
    invoke.mockReset();
    invoke.mockResolvedValue(ANSWER);
    listeners.clear();
    useScoreTransport.setState({ state: null });
  });

  const asks = () => invoke.mock.calls.filter(([command]) => command === 'transport_get').length;

  it('reads the playhead from every snapshot, in Handscore’s ticks', async () => {
    const clock = new VisualClock();
    let now = 0;
    const stop = followTransport(clock, () => now);
    await vi.waitFor(() => expect(useScoreTransport.getState().state).toEqual(ANSWER));
    // Two beats in, stopped: the snapshot's subticks, divided down.
    publish(snapshot(2 * PPQ * 2 ** 16, 'stopped', 1));
    expect(clock.tick(now)).toBe(2 * PPQ);
    expect(clock.tempo).toBe(90);
    now = 16;
    publish(snapshot(2 * PPQ * 2 ** 16 + 2 ** 15, 'stopped', 1));
    expect(clock.tick(now)).toBe(2 * PPQ + 0.5);
    stop();
    expect(listeners.size).toBe(0);
  });

  it('⛔ asks transport_get on a press and on a project change — never every frame while still', async () => {
    const clock = new VisualClock();
    let now = 0;
    followTransport(clock, () => now);
    await vi.waitFor(() => expect(asks()).toBe(1));
    publish(snapshot(0, 'stopped', 1));
    await vi.waitFor(() => expect(asks()).toBe(2));
    // Sixty still frames, nothing changed: not one more question.
    for (let frame = 1; frame <= 60; frame += 1) {
      now = frame * 16;
      publish(snapshot(0, 'stopped', 1));
    }
    expect(asks()).toBe(2);
    // An edit moves the seam serial (a tempo, a brace): asked again.
    publish(snapshot(0, 'stopped', 2));
    await vi.waitFor(() => expect(asks()).toBe(3));
    // A press: asked again.
    publish(snapshot(0, 'playing', 2));
    await vi.waitFor(() => expect(asks()).toBe(4));
  });

  it('asks for the tempo at the playhead at most every TEMPO_ASK_MS while the music moves', async () => {
    const clock = new VisualClock();
    let now = 0;
    followTransport(clock, () => now);
    publish(snapshot(0, 'playing', 1));
    await vi.waitFor(() => expect(asks()).toBe(2));
    const second = 1000;
    for (let at = 16; at <= second; at += 16) {
      now = at;
      publish(snapshot(at * 2 ** 16, 'playing', 1));
      await Promise.resolve();
    }
    // A second of frames is four questions at most, not sixty.
    await vi.waitFor(() => expect(asks()).toBeGreaterThanOrEqual(2 + 3));
    expect(asks()).toBeLessThanOrEqual(2 + second / TEMPO_ASK_MS);
  });

  it('turns a snapshot into the clock’s report', () => {
    expect(reportOf(snapshot(3 * 2 ** 16, 'recording', 4), ANSWER)).toEqual({
      playing: true,
      tick: 3,
      bpm: 90,
      loopTicks: 7680,
      loopStart: 3840,
    });
    // Before transport_get has answered: the default tempo, and no loop.
    expect(reportOf(snapshot(0, 'stopped', 0), null)).toMatchObject({
      playing: false,
      bpm: 120,
      loopTicks: 0,
    });
  });
});
