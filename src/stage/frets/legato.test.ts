/**
 * Legato on the stage (PRD FR-060, FR-067; roadmap TASK-081): a slide's fingertip stays down
 * and crosses each fret wire within one 60 fps frame of the step the sound makes there (the
 * plan's `steps`, the one timing both read) — and the string's sounding wire steps with it; a
 * hammer-on falls 10–15 mm onto its string, landing on its onset; a pull-off flicks its string
 * toward the treble as it lets go; the picking hand plays none of them.
 */

import * as THREE from 'three';
import { beforeAll, describe, expect, it } from 'vitest';

import type { StageSong } from '../input';
import type { FretEvent, StrokeEvent } from '../../bindings/score';
import { parseHands } from '../../score/test/models';
import { msPerTick } from '../../score/state/transport';
import type { HandDriver } from '../hands/pose';
import { NECKS, fretX } from './layout';
import { HAMMER, PULL, fretContact, fretDriver, fretReport, poseFrettingHand } from './pose';
import { pickFrame, pickLine } from './pick';
import { guitarSong, pressingAt, tipX, wireAhead } from './song';

const FRAME = 1000 / 60;
const BPM = 100;
/** The core's slide pace (`frets::SLIDE_MS_PER_FRET`). */
const SLIDE_MS_PER_FRET = 30;

/** A note on the electric's string 3, as the plan writes it. */
function fret(
  id: number,
  tick: number,
  len: number,
  f: number,
  finger: number,
  technique = 'pick',
  slideFrom: number | null = null,
): FretEvent {
  return {
    noteId: id,
    startTick: tick,
    lenTicks: len,
    string: 3,
    fret: f,
    finger,
    barreTo: null,
    technique,
    slideFrom,
  };
}

/** The core's own steps for a slide (`frets::slide_steps`): the last on the note's onset. */
function steps(e: FretEvent, before: number): FretEvent {
  const count = Math.abs((e.slideFrom ?? e.fret) - e.fret);
  const span = Math.max(
    count,
    Math.min(Math.floor(before / 2), Math.floor((count * SLIDE_MS_PER_FRET) / msPerTick(BPM))),
  );
  return {
    ...e,
    steps: Array.from(
      { length: count },
      (_, i) => e.startTick - span + Math.floor((span * (i + 1)) / count),
    ),
  };
}

/** A line on string 3: picked 5, hammered 7, pulled back to 5, picked, slid up to 9, slid down to 6. */
function legatoSong() {
  const q = 960;
  const frets: FretEvent[] = [
    fret(1, 0, q, 5, 1),
    fret(2, q, q, 7, 3, 'hammer'),
    fret(3, 2 * q, q, 5, 1, 'pull'),
    fret(4, 4 * q, q, 5, 1),
    steps(fret(5, 5 * q, q, 9, 1, 'slide', 5), q),
    steps(fret(6, 6 * q, q, 6, 1, 'slide', 9), q),
  ];
  const strokes: StrokeEvent[] = [
    { tick: 0, strings: [3], direction: 'down', by: 'pick', vel: 90, notes: [1], offsets: [0] },
    {
      tick: 4 * q,
      strings: [3],
      direction: 'down',
      by: 'pick',
      vel: 90,
      notes: [4],
      offsets: [0],
    },
  ];
  const loaded = {
    arrangement: {
      id: 'legato',
      bpm: BPM,
      loopTicks: 8 * q,
      parts: [
        {
          kind: 'melody',
          notes: frets.map((f) => ({
            id: f.noteId,
            startTick: f.startTick,
            lenTicks: f.lenTicks,
            pitch: 55 + f.fret,
            vel: 90,
          })),
        },
      ],
    },
    handPlan: {
      frets,
      strokes,
      events: [],
      pads: [],
      offPads: [],
      anchors: [],
      unreachable: [],
      cost: 0,
    },
    match: null,
  } as unknown as StageSong;
  return guitarSong(loaded, 'electric');
}

let left: HandDriver;

beforeAll(async () => {
  left = fretDriver((await parseHands()).left);
});

describe('legato on the stage (PRD FR-060, FR-067)', () => {
  it('carries a slide’s fingertip across each wire within one frame of its step, pressed all the way', () => {
    const song = legatoSong();
    const neck = NECKS.electric;
    const report = fretReport();
    const world = new THREE.Matrix4();
    const slides = song.notes.filter(
      (n) => n.technique === 'slide' && n.on >= 0 && n.on < song.loopMs,
    );
    expect(slides).toHaveLength(2);
    for (const note of slides) {
      const from = note.slideFrom!;
      const up = note.fret > from;
      const wires = up
        ? Array.from({ length: note.fret - from }, (_, k) => from + k)
        : Array.from({ length: from - note.fret }, (_, k) => from - 1 - k);
      expect(note.steps).toHaveLength(wires.length);
      // The frames from before the slide sets off to after it lands.
      const start = Math.floor((note.steps[0]! - 100) / FRAME);
      const end = Math.ceil((note.on + 120) / FRAME);
      wires.forEach((wire, k) => {
        const x = fretX(neck.scaleMm, wire);
        let crossed: number | null = null;
        for (let f = start; f <= end; f++) {
          const t = f * FRAME;
          poseFrettingHand(song, t, left, world, neck.wire, report);
          const pad = report.pads.index.at[0]!;
          if (up ? pad >= x - 0.05 : pad <= x + 0.05) {
            crossed = t;
            break;
          }
        }
        expect(crossed, `wire ${wire}`).not.toBeNull();
        const late = crossed! - note.steps[k]!;
        expect(late, `wire ${wire}`).toBeGreaterThanOrEqual(-0.05 * FRAME);
        expect(late, `wire ${wire}`).toBeLessThanOrEqual(FRAME);
      });
      // Pressed the whole way: from setting off to landing, the string is held down.
      for (let t = note.steps[0]! - 20; t <= note.on + 60; t += FRAME / 4) {
        // (On a wire's very instant it is on that wire: either side of it is checked.)
        if (note.steps.some((step) => Math.abs(step - t) < 0.5)) continue;
        const hold = pressingAt(song, 3, t);
        expect(hold, `at ${t}`).not.toBeNull();
        // The string sounds from the wire ahead of the fingertip: the step the sound makes.
        const wire = wireAhead(neck, tipX(neck, hold!, t));
        const due = note.steps.filter((s) => s <= t).length;
        expect(wire).toBe(up ? from + due : from - due);
      }
    }
  });

  it('drops a hammer-on onto its string from 10–15 mm, landing on its onset', () => {
    const song = legatoSong();
    const neck = NECKS.electric;
    const report = fretReport();
    const world = new THREE.Matrix4();
    const hammer = song.notes.find((n) => n.technique === 'hammer' && n.on >= 0)!;
    const goal = new THREE.Vector3();
    fretContact(
      neck,
      3,
      tipX(neck, pressingAt(song, 3, hammer.on + 1)!, hammer.on),
      neck.wire,
      goal,
    );
    poseFrettingHand(song, hammer.on - HAMMER.ms, left, world, neck.wire, report);
    const above = report.pads.ring.at[1]! - goal.y * 1000;
    expect(above).toBeGreaterThanOrEqual(10);
    expect(above).toBeLessThanOrEqual(15);
    // Falling faster as it goes, and on its string at its onset.
    poseFrettingHand(song, hammer.on - HAMMER.ms / 2, left, world, neck.wire, report);
    const half = report.pads.ring.at[1]! - goal.y * 1000;
    expect(half).toBeGreaterThan(above / 2);
    poseFrettingHand(song, hammer.on, left, world, neck.wire, report);
    const at = report.pads.ring.at;
    expect(
      Math.hypot(at[0]! - goal.x * 1000, at[1]! - goal.y * 1000, at[2]! - goal.z * 1000),
    ).toBeLessThan(3);
    expect(report.pads.ring.pressing).toBe(true);
  });

  it('flicks a pull-off’s string toward the treble as the finger lets go', () => {
    const song = legatoSong();
    const neck = NECKS.electric;
    const report = fretReport();
    const world = new THREE.Matrix4();
    const pull = song.notes.find((n) => n.technique === 'pull' && n.on >= 0)!;
    poseFrettingHand(song, pull.on - 1, left, world, neck.wire, report);
    const before = report.pads.ring.at[2]!;
    poseFrettingHand(song, pull.on + PULL.ms, left, world, neck.wire, report);
    const flicked = before - report.pads.ring.at[2]!;
    expect(flicked).toBeGreaterThanOrEqual(4);
    expect(flicked).toBeLessThanOrEqual(6);
    // The finger it pulls off to is down already, the string sounding from its fret.
    expect(wireAhead(neck, tipX(neck, pressingAt(song, 3, pull.on + 1)!, pull.on + 1))).toBe(5);
  });

  it('picks none of them: the pick is off the string at every legato onset', () => {
    const song = legatoSong();
    const line = pickLine(song);
    const tip = new THREE.Vector3();
    for (const note of song.notes.filter((n) => n.technique !== 'pick' && n.on >= 0)) {
      pickFrame(line, note.on, new THREE.Matrix4(), tip);
      const z = line.zs[3]!;
      const y = line.ys[3]!;
      expect(Math.abs(tip.z - z) > 2 || tip.y - y > 2).toBe(true);
    }
  });
});
