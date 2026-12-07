/**
 * The hands at the pad controller (PRD FR-136, FR-139): where both hands are at a moment of
 * the song, from the plan's pad events — a pure function of the moment, as at the keyboard.
 *
 * - **The hands** sit behind the pads their fingers play next — each wrist placed so its
 *   fingers' natural places fit the pads of the moment, on the keyboard's springs, arriving
 *   before the strike — pointed away from the player, pitched up to the knuckles.
 * - **Each finger** comes down onto its pad, stays on it while the hit is struck, lifts and
 *   travels in an arc to its next pad — the keyboard's own strike (`fingerTarget`), the pad's
 *   centre its contact, the pad going down a little under it.
 * - **With nothing to play**, the hands rest over the pads, each over its own side.
 */
import * as THREE from 'three';

import type { PadEvent } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import { fingerTarget, reach, type HandDriver, type Strike } from '../hands/pose';
import { FINGERS, type Finger, type Side } from '../hands/rig';
import { springAt, type Step } from '../hands/springs';
import { padCentre, PAD_TOP } from './layout';

const DEG = Math.PI / 180;
/** How far a pad goes down under a strike (m). */
export const PAD_TRAVEL = 0.0025;
/** The wrist behind the pads it plays, toward the player (m), and above them. */
const WRIST_BACK = 0.1;
const WRIST_LIFT = 0.032;
/** The hand pitched up to the knuckles, as at the keyboard. */
const HAND_PITCH = 12 * DEG;
/** The wrist's spring, and how long before a strike it has arrived (ms). */
const WRIST_OMEGA = 18;
const ANTICIPATION_MS = 100;
/** The longest a finger stays on its pad (ms): a pad is struck, not held down. */
const HOLD_MS = 70;
/** A finger in the air stays this far above the pads (m). */
const CLEARANCE = 0.0015;
/** Where each hand rests with nothing to play: over its two columns, at the second row. */
const REST_PAD: Record<Side, number> = { left: 4, right: 7 };

/** The plan's finger numbers, 1 thumb … 5 little. */
const FINGER_OF: readonly Finger[] = ['thumb', 'index', 'middle', 'ring', 'little'];

/** One hand at the pads, timed. */
interface PadsLine {
  side: Side;
  strikes: Record<Finger, Strike[]>;
  x: Step[];
  z: Step[];
}

/** A song for the hands at the pads: both hands, the tempo and the loop. */
export interface PadsSong {
  right: PadsLine;
  left: PadsLine;
  bpm: number;
  loopMs: number;
}

/** Into `out`: pad `pad`'s top, `press` (0–1) of the way down. */
export function padContact(pad: number, press: number, out: THREE.Vector3): THREE.Vector3 {
  const c = padCentre(pad);
  return out.set(c.x, PAD_TOP - press * PAD_TRAVEL, c.z);
}

/** Where a hand's wrist goes for the pads its fingers strike now. */
function placeFor(strikes: { pad: number; finger: Finger }[], drive: HandDriver): [number, number] {
  let x = 0;
  let z = 0;
  for (const { pad, finger } of strikes) {
    const c = padCentre(pad);
    x += c.x - drive.lanes[finger];
    z += c.z;
  }
  return [x / strikes.length, z / strikes.length + WRIST_BACK];
}

function line(pads: readonly PadEvent[], side: Side, bpm: number, drive: HandDriver): PadsLine {
  const ms = msPerTick(bpm);
  const strikes = Object.fromEntries(FINGERS.map((f) => [f, [] as Strike[]])) as Record<
    Finger,
    Strike[]
  >;
  const [restX, restZ] = placeFor([{ pad: REST_PAD[side], finger: 'index' }], drive);
  const x: Step[] = [{ at: -1e9, value: restX }];
  const z: Step[] = [{ at: -1e9, value: restZ }];
  const mine = pads.filter((e) => e.hand === side);
  let i = 0;
  while (i < mine.length) {
    const tick = mine[i]!.startTick;
    const moment: { pad: number; finger: Finger }[] = [];
    while (i < mine.length && mine[i]!.startTick === tick) {
      const e = mine[i]!;
      const finger = FINGER_OF[Math.min(5, Math.max(1, e.finger)) - 1]!;
      const on = e.startTick * ms;
      strikes[finger].push({
        on,
        off: on + Math.min(HOLD_MS, Math.max(1, e.lenTicks * ms)),
        pitch: e.pad,
        vel: e.vel,
        passing: false,
      });
      moment.push({ pad: e.pad, finger });
      i += 1;
    }
    const [px, pz] = placeFor(moment, drive);
    const at = tick * ms - ANTICIPATION_MS;
    x.push({ at, value: px });
    z.push({ at, value: pz });
  }
  for (const f of FINGERS) strikes[f].sort((a, b) => a.on - b.on);
  return { side, strikes, x, z };
}

/** The hands' song at the pads for `plan` (its `pads` events). */
export function padsSong(
  pads: readonly PadEvent[],
  bpm: number,
  loopTicks: number,
  drivers: { right: HandDriver; left: HandDriver },
): PadsSong {
  return {
    right: line(pads, 'right', bpm, drivers.right),
    left: line(pads, 'left', bpm, drivers.left),
    bpm,
    loopMs: loopTicks * msPerTick(bpm),
  };
}

// Scratch for placing and solving.
const XA = new THREE.Vector3(1, 0, 0);
const pitchQ = new THREE.Quaternion();
const target = new THREE.Vector3();
const padWorld = new THREE.Vector3();
const relaxedWorld = new THREE.Vector3();

/** Which fingers of each hand are on a pad now (the tests' window). */
export type PadsReport = Record<Side, Record<Finger, boolean>>;

/** Pose both hands at the pads for moment `t` (ms on the song's clock) of `song`. */
export function posePads(
  song: PadsSong,
  t: number,
  drivers: { right: HandDriver; left: HandDriver },
  report?: PadsReport,
): void {
  for (const side of ['right', 'left'] as const) {
    const drive = drivers[side];
    const hand = song[side];
    const { rig } = drive;
    pitchQ.setFromAxisAngle(XA, HAND_PITCH);
    rig.root.position.set(
      springAt(hand.x, t, WRIST_OMEGA),
      PAD_TOP + WRIST_LIFT,
      springAt(hand.z, t, WRIST_OMEGA),
    );
    rig.root.quaternion.copy(pitchQ).multiply(drive.rest);
    rig.root.updateMatrixWorld(true);
    for (const finger of FINGERS) {
      const solve = drive.fingers[finger];
      relaxedWorld.copy(solve.relaxed).applyMatrix4(rig.root.matrixWorld);
      const down = fingerTarget(
        hand.strikes[finger],
        t,
        song.bpm,
        song.loopMs,
        relaxedWorld,
        finger === 'thumb',
        target,
        padContact,
      );
      if (report) report[side][finger] = down;
      reach(drive, finger, target, padWorld);
      // ⛔ A finger in the air never sinks into the pads.
      if (!down && padWorld.y < PAD_TOP + CLEARANCE) {
        target.set(padWorld.x, PAD_TOP + CLEARANCE + 0.0005, padWorld.z);
        reach(drive, finger, target, padWorld);
      }
    }
    rig.root.updateMatrixWorld(true);
  }
}
