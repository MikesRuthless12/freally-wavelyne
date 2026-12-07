/**
 * The kit in motion (PRD FR-150; roadmap TASK-205): at every hit's moment its stick's contact
 * (or the beater's felt) is on its zone, within a centimetre; between hits no stick's tip passes
 * through a head or a cymbal; and the stage's hits are the part's hits — none added, none lost.
 * Over the generator's own loops (planned as the mock plans them), a groove that strikes every
 * piece and technique, brushes, a double kick and a left-handed drummer.
 */

import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import GENERATIONS from '../../score/test/ipc-generations.json';
import { mockKitPlan } from '../../score/test/ipc-mock-kit';
import type { Arrangement, KitEvent, KitPlan, PlayedNote } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import { CYMBALS, DRUMS, ZONES, faceNormal, toStage, zoneOf, type ZoneId } from './layout';
import { beaterFace, hatsOpen, kickPress } from './motion';
import {
  REST_LIFT,
  handOf,
  kitSong,
  lastStroke,
  stickOf,
  stickPose,
  zoneAt,
  type KitSong,
} from './pose';

const generated = (i: number) =>
  (GENERATIONS.records[i] as unknown as { playable: { arrangement: Arrangement } }).playable
    .arrangement;

/** A loop of `notes` ([tick, General MIDI note, velocity]) on the drums alone. */
function drumsOnly(notes: [number, number, number][], bpm = 100): Arrangement {
  const a = structuredClone(generated(2));
  const played: PlayedNote[] = notes.map(([startTick, pitch, vel], id) => ({
    id,
    startTick,
    lenTicks: 120,
    pitch,
    vel,
    slideTo: null,
    slideMs: null,
  }));
  played.sort((p, q) => p.startTick - q.startTick || p.pitch - q.pitch);
  return {
    ...a,
    bpm,
    parts: [],
    lyrics: [],
    drums: { ...a.drums!, notes: played, muted: false, solo: false, played: false, swing: 0 },
  };
}

/** Every piece and technique: a groove, open hats and a chick, a rimshot and a cross-stick, the ride and its bell, a crash and the cowbell, a fill round the toms into the crash, the splash and the china. */
function everything(): Arrangement {
  const n: [number, number, number][] = [];
  const bar = 3840;
  // Bar 1: hats in eighths, the kick on 1 and 3, the backbeat accented, ghost notes.
  for (let t = 0; t < bar; t += 480) n.push([t, 42, 90]);
  n.push(
    [0, 36, 100],
    [1920, 36, 80],
    [960, 38, 118],
    [2880, 38, 118],
    [1680, 38, 35],
    [3600, 38, 35],
  );
  // Bar 2: a rimshot, a cross-stick, the hats opened on the last eighth.
  for (let t = bar; t < 2 * bar - 480; t += 480) n.push([t, 42, 90]);
  n.push([2 * bar - 480, 46, 100], [bar, 36, 95], [bar + 960, 40, 120], [bar + 2880, 37, 90]);
  // Bar 3: the crash on 1, the ride and its bell, the cowbell, a chick closing the hats.
  n.push([2 * bar, 57, 120], [2 * bar, 36, 120]);
  for (let t = 2 * bar + 480; t < 3 * bar; t += 480) n.push([t, t % 960 === 0 ? 53 : 51, 85]);
  n.push([2 * bar + 1440, 56, 100], [2 * bar + 2400, 56, 100], [2 * bar + 1920, 44, 70]);
  n.push([2 * bar + 960, 38, 100], [2 * bar + 2880, 38, 100]);
  // Bar 4: a fill round the toms in sixteenths, into the crash, the splash and the china.
  const toms = [50, 48, 45, 41];
  for (let k = 0; k < 12; k++) n.push([3 * bar + k * 240, toms[Math.floor(k / 3)]!, 100]);
  n.push([3 * bar, 36, 100], [3 * bar + 2880, 49, 120], [3 * bar + 2880, 36, 120]);
  n.push([3 * bar + 3360, 55, 110], [3 * bar + 3600, 52, 110]);
  return drumsOnly(n);
}

const SONGS: [string, Arrangement][] = [
  ...GENERATIONS.records.map(
    (_, i) => [`generated loop ${i}`, generated(i)] as [string, Arrangement],
  ),
  ['every piece and technique', everything()],
];

const plan = (a: Arrangement, leftHanded = false) =>
  mockKitPlan(a, { leftHanded, openHanded: false });

const songOf = (a: Arrangement, p: KitPlan, leftHanded = false) =>
  kitSong(p, a.bpm, a.loopTicks, leftHanded);

const pose = stickPose();

/** Each stroke's moment, its hand on the right-handed kit, and its zone where it is then. */
function strokes(song: KitSong, p: KitPlan, a: Arrangement, leftHanded = false) {
  const ms = msPerTick(a.bpm);
  return p.events.flatMap((e) => {
    const hand = handOf(e.limb, leftHanded);
    const zone = zoneOf(e);
    if (!hand || !zone) return [];
    const at = e.startTick * ms;
    return [
      {
        e,
        hand,
        zone,
        at,
        where: zoneAt(zone, hatsOpen(song.motion, at), new THREE.Vector3()),
      },
    ];
  });
}

describe('the kit in motion (PRD FR-150)', () => {
  it.each(SONGS)('lands each stick on its zone at its hit, within a centimetre: %s', (_, a) => {
    for (const leftHanded of [false, true]) {
      const p = plan(a, leftHanded);
      const song = songOf(a, p, leftHanded);
      const hits = strokes(song, p, a, leftHanded);
      expect(hits.length).toBeGreaterThan(0);
      for (const { e, hand, at, where } of hits) {
        stickOf(song, hand, at, pose);
        expect(pose.contact.distanceTo(where), `${e.piece} at ${e.startTick}`).toBeLessThan(0.01);
        expect(lastStroke(song, hand, at)?.piece).toBe(e.piece);
      }
    }
  });

  it.each(SONGS)(
    'strikes the kick with the beater at each kick, within a centimetre: %s',
    (_, a) => {
      const p = plan(a);
      const song = songOf(a, p);
      const kick = toStage(ZONES.kick);
      const ms = msPerTick(a.bpm);
      const kicks = p.events.filter((e) => e.piece === 'kick');
      for (const e of kicks) {
        const face = beaterFace(kickPress(song.motion, e.startTick * ms), new THREE.Vector3());
        expect(face.distanceTo(kick)).toBeLessThan(0.01);
      }
    },
  );

  it.each(SONGS)('never passes a stick’s tip through a head or a cymbal: %s', (_, a) => {
    const p = plan(a);
    const song = songOf(a, p);
    for (const hand of ['right', 'left'] as const) {
      const before = new THREE.Vector3();
      const tip = new THREE.Vector3();
      stickOf(song, hand, -1, pose);
      before.copy(pose.tip);
      for (let t = 0; t <= song.motion.loopMs; t += 1) {
        stickOf(song, hand, t, pose);
        tip.copy(pose.tip);
        const through = crossed(before, tip, hatsOpen(song.motion, t));
        expect(through, `${hand} at ${t.toFixed(0)} ms`).toBeNull();
        before.copy(tip);
      }
    }
  });

  it.each(SONGS)('strikes on stage the part’s hits, none added, none lost: %s', (_, a) => {
    const p = plan(a);
    // Every note of the part is a stroke, a stroke's layer, or said to be off the kit.
    const ids = a.drums!.notes.map((n) => n.id).sort((x, y) => x - y);
    const told = [
      ...p.events.flatMap((e) => [e.noteId, ...e.layered]),
      ...p.notOnKit,
      ...p.unplayable,
    ].sort((x, y) => x - y);
    expect(told).toEqual(ids);
    // The stage's contacts — each stick on a zone, the beater on the head — are the plan's.
    const song = songOf(a, p);
    const ms = msPerTick(a.bpm);
    for (const hand of ['right', 'left'] as const) {
      const planned = p.events
        .filter((e) => handOf(e.limb, false) === hand && zoneOf(e))
        .map((e) => e.startTick * ms);
      expectTimes(contacts(song, hand), planned, hand);
    }
    const kicks = p.events.filter((e) => e.piece === 'kick').map((e) => e.startTick * ms);
    expectTimes(beats(song), kicks, 'the beater');
  });

  it('rests the sticks low over the hats and the snare with nothing to play', () => {
    const song = kitSong(null, 120, 0);
    for (const [hand, zone] of [
      ['right', 'hihat_bow'],
      ['left', 'snare'],
    ] as const) {
      stickOf(song, hand, 0, pose);
      const at = zoneAt(zone, 0, new THREE.Vector3());
      // Its tip a little over the piece (the wrist's turn draws it back a little).
      expect(pose.contact.y - at.y).toBeCloseTo(REST_LIFT, 6);
      expect(Math.hypot(pose.contact.x - at.x, pose.contact.z - at.z)).toBeLessThan(0.04);
    }
  });

  it('falls from each stroke’s height: a ghost note low, an accent high', () => {
    // The planner's heights (a ghost note 3 cm, an accent 30) on two left-hand snare strokes.
    const a = everything();
    const ghost = { ...event(1680, 'snare', 'leftHand', 'normal', 40, 1), heightCm: 3 };
    const accent = { ...event(2880, 'snare', 'leftHand', 'normal', 120, 2), heightCm: 30 };
    const p: KitPlan = {
      ...emptyPlan(),
      events: [
        { ...ghost, level: 'ghost', stroke: 'tap' },
        { ...accent, level: 'accent' },
      ],
    };
    const song = songOf(a, p);
    const ms = msPerTick(a.bpm);
    // The ghost note at 1680 and the accent at 2880: how high the contact stands a moment
    // before each (the fall's start).
    const at = (tick: number, before: number) => {
      stickOf(song, 'left', tick * ms - before, pose);
      return pose.contact.y - toStage(ZONES.snare).y;
    };
    expect(at(1680, 60)).toBeLessThan(0.035);
    expect(at(2880, 140)).toBeGreaterThan(0.12);
  });

  it('sweeps a brush round the snare in time, and taps with the other', () => {
    const ms = msPerTick(100);
    const beat = 960;
    const events: KitEvent[] = [];
    for (let b = 0; b < 8; b++) {
      events.push(event(b * beat, 'snare', 'leftHand', 'brushSweep', 60, b));
      events.push(event(b * beat, 'ride', 'rightHand', 'brushTap', 70, 100 + b));
    }
    const p: KitPlan = { ...emptyPlan(), implement: 'brushes', events };
    const song = kitSong(p, 100, 8 * beat);
    const centre = toStage(ZONES.snare);
    let away = 0;
    for (let t = 0; t < 8 * beat * ms; t += 5) {
      stickOf(song, 'left', t, pose);
      // On the head the whole time, its circle reaching out from the centre.
      expect(Math.abs(pose.contact.y - centre.y)).toBeLessThan(0.012);
      away = Math.max(away, pose.contact.distanceTo(centre));
    }
    expect(away).toBeGreaterThan(0.06);
    for (let b = 0; b < 8; b++) {
      stickOf(song, 'left', b * beat * ms, pose);
      expect(pose.contact.distanceTo(centre)).toBeLessThan(0.001);
    }
  });

  it('is the same moment however it was reached', () => {
    const a = everything();
    const song = songOf(a, plan(a));
    const times = Array.from(
      { length: 200 },
      (_, i) => (i * 7919) % Math.round(song.motion.loopMs),
    );
    const first = times.map((t) => stickOf(song, 'right', t, stickPose()).tip.toArray());
    const again = [...times]
      .reverse()
      .map((t) => stickOf(song, 'right', t, stickPose()).tip.toArray());
    expect(again.reverse()).toEqual(first);
    // A pass later is the same pass.
    const later = times.map((t) =>
      stickOf(song, 'right', t + song.motion.loopMs, stickPose()).tip.toArray(),
    );
    later.forEach((tip, i) => tip.forEach((v, k) => expect(v).toBeCloseTo(first[i]![k]!, 9)));
  });
});

// ── Helpers ──────────────────────────────────────────────────────────────────

function emptyPlan(): KitPlan {
  return {
    events: [],
    hats: [],
    implement: 'sticks',
    doublePedal: false,
    notOnKit: [],
    unplayable: [],
  };
}

function event(
  tick: number,
  piece: KitEvent['piece'],
  limb: KitEvent['limb'],
  technique: KitEvent['technique'],
  vel: number,
  noteId: number,
): KitEvent {
  return {
    noteId,
    startTick: tick,
    pitch: 38,
    vel,
    piece,
    limb,
    stroke: 'full',
    technique,
    level: 'normal',
    heightCm: 15,
    layered: [],
  };
}

/** A disc a tip must not pass through: a head, or a cymbal's face through where it is struck. */
interface Disc {
  centre: THREE.Vector3;
  normal: THREE.Vector3;
  radius: number;
  hats?: boolean;
}

const DISCS: Disc[] = [
  ...(['snare', 'tom_1', 'tom_2', 'tom_3', 'tom_4'] as const).map((id) => ({
    centre: toStage(DRUMS[id].centre),
    normal: toStage(faceNormal(DRUMS[id])).normalize(),
    radius: DRUMS[id].diameter / 2,
  })),
  ...(
    [
      ['hihat_top', 'hihat_edge'],
      ['crash_left', 'crash_left'],
      ['crash_right', 'crash_right'],
      ['ride', 'ride_bow'],
      ['splash', 'splash'],
      ['china', 'china'],
    ] as const
  ).map(([id, zone]) => {
    // The cymbal tilted as it is set, its face through where it is struck.
    const c = CYMBALS[id];
    const normal = toStage(faceNormal(c)).normalize();
    const pivot = toStage(c.pivot);
    const at = toStage(ZONES[zone as ZoneId]);
    const centre = pivot.clone().addScaledVector(normal, at.clone().sub(pivot).dot(normal));
    return { centre, normal, radius: c.diameter / 2, hats: id === 'hihat_top' };
  }),
];

/** The disc a tip moving from `a` to `b` passes through (more than a millimetre each side), if any. */
function crossed(a: THREE.Vector3, b: THREE.Vector3, open: number): string | null {
  const lift = new THREE.Vector3(
    0,
    zoneAt('hihat_edge', open, new THREE.Vector3()).y - toStage(ZONES.hihat_edge).y,
    0,
  );
  for (const disc of DISCS) {
    const centre = disc.hats ? disc.centre.clone().add(lift) : disc.centre;
    const da = a.clone().sub(centre).dot(disc.normal);
    const db = b.clone().sub(centre).dot(disc.normal);
    if (!((da > 0.001 && db < -0.001) || (da < -0.001 && db > 0.001))) continue;
    const at = a.clone().lerp(b, da / (da - db));
    if (at.distanceTo(centre) < disc.radius)
      return disc.centre
        .toArray()
        .map((v) => v.toFixed(2))
        .join(',');
  }
  return null;
}

/**
 * When `hand`'s contact meets a zone over the loop (ms), sampled finely: each stretch it comes
 * within 3 mm of one (a falling stick covers 2 mm between samples), at its nearest.
 */
function contacts(song: KitSong, hand: 'right' | 'left'): number[] {
  const zones = (Object.keys(ZONES) as ZoneId[]).filter((z) => z !== 'kick');
  const where = new THREE.Vector3();
  return touches(song.motion.loopMs, (t) => {
    stickOf(song, hand, t, pose);
    const open = hatsOpen(song.motion, t);
    return Math.min(...zones.map((z) => pose.contact.distanceTo(zoneAt(z, open, where))));
  });
}

/** When the beater's felt meets the kick's head over the loop (ms). */
function beats(song: KitSong): number[] {
  const head = toStage(ZONES.kick);
  const face = new THREE.Vector3();
  return touches(song.motion.loopMs, (t) =>
    beaterFace(kickPress(song.motion, t), face).distanceTo(head),
  );
}

/**
 * Each stretch of the loop where `distance` (m) comes within 3 mm, at its nearest (ms) — but not
 * the next pass's first, met just before the loop comes round.
 */
function touches(loopMs: number, distance: (t: number) => number): number[] {
  const out: number[] = [];
  let near: { t: number; d: number } | null = null;
  for (let t = 0; t < loopMs; t += 0.25) {
    const d = distance(t);
    if (d < 0.003) {
      if (!near || d < near.d) near = { t, d };
    } else if (near) {
      out.push(near.t);
      near = null;
    }
  }
  if (near && near.t < loopMs - 1) out.push(near.t);
  return out;
}

/** The stage's contacts are the plan's hits: as many, each within a millisecond of its own. */
function expectTimes(stage: number[], planned: number[], who: string): void {
  const added = stage.filter((t) => !planned.some((p) => Math.abs(p - t) < 1));
  const lost = planned.filter((p) => !stage.some((t) => Math.abs(p - t) < 1));
  expect({ added, lost }, who).toEqual({ added: [], lost: [] });
  expect(stage.length, `${who}: ${stage.length} on stage, ${planned.length} planned`).toBe(
    planned.length,
  );
  stage.forEach((t, i) =>
    expect(Math.abs(t - planned[i]!), `${who} at ${planned[i]}`).toBeLessThan(1),
  );
}
