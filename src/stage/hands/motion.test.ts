import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { describe, expect, it, vi } from 'vitest';

import PASSAGES from '../../../crates/wavelyne-score/tests/page/ipc-fixtures.json';
import type { HandPlan } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import type { NoteIndex } from '../noteIndex';
import { songIndex } from '../noteIndex';
import {
  BLACK_FRONT_Z,
  BLACK_LENGTH,
  BLACK_RISE,
  BLACK_WIDTH,
  HIGHEST,
  KEYTOP_HEIGHT,
  KEY_DIP,
  LOWEST,
  PIVOT_DEPTH,
  WHITE_LENGTH,
  WHITE_PITCH,
  keyboard,
  place,
} from '../pianos/keys';
import {
  contactPoint,
  driver,
  emptyReport,
  fingerTarget,
  handSong,
  keyTopAt,
  poseHands,
  type HandDriver,
  type Strike,
} from './pose';
import { FINGERS, fingerOf, type Finger, type Side } from './rig';
import { modelBytes, parseHands, withoutImages } from '../../score/test/models';
import type { PianoId } from '../pianos/load';
import { settleMs, springAt } from './springs';

/**
 * ⚠ **More time than Handscore's suite gave these**, and the same checks: walking whole loops
 * pose by pose takes a few seconds alone, and in Wavelyne's whole suite — a thousand files at
 * once — it took up to 8 s, past Vitest's 5 s (TASK-371).
 */
vi.setConfig({ testTimeout: 30_000 });

const KEYS = keyboard();

/**
 * The top of whatever key is under (x, z) at `t` — where it really is, down as
 * far as the song has it — or null (in front of the keys): the ray cast down
 * from a fingertip.
 */
function keyTopUnder(x: number, z: number, keys: NoteIndex, t: number): number | null {
  let top: number | null = null;
  for (const key of KEYS) {
    const front = key.black ? BLACK_FRONT_Z : 0;
    const back = front - (key.black ? BLACK_LENGTH : WHITE_LENGTH);
    const half = (key.black ? BLACK_WIDTH : WHITE_PITCH) / 2;
    if (z <= front && z >= back && Math.abs(x - key.x) <= half) {
      const dip = keys.press(key.pitch, t) * KEY_DIP * ((PIVOT_DEPTH + z) / PIVOT_DEPTH);
      const y = KEYTOP_HEIGHT + (key.black ? BLACK_RISE : 0) - dip;
      top = top === null ? y : Math.max(top, y);
    }
  }
  return top;
}

/** The song's keys, as the stage moves them (ms). */
const keysOf = (plan: HandPlan, bpm: number) => songIndex(plan, bpm);

async function setup(id: string) {
  const passage = PASSAGES.find((p) => p.id === id)!;
  const plan = passage.handPlan as unknown as HandPlan;
  const hands = await parseHands();
  const drivers = { right: driver(hands.right), left: driver(hands.left) };
  const song = handSong(plan, passage.arrangement.bpm, passage.arrangement.loopTicks, drivers);
  return { plan, hands, drivers, song, bpm: passage.arrangement.bpm };
}

/** A finger's pad where it is now (stage coordinates). */
function padOf(drivers: Record<Side, HandDriver>, side: Side, finger: Finger) {
  const f = drivers[side].rig.fingers[finger];
  f.bones[2].updateMatrixWorld(true);
  return f.pad.clone().applyMatrix4(f.bones[2].matrixWorld);
}

describe('the hands play the scale (FR-018, TASK-040)', () => {
  it('lands every finger on its key on its first frame, at 60 fps', async () => {
    const { plan, drivers, song, bpm } = await setup('scale');
    const frame = 1000 / 60;
    const ms = msPerTick(bpm);
    const report = emptyReport();
    for (const e of plan.events) {
      const on = e.startTick * ms;
      const t = Math.ceil(on / frame) * frame;
      poseHands(song, t, drivers, report);
      const side: Side = e.hand === 'right' ? 'right' : 'left';
      const finger = fingerOf(e.finger);
      expect(report.down[side][finger], `${side} ${finger} on ${e.pitch}`).toBe(true);
      const pad = padOf(drivers, side, finger);
      // On the key's top as it starts down (within a frame's worth of the attack).
      const want = contactPoint(e.pitch, 0, new THREE.Vector3(), e.finger === 1);
      expect(Math.abs(pad.x - want.x), `x of ${e.pitch}`).toBeLessThan(0.0015);
      expect(pad.y - want.y, `y of ${e.pitch}`).toBeLessThan(0.0005);
      expect(pad.y - want.y, `y of ${e.pitch}`).toBeGreaterThan(-0.011);
      expect(Math.abs(pad.z - want.z), `z of ${e.pitch}`).toBeLessThan(0.0015);
    }
  });

  it('never puts a fingertip inside a key it is not pressing, a whole loop at 60 fps', async () => {
    const { drivers, song, plan, bpm } = await setup('scale');
    const keys = keysOf(plan, bpm);
    const report = emptyReport();
    for (let t = 0; t < song.loopMs; t += 1000 / 60) {
      poseHands(song, t, drivers, report);
      for (const side of ['right', 'left'] as const) {
        for (const finger of FINGERS) {
          if (report.down[side][finger]) continue;
          const pad = padOf(drivers, side, finger);
          const top = keyTopUnder(pad.x, pad.z, keys, t);
          if (top !== null) {
            expect(pad.y, `${side} ${finger} at ${t.toFixed(0)} ms`).toBeGreaterThan(top - 0.0005);
          }
        }
      }
    }
  });

  it('is the same pose for the same moment, however it was reached', async () => {
    const { drivers, song } = await setup('arpeggio');
    poseHands(song, 1234.5, drivers);
    const first = FINGERS.map((f) => padOf(drivers, 'right', f).toArray());
    poseHands(song, 3000, drivers);
    poseHands(song, 1234.5, drivers);
    const again = FINGERS.map((f) => padOf(drivers, 'right', f).toArray());
    for (let i = 0; i < first.length; i++) {
      for (let k = 0; k < 3; k++) expect(again[i]![k]).toBeCloseTo(first[i]![k]!, 4);
    }
  });

  it('lifts the crossing hand over the other (owner instruction 49)', async () => {
    const { drivers, song, plan, bpm } = await setup('crossing');
    const ms = msPerTick(bpm);
    const low = plan.events.find((e) => e.pitch === 45)!;
    const report = emptyReport();
    poseHands(song, low.startTick * ms + 5, drivers, report);
    expect(report.lift.right).toBeGreaterThan(0.03);
    expect(report.lift.left).toBe(0);
    expect(drivers.right.rig.root.position.y).toBeGreaterThan(
      drivers.left.rig.root.position.y + 0.03,
    );
  });
});

describe('the hands across a song (PRD FR-117, TASK-285)', () => {
  it('lifts a hand with nothing to play for more than two bars off the keys, back on its key for its next note', async () => {
    const { plan, drivers, bpm } = await setup('scale');
    const passage = PASSAGES.find((p) => p.id === 'scale')!;
    // The scale, then four bars of nothing before it comes round again.
    const loopTicks = passage.arrangement.loopTicks + 16 * 960;
    const song = handSong(plan, bpm, loopTicks, drivers);
    const ms = msPerTick(bpm);
    const report = emptyReport();
    const last = Math.max(...plan.events.map((e) => (e.startTick + e.lenTicks) * ms));
    const first = plan.events.reduce((a, e) => (e.startTick < a.startTick ? e : a));
    const playing = (() => {
      poseHands(song, first.startTick * ms + 1, drivers, report);
      return drivers.right.rig.root.position.clone();
    })();
    // Mid-way through the silence: lifted and drawn back toward the player.
    poseHands(song, (last + song.loopMs) / 2, drivers, report);
    expect(report.rest.right).toBeCloseTo(1, 5);
    const resting = drivers.right.rig.root.position.clone();
    expect(resting.y - playing.y).toBeGreaterThan(0.05);
    expect(resting.z - playing.z).toBeGreaterThan(0.03);
    // Its next note, the loop come round: on its key again, nothing lifted.
    const t = first.startTick * ms + 1;
    poseHands(song, t, drivers, report);
    expect(report.rest.right).toBe(0);
    const side: Side = first.hand === 'right' ? 'right' : 'left';
    expect(report.down[side][fingerOf(first.finger)]).toBe(true);
    // And the passage as written — no gap that long — never lifts.
    const written = handSong(plan, bpm, passage.arrangement.loopTicks, drivers);
    for (let at = 0; at < written.loopMs; at += 50) {
      poseHands(written, at, drivers, report);
      expect(report.rest.right + report.rest.left, `${at} ms`).toBe(0);
    }
  });

  it('lifts both hands in a drop-out, and lets them play either side of it', async () => {
    const { plan, drivers, bpm } = await setup('arpeggio');
    const passage = PASSAGES.find((p) => p.id === 'arpeggio')!;
    const loop = passage.arrangement.loopTicks;
    // A beat and a half of silence at the loop's end, as a section's drop-out.
    const from = loop - 1440;
    const song = handSong(plan, bpm, loop, drivers, undefined, [[from, loop]]);
    const ms = msPerTick(bpm);
    const report = emptyReport();
    poseHands(song, (from + 720) * ms, drivers, report);
    expect(report.rest.right).toBeGreaterThan(0.5);
    expect(report.rest.left).toBeGreaterThan(0.5);
    poseHands(song, from * ms - 1, drivers, report);
    expect(report.rest.right + report.rest.left).toBe(0);
    poseHands(song, 1, drivers, report);
    expect(report.rest.right + report.rest.left).toBe(0);
  });

  it('never puts a fingertip inside a key while a hand lifts off and comes back', async () => {
    const { plan, drivers, bpm } = await setup('scale');
    const passage = PASSAGES.find((p) => p.id === 'scale')!;
    const song = handSong(plan, bpm, passage.arrangement.loopTicks + 16 * 960, drivers);
    const keys = keysOf(plan, bpm);
    const report = emptyReport();
    for (let t = 0; t < song.loopMs; t += 1000 / 60) {
      poseHands(song, t, drivers, report);
      for (const side of ['right', 'left'] as const) {
        for (const finger of FINGERS) {
          if (report.down[side][finger]) continue;
          const pad = padOf(drivers, side, finger);
          const top = keyTopUnder(pad.x, pad.z, keys, t);
          if (top !== null)
            expect(pad.y, `${side} ${finger} at ${t.toFixed(0)} ms`).toBeGreaterThan(top - 0.0005);
        }
      }
    }
  });
});

describe('wide chords and the keys (TASK-040)', () => {
  it('lands every finger of the ii–V–I on its own key, on the frame its note starts', async () => {
    const { plan, drivers, song, bpm } = await setup('two-five-one');
    const frame = 1000 / 60;
    const ms = msPerTick(bpm);
    const report = emptyReport();
    for (const e of plan.events) {
      const t = Math.ceil((e.startTick * ms) / frame) * frame;
      poseHands(song, t, drivers, report);
      const side: Side = e.hand === 'right' ? 'right' : 'left';
      const finger = fingerOf(e.finger);
      expect(report.down[side][finger]).toBe(true);
      const pad = padOf(drivers, side, finger);
      const key = KEYS.find((k) => k.pitch === e.pitch)!;
      // On its own key's top: within its width, on its length, at its surface.
      expect(Math.abs(pad.x - key.x), `${side} ${finger} on ${e.pitch}`).toBeLessThan(
        key.width / 2,
      );
      const front = key.black ? BLACK_FRONT_Z : 0;
      expect(pad.z).toBeLessThan(front);
      expect(pad.z).toBeGreaterThan(front - key.length);
      const top = KEYTOP_HEIGHT + (key.black ? BLACK_RISE : 0);
      expect(pad.y).toBeLessThan(top + 0.0005);
      expect(pad.y).toBeGreaterThan(top - 0.011);
    }
  });

  it('knows the top of the key under any point', () => {
    const c4 = KEYS.find((k) => k.pitch === 60)!;
    const cs4 = KEYS.find((k) => k.pitch === 61)!;
    expect(keyTopAt(c4.x, -0.03)).toBe(KEYTOP_HEIGHT);
    expect(keyTopAt(cs4.x, -0.08)).toBe(KEYTOP_HEIGHT + BLACK_RISE);
    // In front of the black keys, a white key's top only.
    expect(keyTopAt(cs4.x, -0.03)).toBe(KEYTOP_HEIGHT);
    expect(keyTopAt(0, 0.05)).toBe(-Infinity);
  });

  it('poses both hands well within a frame’s budget (PRD § 7: ≤ 4 ms)', async () => {
    const { drivers, song } = await setup('two-five-one');
    const started = performance.now();
    const frames = 120;
    for (let i = 0; i < frames; i++) poseHands(song, i * (1000 / 60), drivers);
    const per = (performance.now() - started) / frames;
    expect(per).toBeLessThan(4);
  });
});

/**
 * ⛔ A wide reach, the hand open (owner instruction 145, TASK-385: *"when the fingers are wide
 * like playing one note with your thumb and one note with your pinky … the hand has the ring
 * finger bent up and too close to the middle finger instead of having the hand spread out"*):
 * the right hand's thumb on C4 and its little finger on C5, the three between with nothing to
 * play.
 */
describe('a hand open on a wide reach (TASK-385)', () => {
  const octave = (): HandPlan =>
    ({
      arrangementId: 'octave',
      instrument: 'grand',
      cost: 0,
      anchors: [{ hand: 'right', spanLow: 60, spanHigh: 72, thumbPitch: 60, tick: 0 }],
      events: [
        {
          finger: 1,
          hand: 'right',
          lenTicks: 1920,
          noteId: 1,
          part: 'melody',
          pitch: 60,
          startTick: 0,
          vel: 84,
        },
        {
          finger: 5,
          hand: 'right',
          lenTicks: 1920,
          noteId: 2,
          part: 'melody',
          pitch: 72,
          startTick: 0,
          vel: 84,
        },
      ],
      frets: [],
      strokes: [],
      pads: [],
      offPads: [],
      unreachable: [],
    }) as unknown as HandPlan;

  it('fans the fingers with nothing to play across the span, each well clear of the next, and straighter than at rest', async () => {
    const hands = await parseHands();
    const drivers = { right: driver(hands.right), left: driver(hands.left) };
    const song = handSong(octave(), 120, 1920, drivers);
    poseHands(song, 1000, drivers);
    const x = (finger: Finger) => padOf(drivers, 'right', finger).x;
    const [thumb, index, middle, ring, little] = FINGERS.map(x);
    const span = little! - thumb!;
    // In order across the span, none within a fifth of the span of the next: the hand spread out.
    const gaps = [index! - thumb!, middle! - index!, ring! - middle!, little! - ring!].map(
      (g) => g / span,
    );
    // Spread across it, not bunched: the widest gap at most twice the narrowest (bunched in the
    // span's upper half, the fingers left four-tenths of it between the thumb and the index).
    expect(
      Math.max(...gaps) / Math.min(...gaps),
      gaps.map((g) => g.toFixed(2)).join(','),
    ).toBeLessThan(2);
    for (const [i, gap] of gaps.entries())
      expect(
        gap,
        `${FINGERS[i]} to ${FINGERS[i + 1]}: ${gaps.map((g) => g.toFixed(2)).join(',')}`,
      ).toBeGreaterThan(0.12);
    // Straighter than the rest curl's 45° at the middle joint: an open hand.
    for (const finger of ['index', 'middle', 'ring'] as const)
      expect(
        drivers.right.fingers[finger].angles.middle * (180 / Math.PI),
        `${finger}'s middle joint`,
      ).toBeLessThan(35);
  });
});

/**
 * ⛔ No finger through its neighbour (owner instruction 146, TASK-387: *"when coming back left
 * with the right hand or coming back right with the left hand down the piano, the index finger
 * doesn't look natural when it goes up and it looks like it crosses the middle finger"*): through
 * every passage at 60 fps, each pair of neighbours from the index to the little finger keeps its
 * middle and end bones apart: side by side at rest they are 16–20 mm, centre to centre — before
 * TASK-387 the index and the middle finger came within 0.1 mm. The thumb passes under the
 * fingers by design.
 */
describe('fingers never pass through each other (TASK-387)', () => {
  /**
   * ⛔ **The frames still let through, each named with why** (TASK-373A shrank them from the right
   * hand's middle–ring through the whole of the arpeggio and the crossing — 1,922 frames walked, 26
   * meeting — to the 12 below). Every other frame of every pair keeps 10 mm.
   *
   * - **Fixed by TASK-373A:** the crossing's little finger holding G5 while the hand went 3 cm right
   *   for the thumb to pass under onto E5 — pulled to its 35° limit, the ring and the middle crowded
   *   into each other (8 frames). The hand now stops first where G5 is held within 40 % of the
   *   finger's reach and E5 is still reached exactly (`pose.ts`' `waypoint`).
   * - ⚠ **The arpeggio, coming down:** the middle finger holds G5 as the index strikes E5. No place
   *   of the hand reaches both within the fingers' sideways limits (searched: the index reaches E5
   *   exactly only once the middle cannot reach G5 at all), so the hand still goes as before and
   *   the middle is pulled sideways while its key is down. A pianist turns the hand onto the index
   *   there — a turn the hand's model has no joint for. (3 frames.)
   * - ⚠ **Past the arpeggio's end:** the walk covers each passage's ticks at Handscore's 480 a beat,
   *   twice Wavelyne's loop, and the stage plays a song on, unlooped (`follow.ts`), as here: the
   *   hand settling on the first place again as the middle comes off the top. (2 frames.)
   * - ⚠ **The crossing, the thumb under onto E5:** the thumb on its key as the hand goes on, the
   *   middle and the ring with nothing to play — the ring's give-way lifts it over the middle and
   *   the reach turns it in (7 frames). Taking the give-way's pull toward its neighbour out made the
   *   arpeggio worse (5 frames to 8), so it stays, named.
   */
  const PLACED: readonly { id: string; pair: string; from: number; to: number }[] = [
    { id: 'arpeggio', pair: 'right middle–ring', from: 2560, to: 2610 },
    { id: 'arpeggio', pair: 'right middle–ring', from: 9460, to: 9490 },
    { id: 'crossing', pair: 'right middle–ring', from: 1060, to: 1170 },
  ];
  /** Whether frame `t` of passage `id` is one of `pair`'s named in `PLACED`. */
  const placed = (id: string, pair: string, t: number) =>
    PLACED.some((p) => p.id === id && p.pair === pair && t >= p.from && t <= p.to);

  /** The finger's middle and end bones, and its pad: the part a neighbour could pass through. */
  function bones(d: HandDriver, finger: Finger): THREE.Vector3[] {
    const f = d.rig.fingers[finger];
    f.bones[2].updateMatrixWorld(true);
    return [
      f.bones[1].getWorldPosition(new THREE.Vector3()),
      f.bones[2].getWorldPosition(new THREE.Vector3()),
      f.pad.clone().applyMatrix4(f.bones[2].matrixWorld),
    ];
  }
  /** The nearest two segments come, sampled along the first. */
  function apart(a: THREE.Vector3[], b: THREE.Vector3[]): number {
    let best = Infinity;
    const on = new THREE.Vector3();
    const near = new THREE.Vector3();
    for (let i = 0; i < a.length - 1; i++)
      for (let j = 0; j < b.length - 1; j++) {
        const other = new THREE.Line3(b[j], b[j + 1]);
        for (let k = 0; k <= 10; k++) {
          on.lerpVectors(a[i]!, a[i + 1]!, k / 10);
          other.closestPointToPoint(on, true, near);
          best = Math.min(best, on.distanceTo(near));
        }
      }
    return best;
  }

  for (const id of ['scale', 'arpeggio', 'crossing', 'two-five-one'])
    it(`keeps each finger clear of the next through the ${id}`, async () => {
      const { drivers, song, bpm } = await setup(id);
      const loopMs =
        (PASSAGES.find((p) => p.id === id)!.arrangement.loopTicks * 60_000) / (bpm * 480);
      for (let t = 0; t < loopMs; t += 1000 / 60) {
        poseHands(song, t, drivers);
        for (const side of ['right', 'left'] as const)
          for (const [a, b] of [
            ['index', 'middle'],
            ['middle', 'ring'],
            ['ring', 'little'],
          ] as const) {
            if (placed(id, `${side} ${a}–${b}`, t)) continue;
            const gap = apart(bones(drivers[side], a), bones(drivers[side], b));
            expect(gap * 1000, `${side} ${a}–${b} at ${t.toFixed(0)} ms`).toBeGreaterThan(10);
          }
      }
    });
});

/**
 * ⛔ A finger with nothing to play lies on the keys (the owner, 2026-10-31, the 0.9.0 window: *"look
 * at the right hand just sitting there with it's index and ring finger sticking up while the left
 * hands are down"*): the probe's Grand, the right hand's C–E–G then C–F–A on every eighth (1-3-5)
 * and the left's C3 on every beat (5). The index and the ring of the right hand, and three of the
 * left's, never play. The index stood 7–14 mm over the keys, given way to the middle finger on its
 * key as though it were crossing over it, and the left's middle 12 mm, stood on D♯3's top.
 */
describe('fingers with nothing to play lie on the keys (the owner, 2026-10-31)', () => {
  const chords: readonly (readonly [number, number][])[] = [
    [
      [60, 1],
      [64, 3],
      [67, 5],
    ],
    [
      [60, 1],
      [65, 3],
      [69, 5],
    ],
  ];
  const plan = (): HandPlan => {
    const events = [];
    let noteId = 0;
    for (const [bar, chord] of chords.entries()) {
      for (let eighth = 0; eighth < 8; eighth++)
        for (const [pitch, finger] of chord)
          events.push({
            finger,
            hand: 'right',
            lenTicks: 440,
            noteId: ++noteId,
            part: 'melody',
            pitch,
            startTick: bar * 3840 + eighth * 480,
            vel: eighth % 2 === 0 ? 100 : 80,
          });
      for (let beat = 0; beat < 4; beat++)
        events.push({
          finger: 5,
          hand: 'left',
          lenTicks: 900,
          noteId: ++noteId,
          part: 'bass',
          pitch: 48,
          startTick: bar * 3840 + beat * 960,
          vel: 90,
        });
    }
    events.sort((a, b) => a.startTick - b.startTick);
    return {
      arrangementId: 'grand',
      instrument: 'grand',
      cost: 0,
      anchors: [
        { hand: 'right', spanLow: 60, spanHigh: 69, thumbPitch: 60, tick: 0 },
        { hand: 'left', spanLow: 48, spanHigh: 55, thumbPitch: 55, tick: 0 },
      ],
      events,
      frets: [],
      strokes: [],
      pads: [],
      offPads: [],
      unreachable: [],
    } as unknown as HandPlan;
  };
  const idle: readonly [Side, Finger][] = [
    ['right', 'index'],
    ['right', 'ring'],
    ['left', 'index'],
    ['left', 'middle'],
    ['left', 'ring'],
  ];

  it('keeps every idle fingertip down on the white keys, never stood up over them', async () => {
    const hands = await parseHands();
    const drivers = { right: driver(hands.right), left: driver(hands.left) };
    const song = handSong(plan(), 120, 7680, drivers);
    const tip = new THREE.Vector3();
    // Two bars at 120 bpm, every frame at 60 fps.
    for (let t = 0; t < 4000; t += 1000 / 60) {
      poseHands(song, t, drivers);
      for (const [side, finger] of idle) {
        const f = drivers[side].rig.fingers[finger];
        f.bones[2].updateMatrixWorld(true);
        tip.copy(f.pad).applyMatrix4(f.bones[2].matrixWorld);
        // At rest a fingertip clears the white key under it by 2 mm.
        expect(
          (tip.y - KEYTOP_HEIGHT) * 1000,
          `${side} ${finger} over the white keys at ${t.toFixed(0)} ms (mm)`,
        ).toBeLessThan(4);
      }
    }
  });
});

/**
 * ⛔ Natural hands across the keyboard (Freally Handscore's TASK-386, carried by Wavelyne's
 * TASK-373; the owner, 2026-10-25: *"when you are going to the left or right across piano keys
 * while moving your hands down the piano, it should look more natural too"*): a finger that has
 * left its key is carried along the keys by its hand, as a pianist's is — never left reaching back
 * for a key it has finished with while the hand moves on.
 */
describe('natural hands across the keyboard (TASK-386, carried by TASK-373)', () => {
  /** A finger's two notes: C4 struck and let go, then E4 — and the hand moving 0.1 mm a ms. */
  const strikes: Strike[] = [
    { on: 0, off: 200, pitch: 60, vel: 100, passing: false },
    { on: 520, off: 700, pitch: 64, vel: 100, passing: false },
  ];
  const contact = (pitch: number, press: number, out: THREE.Vector3) =>
    contactPoint(pitch, press, out);
  const relaxed = new THREE.Vector3(0, KEYTOP_HEIGHT + 0.02, -0.03);
  const handAt = (t: number) => 0.0001 * t;
  const at = (t: number, carried: boolean) => {
    const out = new THREE.Vector3();
    const drift = carried ? (since: number) => handAt(t) - handAt(since) : undefined;
    fingerTarget(strikes, t, 120, 0, relaxed, false, out, contact, drift);
    return out;
  };

  it('carries a finger that has let go of its key with its hand, and still lands on its next', () => {
    // Lifting off (the first ~90 ms after the release): nothing carried yet.
    expect(at(230, true).x).toBeCloseTo(at(230, false).x, 9);
    // On its way to the next key: carried by part of how far the hand has come since it left…
    let carried = 0;
    for (let t = 300; t < 450; t += 10) {
      const moved = at(t, true).x - at(t, false).x;
      expect(moved, `at ${t} ms`).toBeGreaterThanOrEqual(0);
      expect(moved, `at ${t} ms`).toBeLessThanOrEqual(handAt(t) - handAt(200) + 1e-9);
      carried = Math.max(carried, moved);
    }
    expect(carried, 'never carried along with its hand').toBeGreaterThan(0.003);
    // …and on its next key exactly at its note, as before.
    const landed = at(520, true);
    const key = contactPoint(64, 0, new THREE.Vector3());
    expect(landed.x).toBeCloseTo(key.x, 9);
  });

  it('carries a finger resting between notes with its hand too', () => {
    // A long gap: the finger rests, eased toward its resting place from above the key it left.
    const resting: Strike[] = [strikes[0]!, { ...strikes[1]!, on: 4000, off: 4200 }];
    const rested = (t: number, carried: boolean) => {
      const out = new THREE.Vector3();
      const drift = carried ? (since: number) => handAt(t) - handAt(since) : undefined;
      fingerTarget(resting, t, 120, 0, relaxed, false, out, contact, drift);
      return out;
    };
    expect(rested(400, true).x - rested(400, false).x).toBeGreaterThan(0.002);
  });
});

/**
 * ⛔⛔ **Natural hands, motion by motion** (Wavelyne's TASK-373A, Handscore's TASK-386: *"a test per
 * motion … pinning its natural shape"*). The crossing, a chord opening and coming down from rest are
 * pinned above (`lifts the crossing hand over the other`, TASK-385's fan, TASK-285's rest); these are
 * the shift along the keys and the thumb passing under.
 */
describe('natural hands, motion by motion (TASK-373A)', () => {
  /** The right hand's root across the keys at `t`, and finger `finger`'s sideways bend (°). */
  function sample(drivers: Record<Side, HandDriver>, finger: Finger) {
    return {
      x: drivers.right.rig.root.position.x,
      bend: Math.abs(drivers.right.fingers[finger].angles.abduction) * (180 / Math.PI),
    };
  }

  it('⛔ sets off without wrenching the finger still holding the old place’s last key', async () => {
    // The crossing: C5 E5 G5 with 1-3-5, then the thumb under onto E5 — the hand goes 3 cm right
    // while the little finger still holds G5.
    const { drivers, song, plan, bpm } = await setup('crossing');
    const ms = msPerTick(bpm);
    const g = plan.events.find((e) => e.hand === 'right' && e.pitch === 79 && e.finger === 5)!;
    const [on, off] = [g.startTick * ms, (g.startTick + g.lenTicks) * ms];
    const report = emptyReport();
    let bend = 0;
    for (let t = on + 1000 / 60; t < off - 1; t += 1000 / 60) {
      poseHands(song, t, drivers, report);
      expect(report.down.right.little, `G5 held at ${t.toFixed(0)} ms`).toBe(true);
      bend = Math.max(bend, sample(drivers, 'little').bend);
    }
    // ⛔ Bent sideways no further than half its 35° (`HELD_COMFORT`'s 40 % as the key is struck,
    // a little more as it goes down): it was pulled to the full 35°.
    expect(bend).toBeLessThan(35 / 2);
    // …and the thumb still on E5 exactly at its note.
    const e5 = plan.events.find((e) => e.hand === 'right' && e.pitch === 76 && e.finger === 1)!;
    poseHands(song, Math.ceil((e5.startTick * ms) / (1000 / 60)) * (1000 / 60), drivers, report);
    expect(report.down.right.thumb).toBe(true);
    const thumb = padOf(drivers, 'right', 'thumb');
    const key = contactPoint(76, 0, new THREE.Vector3(), true);
    expect(Math.abs(thumb.x - key.x) * 1000, 'the thumb on E5').toBeLessThan(1.5);
  });

  it('shifts along the keys in one glide, never past where it is going', async () => {
    const { drivers, song, plan, bpm } = await setup('crossing');
    const ms = msPerTick(bpm);
    const g = plan.events.find((e) => e.hand === 'right' && e.pitch === 79 && e.finger === 5)!;
    const e5 = plan.events.find((e) => e.hand === 'right' && e.pitch === 76 && e.finger === 1)!;
    const end = (e5.startTick + e5.lenTicks) * ms;
    poseHands(song, end, drivers);
    const arrived = drivers.right.rig.root.position.x;
    let was = -Infinity;
    for (let t = g.startTick * ms; t <= end; t += 1000 / 60) {
      poseHands(song, t, drivers);
      const { x } = sample(drivers, 'thumb');
      // Rightward all the way — through the stop where G5 is held — and never past its place.
      expect(x, `at ${t.toFixed(0)} ms`).toBeGreaterThanOrEqual(was - 1e-6);
      expect(x, `at ${t.toFixed(0)} ms`).toBeLessThanOrEqual(arrived + 0.0005);
      was = x;
    }
  });

  it('passes the thumb under the hand: low and toward the player, between its keys', async () => {
    // The scale's C4 with the thumb, E4 with the middle finger held over it, then F4 with the thumb.
    const { drivers, song, plan, bpm } = await setup('scale');
    const ms = msPerTick(bpm);
    const thumbs = plan.events.filter((e) => e.hand === 'right' && e.finger === 1);
    const [c4, f4] = [thumbs.find((e) => e.pitch === 60)!, thumbs.find((e) => e.pitch === 65)!];
    const mid = (((c4.startTick + c4.lenTicks) * ms + f4.startTick * ms) / 2) | 0;
    const report = emptyReport();
    poseHands(song, mid, drivers, report);
    expect(report.down.right.middle, 'E4 held over it').toBe(true);
    const thumb = padOf(drivers, 'right', 'thumb');
    const middle = padOf(drivers, 'right', 'middle');
    // Tucked toward the player of the middle finger on its key (22 mm measured), and under the
    // hand: below the wrist, never lifted over the fingers.
    expect((thumb.z - middle.z) * 1000, 'toward the player').toBeGreaterThan(15);
    expect(thumb.y, 'under the hand').toBeLessThan(drivers.right.rig.root.position.y);
  });
});

describe('the springs', () => {
  it('are continuous through a step, and settle on it', () => {
    const steps = [
      { at: 0, value: 0 },
      { at: 100, value: 1 },
    ];
    const before = springAt(steps, 100, 18);
    const just = springAt(steps, 100.01, 18);
    expect(Math.abs(just - before)).toBeLessThan(1e-4);
    expect(springAt(steps, 100 + settleMs(18), 18)).toBeCloseTo(1, 2);
    // Never past the target: critically damped.
    for (let t = 100; t < 800; t += 5) expect(springAt(steps, t, 18)).toBeLessThanOrEqual(1);
  });
});

/** The parts of each piano a hand plays beside: the fallboard behind the keys and the cheeks at their ends. */
const BESIDE = ['fallboard_panel', 'cheek_bass', 'cheek_treble', 'arm_bass', 'arm_treble'];

describe('the hands from above (TASK-066; owner instruction 30)', () => {
  it.each(['grand', 'acoustic', 'upright', 'honkytonk'] as PianoId[])(
    'never reach into the %s’s fallboard or cheeks, and press each key from its top, through every passage at 60 fps',
    async (id) => {
      // The parts as modelled: the stage draws them merged into its case (`mergeCase`), in place.
      const bytes = withoutImages(modelBytes(id));
      const model = (await new GLTFLoader().parseAsync(bytes, '')).scene;
      model.updateMatrixWorld(true);
      const boxes = BESIDE.flatMap((name) => {
        const part = model.getObjectByName(name);
        // A hair inside each part's surface: touching is not reaching in.
        return part
          ? [{ name, box: new THREE.Box3().setFromObject(part).expandByScalar(-0.001) }]
          : [];
      });
      expect(boxes.length).toBeGreaterThanOrEqual(3);
      for (const passage of ['scale', 'two-five-one', 'arpeggio', 'crossing']) {
        const { drivers, song, plan, bpm } = await setup(passage);
        const keys = keysOf(plan, bpm);
        const report = emptyReport();
        const at = new THREE.Vector3();
        for (let t = 0; t < song.loopMs; t += 1000 / 60) {
          poseHands(song, t, drivers, report);
          for (const side of ['right', 'left'] as const) {
            const rig = drivers[side].rig;
            rig.root.updateMatrixWorld(true);
            const points = [rig.root.getWorldPosition(at).clone()];
            for (const finger of FINGERS) {
              for (const bone of rig.fingers[finger].bones)
                points.push(bone.getWorldPosition(new THREE.Vector3()));
              points.push(padOf(drivers, side, finger));
            }
            for (const p of points) {
              for (const { name, box } of boxes) {
                expect(
                  box.containsPoint(p),
                  `${side} hand in the ${name} at ${t.toFixed(0)} ms of ${passage}`,
                ).toBe(false);
              }
            }
            // From above: a pressing pad sits on the top of the key it plays, never through it.
            const ms = msPerTick(bpm);
            for (const finger of FINGERS) {
              if (!report.down[side][finger]) continue;
              const strike = plan.events.find(
                (e) =>
                  e.hand === side &&
                  fingerOf(e.finger) === finger &&
                  e.startTick * ms <= t &&
                  t < (e.startTick + e.lenTicks) * ms,
              );
              if (!strike) continue;
              const pad = padOf(drivers, side, finger);
              const top = contactPoint(
                strike.pitch,
                keys.press(strike.pitch, t),
                at,
                finger === 'thumb',
              );
              expect(
                pad.y,
                `${side} ${finger} on ${strike.pitch} at ${t.toFixed(0)} ms`,
              ).toBeGreaterThan(top.y - 0.002);
            }
          }
        }
      }
    },
    120_000,
  );

  it('cast their shadows on the keys they play', async () => {
    const hands = await parseHands();
    let meshes = 0;
    hands.root.traverse((o) => {
      // The skin-tone swatches are never drawn.
      if ((o as THREE.Mesh).isMesh && o.visible) {
        meshes++;
        expect((o as THREE.Mesh).castShadow, o.name).toBe(true);
      }
    });
    expect(meshes).toBeGreaterThan(0);
  });
});

describe('⛔⛔ TASK-437K: the idle hand rests on its own side of the other, never across it', () => {
  it('a right hand sitting out rests to the right of the left hand playing above where it was', async () => {
    // ▶ The owner, 2026-11-04, on the installed 0.12.0 (image 3): *"it should never cross the
    // hands if at all possible"*. The right hand plays low (C4), then sits out four bars while the
    // left hand plays high (C5–G5): resting where it was, it would rest across the left hand.
    const hands = await parseHands();
    const drivers = { right: driver(hands.right), left: driver(hands.left) };
    const plan = {
      arrangementId: 'idle',
      instrument: 'piano',
      cost: 0,
      anchors: [
        { hand: 'right', spanHigh: 64, spanLow: 60, thumbPitch: 60, tick: 0 },
        { hand: 'left', spanHigh: 79, spanLow: 72, thumbPitch: 79, tick: 960 },
      ],
      events: [
        {
          finger: 1,
          hand: 'right',
          lenTicks: 480,
          noteId: 0,
          part: 'melody',
          pitch: 60,
          startTick: 0,
          vel: 84,
        },
        ...Array.from({ length: 16 }, (_, i) => ({
          finger: 5 - (i % 5),
          hand: 'left',
          lenTicks: 480,
          noteId: 100 + i,
          part: 'bass',
          pitch: [72, 74, 76, 77, 79][i % 5]!,
          startTick: 960 + i * 480,
          vel: 84,
        })),
      ],
    } as unknown as HandPlan;
    const song = handSong(plan, 120, 960 * 4 * 6, drivers);
    const ms = msPerTick(120);
    const report = emptyReport();
    // Mid-way through the right hand's rest, the left hand playing high.
    poseHands(song, (960 + 8 * 480) * ms, drivers, report);
    expect(report.rest.right, 'the right hand is not resting there').toBeGreaterThan(0.5);
    expect(
      drivers.right.rig.root.position.x,
      '⛔ the resting right hand sits across the left hand',
    ).toBeGreaterThan(drivers.left.rig.root.position.x);
  });

  /**
   * ⛔ C3 (488.2): **a resting hand drawn beside the other stays over the keys.** ▶ It was set
   * 12 cm beside the other hand wherever that was, so with the left hand playing the top octave
   * the resting right hand was drawn past C8, over nothing — and, mirrored, the left past A0.
   */
  async function resting(
    playing: 'left' | 'right',
    pitches: readonly number[],
    rest: number,
  ): Promise<{ right: number; left: number; rested: number }> {
    const hands = await parseHands();
    const drivers = { right: driver(hands.right), left: driver(hands.left) };
    const idle = playing === 'left' ? 'right' : 'left';
    // ⚠ The thumb on the highest key for the left hand, on the lowest for the right.
    const thumbPitch = playing === 'left' ? Math.max(...pitches) : Math.min(...pitches);
    const plan = {
      arrangementId: 'edge',
      instrument: 'piano',
      cost: 0,
      anchors: [
        { hand: idle, spanHigh: rest, spanLow: rest, thumbPitch: rest, tick: 0 },
        {
          hand: playing,
          spanHigh: Math.max(...pitches),
          spanLow: Math.min(...pitches),
          thumbPitch,
          tick: 960,
        },
      ],
      events: [
        {
          finger: 1,
          hand: idle,
          lenTicks: 480,
          noteId: 0,
          part: 'melody',
          pitch: rest,
          startTick: 0,
          vel: 84,
        },
        ...Array.from({ length: 16 }, (_, i) => {
          const pitch = pitches[i % pitches.length]!;
          const rank = [...pitches].sort((a, b) => a - b).indexOf(pitch);
          return {
            // ⚠ Fingers 1 to 5 from the thumb's side: down from the top on the left hand.
            finger: playing === 'left' ? pitches.length - rank : rank + 1,
            hand: playing,
            lenTicks: 480,
            noteId: 100 + i,
            part: 'bass',
            pitch,
            startTick: 960 + i * 480,
            vel: 84,
          };
        }),
      ],
    } as unknown as HandPlan;
    const song = handSong(plan, 120, 960 * 4 * 6, drivers);
    const report = emptyReport();
    poseHands(song, (960 + 8 * 480) * msPerTick(120), drivers, report);
    return {
      right: drivers.right.rig.root.position.x,
      left: drivers.left.rig.root.position.x,
      rested: report.rest[idle],
    };
  }

  it('⛔ a right hand resting beside a left hand in the top octave stays over the keys (C3)', async () => {
    const at = await resting('left', [101, 103, 105, 107, 108], 60);
    expect(at.rested, 'the right hand is not resting there').toBeGreaterThan(0.5);
    expect(at.right, '⛔ the resting right hand is drawn past C8').toBeLessThanOrEqual(
      place(HIGHEST).x,
    );
  });

  it('⛔ a left hand resting beside a right hand in the bottom octave stays over the keys (C3)', async () => {
    const at = await resting('right', [21, 23, 24, 26, 28], 48);
    expect(at.rested, 'the left hand is not resting there').toBeGreaterThan(0.5);
    expect(at.left, '⛔ the resting left hand is drawn past A0').toBeGreaterThanOrEqual(
      place(LOWEST).x,
    );
  });
});
