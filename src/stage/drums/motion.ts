/**
 * The kit's own motion (PRD FR-150; roadmap TASK-205): what the plan's hits do to the kit — a
 * head dipping under its stroke, a cymbal wobbling and swinging on its stand and settling, the
 * hi-hat's top cymbal riding its pedal, the kick's footboard and beater, and the drummer's feet
 * on the pedals, heel down or heel up (owner instruction 116: feet in plain shoes, ending at the
 * ankle).
 *
 * ⛔ **Time drives the stage**: each is a pure function of the song's moment (ms on its clock)
 * and the plan — the same however the moment was reached.
 *
 * Frames: the stage's (three's, `layout.ts`'s `toStage`), a right-handed kit; the layer mirrors
 * the whole kit for a left-handed drummer. Angles in degrees where `layout.ts` gives them so.
 */

import * as THREE from 'three';

import type { KitPiece, KitPlan } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import { lastAtOrBefore } from '../noteIndex';
import {
  CYMBALS,
  FEET,
  HIHAT,
  HIHAT_PEDAL,
  KICK_BEATER,
  KICK_PEDAL,
  ZONES,
  faceNormal,
  toStage,
  zoneOf,
  type DrumId,
  type ZoneId,
} from './layout';

const DEG = Math.PI / 180;

/** A hit as the kit reads it: when it lands (ms on the song's clock) and how hard. */
export interface KitHit {
  at: number;
  vel: number;
}

/** A kick: its hit, and whether the heel is up for it. */
interface Kick extends KitHit {
  heelUp: boolean;
}

/** A cymbal's hit, and how far out from the bell it was struck (0 the bell … 1 the edge). */
interface CymbalHit extends KitHit {
  arm: number;
}

/** The cymbals that wobble when struck: the hats' top one, the ride, the crashes, the china, the splash. */
export const SWINGING = [
  'hihat_top',
  'ride',
  'crash_left',
  'crash_right',
  'splash',
  'china',
] as const;
export type SwingingId = (typeof SWINGING)[number];

/** How each cymbal swings: its largest swing (degrees, at velocity 127), its settling (ms), its rate (Hz). */
const SWING: Record<SwingingId, { amp: number; tau: number; hz: number }> = {
  // A crash settles over about a second and a half; the ride, heavier, sways less.
  crash_left: { amp: 3.5, tau: 500, hz: 2.2 },
  crash_right: { amp: 3.2, tau: 520, hz: 2.0 },
  china: { amp: 3, tau: 450, hz: 2.1 },
  splash: { amp: 4, tau: 300, hz: 3.1 },
  ride: { amp: 1.1, tau: 600, hz: 1.7 },
  // The top hat, held by its clutch: a little when open, hardly at all closed (below).
  hihat_top: { amp: 1.2, tau: 220, hz: 4 },
};
/** A closed hat's share of the open hats' swing. */
const CLOSED_HAT = 0.25;
/** The second axis's share of the first, and its rate's (the wobble precesses). */
const CROSS_SHARE = 0.45;
const CROSS_RATE = 0.83;
/** Beyond this many settling times a swing is over. */
const SWING_SPAN = 5;

/** A head's dip at velocity 127 (m), its peak's time after the hit (ms); gone by ~60 ms. */
const HEAD_DIP = 0.003;
const KICK_DIP = 0.004;
const DIP_MS = 10;

/** A kick's fall onto the head and its rebound (ms), quicker for a louder kick. */
const KICK_DOWN = { slow: 120, fast: 70 };
const KICK_UP = 130;
/** How far the heel lifts for a heel-up kick (degrees about the ball), and how long it takes. */
const HEEL_UP = 22;
const HEEL_MS = 140;
/** After this many beats with no kick the heel comes down. */
const HEEL_REST_BEATS = 2;

/** The plan's motion for the kit, timed: built once per plan. */
export interface KitMotion {
  loopMs: number;
  beatMs: number;
  kicks: Kick[];
  /** The hi-hat pedal's moves (ms; 0 closed … 1 open). */
  hats: { at: number; open: number }[];
  heads: Record<DrumId, KitHit[]>;
  cymbals: Record<SwingingId, CymbalHit[]>;
}

/** The drum whose batter head a piece's stroke lands on (the cross-stick lands on the rim). */
const HEAD_OF: Partial<Record<KitPiece, DrumId>> = {
  kick: 'kick',
  snare: 'snare',
  rimshot: 'snare',
  tom1: 'tom_1',
  tom2: 'tom_2',
  tom3: 'tom_3',
  tom4: 'tom_4',
};

/** The cymbal a stroke on each zone swings (`zoneOf` says where a stroke lands). */
const SWUNG: Partial<Record<ZoneId, SwingingId>> = {
  hihat_bow: 'hihat_top',
  hihat_edge: 'hihat_top',
  ride_bow: 'ride',
  ride_bell: 'ride',
  crash_left: 'crash_left',
  crash_right: 'crash_right',
  splash: 'splash',
  china: 'china',
};

/** How far out from its bell a zone is, as a share of the cymbal's radius. */
function armOf(id: SwingingId, zone: ZoneId): number {
  const c = CYMBALS[id];
  const [x, y] = ZONES[zone];
  return Math.min(1, Math.hypot(x - c.pivot[0], y - c.pivot[1]) / (c.diameter / 2));
}

/** The kit's motion for `plan` (none: the kit at rest) at `bpm`, in a loop `loopTicks` long. */
export function kitMotion(plan: KitPlan | null, bpm: number, loopTicks: number): KitMotion {
  const ms = msPerTick(bpm);
  const heads = { kick: [], snare: [], tom_1: [], tom_2: [], tom_3: [], tom_4: [] } as Record<
    DrumId,
    KitHit[]
  >;
  const cymbals = Object.fromEntries(SWINGING.map((id) => [id, []])) as unknown as Record<
    SwingingId,
    CymbalHit[]
  >;
  const kicks: Kick[] = [];
  for (const e of plan?.events ?? []) {
    const at = e.startTick * ms;
    const head = HEAD_OF[e.piece];
    if (head) heads[head].push({ at, vel: e.vel });
    // The kick's one pedal plays every kick, the right foot's and a double pedal's left's.
    if (e.piece === 'kick') kicks.push({ at, vel: e.vel, heelUp: e.technique === 'heelUp' });
    const zone = zoneOf(e);
    const id = zone && SWUNG[zone];
    if (id) {
      const closed = e.piece === 'hatClosed';
      cymbals[id].push({ at, vel: e.vel * (closed ? CLOSED_HAT : 1), arm: armOf(id, zone) });
    }
  }
  const byTime = (a: KitHit, b: KitHit) => a.at - b.at;
  for (const list of Object.values(heads)) list.sort(byTime);
  for (const list of Object.values(cymbals)) list.sort(byTime);
  kicks.sort(byTime);
  return {
    loopMs: loopTicks * ms,
    beatMs: 60_000 / Math.max(bpm, 1),
    kicks,
    hats: (plan?.hats ?? []).map((h) => ({ at: h.tick * ms, open: h.open })),
    heads,
    cymbals,
  };
}

/**
 * The loop's moment for `t` (ms on the song's clock); a moment within it as it is, to the bit.
 *
 * ⚠ A function of the moment it is given, never a clock: `one-clock.test.mjs` names it as such.
 * (Written with a body in Wavelyne so that gate can say where it starts and ends; Handscore's
 * was the same expression as an arrow.)
 */
export function inLoop(t: number, loopMs: number): number {
  return loopMs <= 0 || (t >= 0 && t < loopMs) ? t : ((t % loopMs) + loopMs) % loopMs;
}

/**
 * The hits of `list` that may still move something at `t`: each at its own time and, in a loop,
 * the passes before — newest first, while `t` is within `span` ms of it.
 */
function recent<T extends KitHit>(
  list: readonly T[],
  t: number,
  loopMs: number,
  span: number,
  visit: (hit: T, since: number) => void,
): void {
  if (list.length === 0) return;
  for (let pass = 0; pass < 4; pass++) {
    const shift = pass * loopMs;
    if (pass > 0 && loopMs <= 0) return;
    let i = lastAtOrBefore(list, t + shift, (h) => h.at);
    if (pass > 0 && i < 0) return;
    for (; i >= 0; i--) {
      const since = t + shift - list[i]!.at;
      if (since > span) return;
      visit(list[i]!, since);
    }
  }
}

/** How far drum `drum`'s head is dipped at `t` (m): a quick dip under each stroke, gone by ~60 ms. */
export function headDip(m: KitMotion, drum: DrumId, t: number): number {
  const most = drum === 'kick' ? KICK_DIP : HEAD_DIP;
  let dip = 0;
  recent(m.heads[drum], t, m.loopMs, DIP_MS * 8, (hit, since) => {
    const s = since / DIP_MS;
    dip += most * (hit.vel / 127) * s * Math.exp(1 - s);
  });
  return Math.min(dip, most * 1.5);
}

/**
 * Cymbal `id`'s swing at `t` (radians), into `out`: [about the axis a stick's push at the near
 * edge turns it, about the axis across that] — a damped two-way wobble, larger for a harder hit
 * and further from the bell, starting from rest at each hit. Reduce motion: none.
 */
export function swing(
  m: KitMotion,
  id: SwingingId,
  t: number,
  reduced: boolean,
  out: [number, number],
): [number, number] {
  out[0] = 0;
  out[1] = 0;
  if (reduced) return out;
  const { amp, tau, hz } = SWING[id];
  const w = 2 * Math.PI * hz;
  recent(m.cymbals[id], t, m.loopMs, tau * SWING_SPAN, (hit, since) => {
    const a = amp * DEG * (hit.vel / 127) * (0.35 + 0.65 * hit.arm) * Math.exp(-since / tau);
    const s = since / 1000;
    out[0] += a * Math.sin(w * s);
    out[1] += a * CROSS_SHARE * Math.sin(w * CROSS_RATE * s);
  });
  return out;
}

/** The hi-hat pedal at `t`: 0 closed … 1 open, in a straight line between the plan's moves. */
export function hatsOpen(m: KitMotion, t: number): number {
  const moves = m.hats;
  if (moves.length === 0) return 0;
  const i = lastAtOrBefore(moves, t, (h) => h.at);
  if (i < 0) return moves[0]!.open;
  if (i === moves.length - 1) return moves[i]!.open;
  const a = moves[i]!;
  const b = moves[i + 1]!;
  const span = b.at - a.at;
  return span > 0 ? a.open + ((b.open - a.open) * (t - a.at)) / span : b.open;
}

/** The hi-hat's top cymbal's bell top at `open` (0–1): its height on the stage (m). */
export const hatsHeight = (open: number) => HIHAT.closed + (HIHAT.open - HIHAT.closed) * open;
/** The hats' footboard at `open`: degrees up from level. */
export const hatsBoard = (open: number) =>
  HIHAT_PEDAL.closed + (HIHAT_PEDAL.open - HIHAT_PEDAL.closed) * open;

/**
 * The hit of `list` last at or before `t` and the next, by index (−1: none), with their times —
 * across the loop's seam: before the first, the last a pass earlier; after the last, the first
 * a pass later.
 */
function around(
  list: readonly KitHit[],
  t: number,
  loopMs: number,
): { prev: number; prevAt: number; next: number; nextAt: number } {
  const n = list.length;
  const lo = lastAtOrBefore(list, t, (h) => h.at);
  let prev = lo;
  let prevAt = lo >= 0 ? list[lo]!.at : -Infinity;
  if (lo < 0 && loopMs > 0 && n > 0) {
    prev = n - 1;
    prevAt = list[n - 1]!.at - loopMs;
  }
  let next = lo + 1 < n ? lo + 1 : -1;
  let nextAt = next >= 0 ? list[next]!.at : Infinity;
  if (next < 0 && loopMs > 0 && n > 0) {
    next = 0;
    nextAt = list[0]!.at + loopMs;
  }
  return { prev, prevAt, next, nextAt };
}

/** Kick `i`'s fall and rebound (ms), fitted between its neighbours. */
function kickPhases(m: KitMotion, i: number): { down: number; up: number } {
  const kicks = m.kicks;
  const k = kicks[i]!;
  const n = kicks.length;
  const loop = m.loopMs > 0 ? m.loopMs : Infinity;
  const prev = i > 0 ? kicks[i - 1]!.at : kicks[n - 1]!.at - loop;
  const next = i < n - 1 ? kicks[i + 1]!.at : kicks[0]!.at + loop;
  const loud = Math.min(1, Math.max(0, k.vel / 127));
  const down = KICK_DOWN.slow + (KICK_DOWN.fast - KICK_DOWN.slow) * loud;
  // A run of quick kicks: each fall and rebound share the time between them.
  return {
    down: Math.min(down, 0.55 * (k.at - prev)),
    up: Math.min(KICK_UP, 0.45 * (next - k.at)),
  };
}

/** The kick pedal at `t`: 0 at rest … 1 pressed, the beater on the head exactly at each kick. */
export function kickPress(m: KitMotion, t: number): number {
  if (m.kicks.length === 0) return 0;
  const { prev, prevAt, next, nextAt } = around(m.kicks, t, m.loopMs);
  let press = 0;
  if (prev >= 0) {
    const since = t - prevAt;
    const { up } = kickPhases(m, prev);
    if (since >= 0 && since < up) press = (1 - since / up) ** 2;
  }
  if (next >= 0) {
    const until = nextAt - t;
    const { down } = kickPhases(m, next);
    if (until >= 0 && until <= down) press = Math.max(press, (1 - until / down) ** 2);
  }
  return press;
}

/** The kick's footboard at `press` (0–1): degrees up from level. */
export const kickBoard = (press: number) =>
  KICK_PEDAL.rest + (KICK_PEDAL.pressed - KICK_PEDAL.rest) * press;
/** The beater at `press`: degrees from upright, + leaning back toward the drummer. */
export const beaterAngle = (press: number) =>
  KICK_BEATER.rest + (KICK_BEATER.contact - KICK_BEATER.rest) * press;

/** The beater's axle on the stage. */
const AXLE = toStage(KICK_BEATER.axle);

/**
 * Where the beater's felt face is at `press` (0–1), into `out` (stage coordinates): on the kick's
 * head (`ZONES.kick`) at a full press.
 */
export function beaterFace(press: number, out: THREE.Vector3): THREE.Vector3 {
  const a = beaterAngle(press) * DEG;
  // The shaft up its local +y to the felt's centre, the felt's face toward the head (−z).
  const y = KICK_BEATER.length;
  const z = -KICK_BEATER.felt;
  return out.set(
    AXLE.x,
    AXLE.y + y * Math.cos(a) - z * Math.sin(a),
    AXLE.z + y * Math.sin(a) + z * Math.cos(a),
  );
}

/**
 * How far the kick foot's heel is lifted at `t` (degrees about the ball): each kick's own way
 * (heel up or down), reached in the moment before it, and down again after a rest.
 */
export function heelLift(m: KitMotion, t: number): number {
  const kicks = m.kicks;
  if (kicks.length === 0) return 0;
  const { prev, prevAt, next, nextAt } = around(kicks, t, m.loopMs);
  const up = (i: number) => (i >= 0 && kicks[i]!.heelUp ? HEEL_UP : 0);
  // Lifted (or not) for the kick before, and down after a rest …
  let from = up(prev);
  const restAfter = HEEL_REST_BEATS * m.beatMs;
  if (t - prevAt > restAfter)
    from *= 1 - THREE.MathUtils.smoothstep(t - prevAt - restAfter, 0, HEEL_MS);
  // … and ready for the next before its fall begins.
  if (next < 0) return from;
  const ready = nextAt - kickPhases(m, next).down - HEEL_MS;
  if (t < ready) return from;
  return from + (up(next) - from) * THREE.MathUtils.smoothstep(t - ready, 0, HEEL_MS);
}

// ── The feet on their pedals ─────────────────────────────────────────────────

const XA = new THREE.Vector3(1, 0, 0);
const turn = new THREE.Quaternion();
const lift = new THREE.Quaternion();
const offset = new THREE.Vector3();

/** Each foot's ankle and ball, and its pedal's hinge, on the stage. */
const FOOT = {
  right: {
    ankle: toStage(FEET.right.ankle),
    ball: toStage(FEET.right.ball),
    hinge: toStage(KICK_PEDAL.hinge),
  },
  left: {
    ankle: toStage(FEET.left.ankle),
    ball: toStage(FEET.left.ball),
    hinge: toStage(HIHAT_PEDAL.hinge),
  },
};

/**
 * A foot (its node at the ankle, as built: `rest`) on its footboard, turned `board` degrees from
 * where the board stood as built and its heel lifted `heel` degrees about the ball — into
 * `position` and `quaternion` (stage coordinates). Heel down, the foot turns with the board
 * about its hinge; heel up, the ball rides the board and the heel stands off it.
 */
export function footPose(
  side: 'right' | 'left',
  board: number,
  heel: number,
  rest: { position: THREE.Vector3; quaternion: THREE.Quaternion },
  position: THREE.Vector3,
  quaternion: THREE.Quaternion,
): void {
  const { ankle, ball, hinge } = FOOT[side];
  // The heel lifted about the ball: the ankle swings up and back round it.
  lift.setFromAxisAngle(XA, -heel * DEG);
  offset.subVectors(ankle, ball).applyQuaternion(lift);
  position.copy(ball).add(offset);
  quaternion.copy(lift).multiply(rest.quaternion);
  // The board's turn about its hinge carries the foot with it.
  turn.setFromAxisAngle(XA, board * DEG);
  position.sub(hinge).applyQuaternion(turn).add(hinge);
  quaternion.premultiply(turn);
}

/** The near edge's push-down axis and the axis across it, in cymbal `id`'s own frame. */
export function swingAxes(id: SwingingId, rest: THREE.Quaternion): [THREE.Vector3, THREE.Vector3] {
  const c = CYMBALS[id];
  // Every zone of a cymbal lies toward the drummer from its bell: the first is as good as any.
  const zone = ZONES[id === 'hihat_top' ? 'hihat_edge' : id === 'ride' ? 'ride_bow' : id];
  const arm = toStage(zone).sub(toStage(c.pivot));
  // A stick pushes the edge down: the torque's axis is the arm × down.
  const axis = arm.cross(new THREE.Vector3(0, -1, 0)).normalize();
  const inverse = rest.clone().invert();
  axis.applyQuaternion(inverse).normalize();
  const normal = toStage(faceNormal(c)).applyQuaternion(inverse).normalize();
  const across = new THREE.Vector3().crossVectors(normal, axis).normalize();
  return [axis, across];
}
