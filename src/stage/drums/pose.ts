/**
 * The drummer's sticks and hands (PRD FR-148, FR-150; roadmap TASK-205): where each stick and
 * the hand holding it are at a moment of the song, from the kit's plan — a pure function of the
 * moment, as at the keyboard and the pads.
 *
 * - **Each stroke's contact lands exactly on its zone at its hit** (`layout.ts`'s `ZONES`): the
 *   snare's centre; a rimshot's shaft on the near hoop with the tip on the head; a cross-stick
 *   laid across the head, its shaft on the hoop at two o'clock, the hand on the head; a tom off
 *   its centre; the hats' bow (closed) or edge (open), riding the top cymbal up as it opens; the
 *   ride's bow or bell; a crash's, the splash's and the china's near edge; the cowbell.
 * - **A stroke falls from its height** (the plan's `heightCm`: a ghost note ~3 cm, a normal
 *   stroke ~15, an accent 30 or more), accelerating into the head, and **rebounds to the height
 *   the hand's next stroke needs** — high before an accent, low before a tap — the stick turning
 *   at the fulcrum (the wrist), the hand lifting a share of it (the forearm's reach implied,
 *   never drawn).
 * - **Between pieces the tip travels in an arc that clears every head and cymbal**: the arc's
 *   height is found once per move, when the song is set, by sampling the move.
 * - **Brushes** (`plan.implement`): the left hand's sweeps trace a circle on the snare in time;
 *   every other stroke taps.
 * - **The hand follows its stick**: its wrist placed from the stick's fulcrum by a fixed grip —
 *   a matched grip, the thumb and the index finger pinching the fulcrum, the others wrapped
 *   loosely — ⛔ the hand ending at the wrist (owner instruction 116).
 * - **With nothing to play** the sticks rest low over the hats and the snare.
 *
 * Frames: the stage's (three's), a right-handed kit. For a left-handed drummer the plan's limbs
 * are already the mirror's (`core::sticking::kit`): each hand is posed as its mirror image's
 * would be on a right-handed kit, and mirrored on the way out (`mirrored`).
 */

import * as THREE from 'three';

import type { Implement, KitEvent, KitPiece, KitPlan } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import { smootherstep } from '../camera/focus';
import { closeOn, holdTool, type HandDriver } from '../hands/pose';
import { FINGERS, type Finger, type HandRig, type Side } from '../hands/rig';
import { lastAtOrBefore } from '../noteIndex';
import {
  BRUSH,
  CYMBALS,
  DRUMS,
  HIHAT,
  RODS,
  STICK,
  ZONES,
  faceNormal,
  toStage,
  zoneOf,
  type ZoneId,
} from './layout';
import { hatsHeight, hatsOpen, inLoop, kitMotion, type KitMotion } from './motion';

const DEG = Math.PI / 180;

/** Where each hand's reach comes from (the kit's x and y, m): the forearm's line, never drawn. */
const ELBOW: Record<Side, readonly [number, number]> = {
  right: [0.2, -0.12],
  left: [-0.2, -0.12],
};
/** A matched grip turns the stick this far toward the thumb from the forearm's line. */
const GRIP_TURN = 20 * DEG;
/** How steeply a stick meets each zone: degrees down from level toward its tip. */
const MEET: Record<ZoneId, number> = {
  snare: 12,
  snare_rim: 5,
  cross_stick: 0,
  tom_1: 14,
  tom_2: 14,
  tom_3: 10,
  tom_4: 10,
  hihat_bow: 9,
  hihat_edge: 6,
  ride_bow: 10,
  ride_bell: 14,
  crash_left: 6,
  crash_right: 6,
  splash: 8,
  china: 6,
  cowbell: 16,
  kick: 0,
};
/** The share of a stroke's height the hand lifts (the wrist turns the stick the rest), and the wrist's most. */
const HAND_SHARE = 0.35;
const WRIST_MOST = 50 * DEG;
/** A rimshot's tip lies on the head this far beyond the hoop its shaft strikes (m). */
const RIMSHOT_TIP = 0.075;
/** A cross-stick strikes the hoop this far from the fulcrum: its tip a little beyond (m). */
const CROSS_REACH = 0.2;
/** A cross-stick clicks from at most this high (m): the stick pivots on its butt, the palm on the head. */
const CROSS_HEIGHT = 0.03;
/** How high the sticks rest over their pieces with nothing to play (m). */
export const REST_LIFT = 0.05;
/** A stroke's height when the plan gives none (m), and the least a quick one keeps. */
const NORMAL_HEIGHT = 0.15;
const LOWEST = 0.012;
/** The most a stick can rise per ms between two strokes (m/ms): a quick run stays low. */
const RISE_RATE = 0.0016;
/** How far a travelling tip keeps above every head and cymbal (m), and an arc's least lift. */
const CLEAR = 0.025;
const ARCH_SHARE = 0.2;
const ARCH_LEAST = 0.06;
/** A move between pieces takes at least this long (ms) where the strokes leave room. */
const MOVE_LEAST = 70;
/** With more than this before its next stroke a hand rests between (ms, and beats). */
const IDLE_MS = 900;
const IDLE_BEATS = 2;
/** A brush sweep's circle on the snare (m): its radius. */
const SWEEP_RADIUS = 0.045;

/** What a hand holds: how far its tip (or a brush's wires' ends) is from the fulcrum, its thickness there. */
const IMPLEMENTS: Record<Implement, { tip: number; radius: number }> = {
  sticks: { tip: STICK.length - STICK.fulcrum, radius: STICK.diameter / 2 },
  brushes: { tip: BRUSH.length - BRUSH.fulcrum, radius: 0.003 },
  rods: { tip: RODS.length - RODS.fulcrum, radius: 0.01 },
};

const isHat = (zone: ZoneId) => zone === 'hihat_bow' || zone === 'hihat_edge';

/**
 * Where zone `zone` is at `open` of the hats (0 closed … 1 open), into `out`: a hat's zone rides
 * up with the top cymbal.
 */
export function zoneAt(zone: ZoneId, open: number, out: THREE.Vector3): THREE.Vector3 {
  out.copy(toStage(ZONES[zone]));
  if (isHat(zone)) out.y += hatsHeight(open) - HIHAT.closed;
  return out;
}

// ── Places ───────────────────────────────────────────────────────────────────

/**
 * Where a hand plays a stroke from: the contact point (stage), the stick's heading (the kit's
 * angle in its x–y plane, toward the tip), how steeply it meets the zone (down toward the tip),
 * how far the contact is from the fulcrum, and the share of a lift the hand takes.
 */
interface Place {
  x: number;
  y: number;
  z: number;
  heading: number;
  meet: number;
  reach: number;
  share: number;
}

/** The snare's head as a plane: its centre and normal (stage). */
const SNARE_CENTRE = toStage(DRUMS.snare.centre);
const SNARE_NORMAL = toStage(faceNormal(DRUMS.snare)).normalize();

/** The snare's head's height under (x, z) (stage). */
function snareTop(x: number, z: number): number {
  const n = SNARE_NORMAL;
  return SNARE_CENTRE.y - (n.x * (x - SNARE_CENTRE.x) + n.z * (z - SNARE_CENTRE.z)) / n.y;
}

/** Hand `hand`'s place for a stroke on `zone` at `open` of the hats, holding `implement`. */
function placeFor(zone: ZoneId, hand: Side, implement: Implement, open: number): Place {
  const at = zoneAt(zone, open, new THREE.Vector3());
  const { tip } = IMPLEMENTS[implement];
  if (zone === 'cross_stick') {
    // Laid across the head from its far side, through the centre to the hoop at two o'clock;
    // the butt rests on the head and the stick turns about it (the hand's share keeps it there).
    const heading = Math.atan2(-(at.z - SNARE_CENTRE.z), at.x - SNARE_CENTRE.x);
    const length = CROSS_REACH + STICK.fulcrum;
    const bx = at.x - length * Math.cos(heading);
    const bz = at.z + length * Math.sin(heading);
    const rise = at.y - snareTop(bx, bz);
    return {
      x: at.x,
      y: at.y,
      z: at.z,
      heading,
      meet: -Math.asin(Math.min(1, rise / length)),
      reach: CROSS_REACH,
      share: STICK.fulcrum / length,
    };
  }
  // From the forearm's line, turned toward the thumb.
  const [ex, ey] = ELBOW[hand];
  const kit = ZONES[zone];
  const line = Math.atan2(kit[1] - ey, kit[0] - ex);
  const heading = line + (hand === 'right' ? GRIP_TURN : -GRIP_TURN);
  return {
    x: at.x,
    y: at.y,
    z: at.z,
    heading,
    meet: MEET[zone] * DEG,
    // A rimshot strikes the hoop with the shaft, its tip on the head beyond.
    reach: zone === 'snare_rim' ? tip - RIMSHOT_TIP : tip,
    share: HAND_SHARE,
  };
}

/** The angle from `a` to `b` the short way round. */
function turnTo(a: number, b: number): number {
  let d = (b - a) % (2 * Math.PI);
  if (d > Math.PI) d -= 2 * Math.PI;
  if (d < -Math.PI) d += 2 * Math.PI;
  return d;
}

/** Between places `a` and `b`, `s` (0–1) of the way, into `out`. */
function between(a: Place, b: Place, s: number, out: Place): Place {
  out.x = a.x + (b.x - a.x) * s;
  out.y = a.y + (b.y - a.y) * s;
  out.z = a.z + (b.z - a.z) * s;
  out.heading = a.heading + turnTo(a.heading, b.heading) * s;
  out.meet = a.meet + (b.meet - a.meet) * s;
  out.reach = a.reach + (b.reach - a.reach) * s;
  out.share = a.share + (b.share - a.share) * s;
  return out;
}

const samePlace = (a: Place, b: Place) =>
  Math.abs(a.x - b.x) + Math.abs(a.y - b.y) + Math.abs(a.z - b.z) < 1e-6 &&
  Math.abs(turnTo(a.heading, b.heading)) < 1e-6 &&
  a.reach === b.reach;

// ── A stick at a place ───────────────────────────────────────────────────────

/** A stick's pose: its fulcrum (the hand's grip), its direction to the tip, its contact and tip. */
export interface StickPose {
  fulcrum: THREE.Vector3;
  dir: THREE.Vector3;
  /** The stroke's contact: where the implement meets its zone (on its surface). */
  contact: THREE.Vector3;
  tip: THREE.Vector3;
}

export const stickPose = (): StickPose => ({
  fulcrum: new THREE.Vector3(),
  dir: new THREE.Vector3(),
  contact: new THREE.Vector3(),
  tip: new THREE.Vector3(),
});

/**
 * The stick at place `p`, its contact lifted `lift` (m) off the zone, holding `implement`, into
 * `out`: the wrist turns it at the fulcrum (up to its most), the hand lifts the rest.
 */
function stickAt(p: Place, lift: number, implement: Implement, out: StickPose): StickPose {
  const { tip, radius } = IMPLEMENTS[implement];
  const sinMeet = Math.sin(p.meet);
  let theta = Math.asin(Math.min(1, Math.max(-1, sinMeet - ((1 - p.share) * lift) / p.reach)));
  if (p.meet - theta > WRIST_MOST) theta = p.meet - WRIST_MOST;
  const handLift = lift - p.reach * (sinMeet - Math.sin(theta));
  const hx = Math.cos(p.heading);
  const hz = -Math.sin(p.heading);
  // The implement's axis runs `radius` above its contact.
  const back = p.reach * Math.cos(p.meet);
  out.fulcrum.set(p.x - back * hx, p.y + radius + p.reach * sinMeet + handLift, p.z - back * hz);
  out.dir.set(Math.cos(theta) * hx, -Math.sin(theta), Math.cos(theta) * hz);
  out.contact.copy(out.dir).multiplyScalar(p.reach).add(out.fulcrum);
  out.contact.y -= radius;
  out.tip.copy(out.dir).multiplyScalar(tip).add(out.fulcrum);
  return out;
}

// ── What the tip must clear ──────────────────────────────────────────────────

/**
 * A head or a cymbal as a travelling tip sees it: its top's centre, its up, how far it reaches
 * (a head's hoop included), how far its edge stands below its centre (a cymbal's dome; above it,
 * a cymbal hung upside down), and the hoop's height over a head near its rim.
 */
interface Surface {
  centre: THREE.Vector3;
  up: THREE.Vector3;
  radius: number;
  dome: number;
  /** From this far out, the hoop (m), and how high it stands. */
  rimFrom: number;
  rim: number;
}

/** A hoop stands this far above its head (the model's), this far out past it. */
const HOOP = { rise: 0.0135, out: 0.02 };
/** Each cymbal's dome: its edge below its bell (the model's). */
const DOME = {
  hihat_top: 0.0276,
  crash_left: 0.0429,
  crash_right: 0.0429,
  ride: 0.0526,
  splash: 0.0237,
  china: 0.0372,
};

/** The pieces a tip passes over: the heads with their hoops, and the cymbals (the hats closed). */
const SURFACES: Surface[] = [
  ...(['snare', 'tom_1', 'tom_2', 'tom_3', 'tom_4'] as const).map((id) => ({
    centre: toStage(DRUMS[id].centre),
    up: toStage(faceNormal(DRUMS[id])).normalize(),
    radius: DRUMS[id].diameter / 2 + HOOP.out,
    dome: 0,
    rimFrom: DRUMS[id].diameter / 2 - 0.005,
    rim: HOOP.rise,
  })),
  ...(Object.keys(DOME) as (keyof typeof DOME)[]).map((id) => {
    const c = CYMBALS[id];
    const n = toStage(faceNormal(c)).normalize();
    const flip = c.flip ? -1 : 1;
    return {
      centre: toStage(c.pivot),
      up: n.multiplyScalar(flip),
      radius: c.diameter / 2,
      dome: DOME[id] * flip,
      rimFrom: Infinity,
      rim: 0,
    };
  }),
];

const q = new THREE.Vector3();

/** How far `p` is below where it should be to clear every head and cymbal it is over (m; ≤ 0 clear). */
function shortfall(p: THREE.Vector3): number {
  let worst = -Infinity;
  for (const s of SURFACES) {
    q.copy(p).sub(s.centre);
    const along = q.dot(s.up);
    const radial = Math.sqrt(Math.max(0, q.lengthSq() - along * along));
    if (radial > s.radius + CLEAR / 2) continue;
    const top = (radial >= s.rimFrom ? s.rim : 0) - s.dome * Math.min(1, radial / s.radius);
    worst = Math.max(worst, top + CLEAR - along);
  }
  return worst;
}

// ── A hand's timeline ────────────────────────────────────────────────────────

/** One stroke of a hand, timed. */
interface Stroke {
  at: number;
  place: Place;
  /** How high it falls from (m). */
  height: number;
  sweep: boolean;
  piece: KitPiece;
  zone: ZoneId;
  noteId: number;
}

type Kind = 'fall' | 'rebound' | 'move' | 'hold' | 'sweep';

/** A stretch of a hand's timeline: from one place and lift to another. */
interface Segment {
  from: number;
  to: number;
  kind: Kind;
  a: Place;
  b: Place;
  lift0: number;
  lift1: number;
  arch: number;
}

/** One hand's part of the song: its strokes (the loop's, and either side of it) and their timeline. */
export interface HandLine {
  strokes: Stroke[];
  segments: Segment[];
  rest: Place;
}

/** How long a stick takes to fall from, or rebound to, `height` (m): ms. */
const fallMs = (height: number) => 40 + 300 * height;
const riseMs = (height: number) => 45 + 300 * height;

/** The arc's lift a move from `a` to `b` needs for its tip to clear everything between. */
function archFor(a: Place, b: Place, lift0: number, lift1: number, implement: Implement): number {
  const dist = Math.hypot(b.x - a.x, b.y - a.y, b.z - a.z);
  let arch = Math.min(ARCH_LEAST, ARCH_SHARE * dist);
  const place: Place = { ...a };
  const pose = stickPose();
  for (let pass = 0; pass < 4; pass++) {
    let need = arch;
    for (let k = 1; k < 20; k++) {
      const u = k / 20;
      if (u < 0.12 || u > 0.88) continue;
      const s = smootherstep(u);
      const bump = Math.sin(Math.PI * u);
      between(a, b, s, place);
      stickAt(place, lift0 + (lift1 - lift0) * s + arch * bump, implement, pose);
      const short = shortfall(pose.tip);
      if (short > 0) need = Math.max(need, arch + short / bump);
    }
    if (need <= arch + 1e-4) return arch;
    arch = Math.min(0.6, need);
  }
  return arch;
}

/** The hand's line for its `strokes` (sorted), resting at `rest`, in a loop `loopMs` long. */
function line(
  strokes: Stroke[],
  rest: Place,
  loopMs: number,
  beatMs: number,
  implement: Implement,
): HandLine {
  // The loop's strokes, and a pass either side, so its seam is a gap like any other.
  const all =
    loopMs > 0 && strokes.length
      ? [-loopMs, 0, loopMs].flatMap((shift) => strokes.map((s) => ({ ...s, at: s.at + shift })))
      : strokes.slice();
  all.sort((p, r) => p.at - r.at);
  const segments: Segment[] = [];
  // Each move's arc, found once however many passes it is in: by its places and its lifts.
  const arcs = new Map<string, number>();
  const ids = new Map<Place, number>();
  const id = (p: Place) => {
    if (!ids.has(p)) ids.set(p, ids.size);
    return ids.get(p);
  };
  /** A stretch at one place, from one lift to another. */
  const stay = (kind: Kind, from: number, to: number, at: Place, lift0: number, lift1 = lift0) => {
    if (to > from) segments.push({ from, to, kind, a: at, b: at, lift0, lift1, arch: 0 });
  };
  /** A move from one place to another, its tip arcing clear of everything between. */
  const go = (from: number, to: number, a: Place, b: Place, lift0: number, lift1 = lift0) => {
    if (to <= from) return;
    const key = `${id(a)} ${id(b)} ${lift0} ${lift1}`;
    let arch = arcs.get(key);
    if (arch === undefined) arcs.set(key, (arch = archFor(a, b, lift0, lift1, implement)));
    segments.push({ from, to, kind: 'move', a, b, lift0, lift1, arch });
  };
  /** Up off `at` to the resting height, then over to rest in `moveMs`: when it is there. */
  const toRest = (from: number, at: Place, moveMs: number) => {
    const up = from + riseMs(REST_LIFT);
    stay('rebound', from, up, at, 0, REST_LIFT);
    go(up, up + moveMs, at, rest, REST_LIFT);
    return up + moveMs;
  };
  const idleMs = Math.max(IDLE_MS, IDLE_BEATS * beatMs);
  // Each stroke's height, kept low where it must be quick.
  const height = all.map((s, i) => {
    const before = i > 0 ? s.at - all[i - 1]!.at : Infinity;
    const after = i + 1 < all.length ? all[i + 1]!.at - s.at : Infinity;
    return Math.max(LOWEST, Math.min(s.height, RISE_RATE * Math.min(before, after)));
  });
  const goMs = 300;
  if (all.length) {
    // From rest onto the first stroke.
    const first = all[0]!;
    const down = fallMs(height[0]!);
    go(first.at - down - goMs, first.at - down, rest, first.place, REST_LIFT, height[0]);
    stay('fall', first.at - down, first.at, first.place, height[0]!, 0);
  }
  for (let i = 0; i < all.length; i++) {
    const a = all[i]!;
    const b = all[i + 1];
    if (!b) {
      // After the last, back to rest.
      const end = a.at + (a.sweep ? Math.min(beatMs * 0.75, 400) : 0);
      if (a.sweep) stay('sweep', a.at, end, a.place, 0);
      toRest(end, a.place, goMs);
      continue;
    }
    const gap0 = b.at - a.at;
    // A brush's sweep: on the head until the next sweep, or for most of a beat.
    let leave = a.at;
    if (a.sweep) {
      const onward = b.sweep && b.zone === a.zone && gap0 <= beatMs * 1.01;
      const sweepMs = onward ? gap0 : Math.min(beatMs * 0.75, gap0 * 0.6);
      stay('sweep', a.at, a.at + sweepMs, a.place, 0);
      if (onward) continue;
      leave = a.at + sweepMs;
    }
    const gap = b.at - leave;
    const hB = height[i + 1]!;
    if (gap > idleMs + riseMs(REST_LIFT) + fallMs(hB)) {
      // A long wait: back to rest between.
      const down = fallMs(hB);
      const moveOut = Math.min(400, (gap - riseMs(REST_LIFT) - down) / 3);
      const t2 = b.at - down - moveOut;
      stay('hold', toRest(leave, a.place, moveOut), t2, rest, REST_LIFT);
      go(t2, b.at - down, rest, b.place, REST_LIFT, hB);
      stay('fall', b.at - down, b.at, b.place, hB, 0);
      continue;
    }
    // The stick leaves at the height its next stroke falls from.
    let up = riseMs(hB);
    let down = fallMs(hB);
    const moving = !samePlace(a.place, b.place);
    // A move between pieces keeps some time of its own; the rebound and the fall share the rest.
    const move = moving ? Math.max(gap - up - down, Math.min(0.4 * gap, MOVE_LEAST)) : 0;
    if (up + down + move > gap) {
      const k = Math.max(0, gap - move) / (up + down);
      up *= k;
      down *= k;
    }
    const t1 = leave + up;
    const t2 = b.at - down;
    stay('rebound', leave, t1, a.place, 0, hB);
    if (moving) go(t1, t2, a.place, b.place, hB);
    else stay('hold', t1, t2, a.place, hB);
    stay('fall', t2, b.at, b.place, hB, 0);
  }
  return { strokes: all, segments, rest };
}

// ── The song ─────────────────────────────────────────────────────────────────

/** The kit's song: its own motion, each hand's line (on a right-handed kit), what the hands hold. */
export interface KitSong {
  motion: KitMotion;
  implement: Implement;
  /** The kit and the limbs mirrored. */
  leftHanded: boolean;
  /** The hands as posed on a right-handed kit: for a left-handed drummer, each its mirror's. */
  right: HandLine;
  left: HandLine;
  /** Both sticks at the moment last asked for (`sticksAt`): a frame's, the kit's and the hands'. */
  sticks: { t: number; right: StickPose; left: StickPose };
}

/** The hand a plan's limb is posed as (on a right-handed kit), or none (a foot). */
export function handOf(limb: KitEvent['limb'], leftHanded: boolean): Side | null {
  if (limb === 'rightHand') return leftHanded ? 'left' : 'right';
  if (limb === 'leftHand') return leftHanded ? 'right' : 'left';
  return null;
}

/** The kit's song for `plan` (none: the drummer at rest) at `bpm` in a loop `loopTicks` long. */
export function kitSong(
  plan: KitPlan | null,
  bpm: number,
  loopTicks: number,
  leftHanded = false,
): KitSong {
  const motion = kitMotion(plan, bpm, loopTicks);
  const implement = plan?.implement ?? 'sticks';
  const ms = msPerTick(bpm);
  const strokes: Record<Side, Stroke[]> = { right: [], left: [] };
  for (const e of plan?.events ?? []) {
    const hand = handOf(e.limb, leftHanded);
    const zone = zoneOf(e);
    if (!hand || !zone) continue;
    const at = e.startTick * ms;
    const cross = zone === 'cross_stick';
    strokes[hand].push({
      at,
      place: placeFor(zone, hand, implement, hatsOpen(motion, at)),
      height: Math.min(
        cross ? CROSS_HEIGHT : Infinity,
        e.heightCm > 0 ? e.heightCm / 100 : NORMAL_HEIGHT,
      ),
      sweep: implement === 'brushes' && e.technique === 'brushSweep',
      piece: e.piece,
      zone,
      noteId: e.noteId,
    });
  }
  // At rest over the hats the hand that keeps time on them, over the snare the other.
  const hats = (side: Side) => strokes[side].filter((s) => isHat(s.zone)).length;
  const hatsHand: Side = hats('left') > hats('right') ? 'left' : 'right';
  const restOf = (side: Side) =>
    placeFor(side === hatsHand ? 'hihat_bow' : 'snare', side, implement, 0);
  const { loopMs, beatMs } = motion;
  for (const side of ['right', 'left'] as const) strokes[side].sort((a, b) => a.at - b.at);
  return {
    motion,
    implement,
    leftHanded,
    right: line(strokes.right, restOf('right'), loopMs, beatMs, implement),
    left: line(strokes.left, restOf('left'), loopMs, beatMs, implement),
    sticks: { t: NaN, right: stickPose(), left: stickPose() },
  };
}

// Scratch for the sweep's circle.
const sweepAcross = new THREE.Vector3(-1, 0, 0)
  .addScaledVector(SNARE_NORMAL, SNARE_NORMAL.x)
  .normalize();
const sweepOn = new THREE.Vector3().crossVectors(SNARE_NORMAL, sweepAcross).normalize();
const scratch: Place = { x: 0, y: 0, z: 0, heading: 0, meet: 0, reach: 1, share: 0 };

/** Where `line`'s stick is at `t` (ms within the loop), into `out`. */
function lineAt(hand: HandLine, t: number, implement: Implement, out: StickPose): StickPose {
  const segs = hand.segments;
  if (segs.length === 0) return stickAt(hand.rest, REST_LIFT, implement, out);
  const i = lastAtOrBefore(segs, t, (s) => s.from);
  if (i < 0) return stickAt(segs[0]!.a, segs[0]!.lift0, implement, out);
  const seg = segs[i]!;
  if (t >= seg.to) {
    // Past the last stretch (no loop), or between stretches that do not meet: hold.
    return stickAt(seg.b, seg.lift1, implement, out);
  }
  const u = (t - seg.from) / (seg.to - seg.from);
  switch (seg.kind) {
    case 'fall':
      // Accelerating into the head: on it exactly at the hit.
      return stickAt(seg.a, seg.lift0 * (1 - u * u), implement, out);
    case 'rebound':
      return stickAt(seg.a, seg.lift1 * (1 - (1 - u) * (1 - u)), implement, out);
    case 'hold':
      return stickAt(seg.a, seg.lift0, implement, out);
    case 'sweep': {
      // A circle on the head, from the zone and back to it.
      const angle = 2 * Math.PI * u;
      Object.assign(scratch, seg.a);
      const across = SWEEP_RADIUS * (1 - Math.cos(angle));
      const on = -SWEEP_RADIUS * Math.sin(angle);
      scratch.x += sweepAcross.x * across + sweepOn.x * on;
      scratch.y += sweepAcross.y * across + sweepOn.y * on;
      scratch.z += sweepAcross.z * across + sweepOn.z * on;
      return stickAt(scratch, 0, implement, out);
    }
    case 'move': {
      const s = smootherstep(u);
      between(seg.a, seg.b, s, scratch);
      return stickAt(
        scratch,
        seg.lift0 + (seg.lift1 - seg.lift0) * s + seg.arch * Math.sin(Math.PI * u),
        implement,
        out,
      );
    }
  }
}

/** Hand `hand`'s stick at `t` (ms on the song's clock), on a right-handed kit, into `out`. */
export function stickOf(song: KitSong, hand: Side, t: number, out: StickPose): StickPose {
  return lineAt(song[hand], inLoop(t, song.motion.loopMs), song.implement, out);
}

/**
 * Both hands' sticks at `t` (ms on the song's clock), on a right-handed kit: worked out once a
 * moment, for the kit and the hands alike. Read them; never write them.
 */
export function sticksAt(song: KitSong, t: number): Readonly<Record<Side, StickPose>> {
  const at = inLoop(t, song.motion.loopMs);
  const sticks = song.sticks;
  if (sticks.t !== at) {
    sticks.t = at;
    lineAt(song.right, at, song.implement, sticks.right);
    lineAt(song.left, at, song.implement, sticks.left);
  }
  return sticks;
}

/** The stroke hand `hand` last struck by `t` (on a right-handed kit), or none. */
export function lastStroke(
  song: KitSong,
  hand: Side,
  t: number,
): { piece: KitPiece; zone: ZoneId; at: number; noteId: number } | null {
  const strokes = song[hand].strokes;
  const i = lastAtOrBefore(strokes, inLoop(t, song.motion.loopMs), (s) => s.at);
  return i < 0 ? null : strokes[i]!;
}

// ── The hands on their sticks ────────────────────────────────────────────────

/**
 * The matched grip (the right hand's, in its own frame: fingers toward −z, the back up, the
 * thumb toward −x — `rig.ts`): the fulcrum between the thumb's pad and the index finger's
 * middle joint, the stick turned toward the thumb and tipped down from the palm, the hand rolled
 * a little onto its little finger's side (the thumb up). The left hand's is its mirror.
 *
 * ⛔ The stick lies diagonally across the palm, 52° off the fingers' line, its butt toward the
 * heel of the hand, so it passes under every finger and each closes on it (the owner, 2026-10-31:
 * *"the drumsticks aren't in the drummers hands"*). At 22° and 6° it ran out past the index
 * finger's side, and the middle, ring and little fingers, bent sideways to their limits, hung
 * 7, 22 and 33 mm off it. Searched with the hand's own IK: 52° and 15° close all five within
 * 2.2 mm, the wrist still a hand's length behind the fulcrum.
 */
const GRIP = {
  fulcrum: new THREE.Vector3(-0.03, -0.034, -0.106),
  tip: new THREE.Vector3(-Math.sin(52 * DEG), -Math.sin(15 * DEG), -Math.cos(52 * DEG)).normalize(),
  roll: 28 * DEG,
};

/**
 * Where each finger's pad wraps the stick: along it (m), and round it (radians from the stick's side
 * away from the thumb, + up). The thumb and the index finger pinch it at the fulcrum (`along` from
 * there); ⛔ the middle, ring and little fingers close under it where it passes under each one's own
 * knuckle (`along` from there, toward the tip as a curled finger comes forward) — the owner,
 * 2026-10-31: *"the drumsticks aren't in the drummers hands"*: aimed at fixed points behind the
 * fulcrum, past their reach across the hand, they hung 7, 9 and 20 mm off it, open.
 */
const WRAP: Record<Finger, { along: number; round: number; off: number }> = {
  thumb: { along: 0.0, round: 150 * DEG, off: 0.001 },
  index: { along: 0.004, round: -40 * DEG, off: 0.001 },
  middle: { along: 0.01, round: -70 * DEG, off: 0.001 },
  ring: { along: 0.01, round: -80 * DEG, off: 0.001 },
  little: { along: 0.01, round: -85 * DEG, off: 0.001 },
};
/** The fingers that close under the stick below their own knuckles. */
const UNDER: ReadonlySet<Finger> = new Set(['middle', 'ring', 'little']);

/** The stick's frame from its fulcrum and direction: x across, y up (as near as it can be), −z to the tip. */
export function stickFrame(
  fulcrum: THREE.Vector3,
  dir: THREE.Vector3,
  out: THREE.Matrix4,
): THREE.Matrix4 {
  const z = zAxis.copy(dir).negate();
  const y = yAxis.set(0, 1, 0).addScaledVector(dir, -dir.y);
  if (y.lengthSq() < 1e-8) y.set(0, 0, -1);
  y.normalize();
  const x = xAxis.crossVectors(y, z).normalize();
  out.makeBasis(x, y, z);
  out.setPosition(fulcrum);
  return out;
}
const xAxis = new THREE.Vector3();
const yAxis = new THREE.Vector3();
const zAxis = new THREE.Vector3();

/** The stick's frame in side `side`'s hand's own frame (the grip). */
function gripFrame(side: Side): THREE.Matrix4 {
  const flip = side === 'right' ? 1 : -1;
  const tip = GRIP.tip.clone().setX(GRIP.tip.x * flip);
  const fulcrum = GRIP.fulcrum.clone().setX(GRIP.fulcrum.x * flip);
  // The hand's up as the stick's: rolled toward the thumb.
  const up = new THREE.Vector3(-Math.sin(GRIP.roll) * flip, Math.cos(GRIP.roll), 0);
  const z = tip.clone().negate();
  const y = up.addScaledVector(tip, -up.dot(tip)).normalize();
  const x = new THREE.Vector3().crossVectors(y, z).normalize();
  return new THREE.Matrix4().makeBasis(x, y, z).setPosition(fulcrum);
}

/** The hand's frame in the stick's: placing the stick places the hand. */
const HOLD: Record<Side, THREE.Matrix4> = {
  right: gripFrame('right').invert(),
  left: gripFrame('left').invert(),
};

/** x → −x: a right-handed kit's pose as a left-handed drummer's. */
const MIRROR = new THREE.Matrix4().makeScale(-1, 1, 1);

/** `m` mirrored: the world's x and the frame's own x both turned round (a rigid pose again). */
const mirrored = (m: THREE.Matrix4) => m.premultiply(MIRROR).multiply(MIRROR);

/** Where each finger's pad grips the stick, in the hand's own frame (`rig`'s, the grip's side). */
function gripTargets(rig: HandRig): Record<Finger, THREE.Vector3> {
  const side = rig.side;
  const frame = gripFrame(side);
  const fromHand = frame.clone().invert();
  rig.root.updateMatrixWorld(true);
  const toHand = rig.root.matrixWorld.clone().invert();
  const flip = side === 'right' ? 1 : -1;
  const out = {} as Record<Finger, THREE.Vector3>;
  const r = STICK.diameter / 2;
  for (const finger of FINGERS) {
    const { along, round, off } = WRAP[finger];
    // Along the stick from the fulcrum, or from where it passes under the finger's knuckle.
    const from = UNDER.has(finger)
      ? -new THREE.Vector3()
          .setFromMatrixPosition(rig.fingers[finger].bones[0].matrixWorld)
          .applyMatrix4(toHand)
          .applyMatrix4(fromHand).z
      : 0;
    // In the stick's frame: x across (away from the thumb on the right hand), y up, −z to the tip.
    const local = new THREE.Vector3(
      (r + off) * Math.cos(round) * flip,
      (r + off) * Math.sin(round),
      -(from + along),
    );
    out[finger] = local.applyMatrix4(frame);
  }
  return out;
}

/** Each driver's fingers in the grip: their bones' turns, solved once. */
const grips = new WeakMap<HandDriver, Record<Finger, THREE.Quaternion[]>>();

/** The fingers of `drive`'s hand closed round the stick: solved once by the hand's own IK. */
function gripOf(drive: HandDriver): Record<Finger, THREE.Quaternion[]> {
  const known = grips.get(drive);
  if (known) return known;
  const out = closeOn(drive, gripTargets(drive.rig));
  grips.set(drive, out);
  return out;
}

// Scratch for the hands.
const frame = new THREE.Matrix4();

/**
 * ⛔ `drive`'s hand (`side`) holding a stick at `fulcrum`, its tip along `dir` — the kit's own
 * grip, its fingers closed round it by the hand's IK. A mallet is held the same way (Phase
 * M14.2, TASK-956: `touch/layer.ts`).
 */
export function holdStick(
  drive: HandDriver,
  side: Side,
  fulcrum: THREE.Vector3,
  dir: THREE.Vector3,
): void {
  stickFrame(fulcrum, dir, frame);
  holdTool(drive, frame, HOLD[side], gripOf(drive));
}

/**
 * Pose both hands on their sticks for `t` (ms on the song's clock) of `song`: each wrist placed
 * from its stick's fulcrum by the grip, the fingers closed round it.
 */
export function poseKitHands(
  song: KitSong,
  t: number,
  drivers: { right: HandDriver; left: HandDriver },
): void {
  const sticks = sticksAt(song, t);
  for (const posed of ['right', 'left'] as const) {
    const pose = sticks[posed];
    stickFrame(pose.fulcrum, pose.dir, frame);
    // A left-handed drummer's hand is the mirror of the one posed.
    const side: Side = song.leftHanded ? (posed === 'right' ? 'left' : 'right') : posed;
    if (song.leftHanded) mirrored(frame);
    const drive = drivers[side];
    // (The grip solved once, with the hand at its rest: before it is placed.)
    holdTool(drive, frame, HOLD[side], gripOf(drive));
  }
}
