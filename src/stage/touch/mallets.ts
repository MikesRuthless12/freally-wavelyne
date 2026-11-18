/**
 * ⛔ **The mallets in the hands** (Phase M14.2, TASK-956): where each of the four mallet heads is
 * at a moment of the song, from the plan's touches — a pure function of the moment, as the keys,
 * the pads and the kit's sticks are.
 *
 * - **Each strike lands on its bar exactly at its note** (`c_bar_<pitch>` in the model): the head
 *   falls into the bar, accelerating, and rebounds.
 * - **A stroke's height is its loudness**: a soft note from a few centimetres, a loud one from a
 *   hand's length, and never higher than the time to the next note allows.
 * - **Between bars the head travels in an arc**, clear of the raised row of sharps.
 * - **A mallet with nothing to strike rides beside its partner** in the same hand (the four-mallet
 *   grip: the outer a little out and a little up); with nothing at all to play, both hands rest
 *   over the bars, each on its own side.
 *
 * Frames: the stage's (three's): x to the player's right, y up, the player toward +z.
 */
import * as THREE from 'three';

import type { TouchEvent } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';

/** The four mallets: each hand's inner (1) and outer (2). */
export const MALLETS = ['L1', 'L2', 'R1', 'R2'] as const;
export type MalletId = (typeof MALLETS)[number];

/** A stroke's height (m): from its softest to its loudest. */
export const STROKE = { soft: 0.025, loud: 0.13 } as const;
/** The longest a head stays up between strokes before it rests over its bar (ms). */
const LONG_GAP_MS = 900;
/** How long a rebound and a fall take at most, from a strike and into one (ms). */
const RISE_MS = 220;
/** How far a head clears the sharps' row while it travels (m). */
const CLEAR = 0.035;
/** Where an outer mallet rides beside its inner, toward the hand's outside (m), and how high. */
const BESIDE = { x: 0.075, y: 0.03 } as const;

/** One strike: when (ms on the song's clock), where its bar is struck, how hard. */
export interface MalletStrike {
  ms: number;
  at: THREE.Vector3;
  vel: number;
  /** The bar struck (its part's name). */
  part: string;
  /**
   * The way out of its face (world): up on a bar; toward the player on a gong or a chime's cap
   * (TASK-956) — a stroke rises and falls along it.
   */
  normal: THREE.Vector3;
}

const UP = new THREE.Vector3(0, 1, 0);

/**
 * The mallets' song: each mallet's strikes and its rest. ⛔ One clock (TASK-366): no loop of its
 * own — the transport goes round its loop and hands the stage the moment.
 */
export interface MalletSong {
  strikes: Record<MalletId, MalletStrike[]>;
  rest: Record<MalletId, THREE.Vector3>;
  /** The bars' top, highest (m): what a travelling head clears. */
  top: number;
}

/** Which mallet a touch is: its hand's side and the plan's mallet (1 inner, 2 outer). */
export const malletOf = (touch: Pick<TouchEvent, 'hand' | 'finger'>): MalletId =>
  `${touch.hand === 'left' ? 'L' : 'R'}${touch.finger === 2 ? 2 : 1}`;

/**
 * The mallets' song for `touches` at `bpm`: each strike placed on its bar by `contact` (the
 * part's strike point, world; `null` for a part the model lacks).
 */
export function malletSong(
  touches: readonly TouchEvent[],
  bpm: number,
  contact: (part: string) => THREE.Vector3 | null,
  rest: Record<MalletId, THREE.Vector3>,
  top: number,
  normalOf: (part: string) => THREE.Vector3 | null = () => null,
): MalletSong {
  const ms = msPerTick(bpm);
  const strikes = { L1: [], L2: [], R1: [], R2: [] } as Record<MalletId, MalletStrike[]>;
  for (const touch of touches) {
    const at = contact(touch.part);
    if (!at) continue;
    strikes[malletOf(touch)].push({
      ms: touch.startTick * ms,
      at: at.clone(),
      vel: touch.vel,
      part: touch.part,
      normal: normalOf(touch.part)?.clone() ?? UP,
    });
  }
  for (const id of MALLETS) strikes[id].sort((a, b) => a.ms - b.ms);
  return { strikes, rest, top };
}

/** A stroke's height for a strike of `vel`, no higher than `gapMs` allows. */
export function strokeHeight(vel: number, gapMs: number): number {
  const loud = STROKE.soft + (STROKE.loud - STROKE.soft) * Math.min(1, Math.max(0, vel / 127));
  // A quick note leaves no time to lift far: about a centimetre per 15 ms of the gap.
  return Math.min(loud, Math.max(0.008, gapMs / 1500));
}

const smooth = (x: number) => x * x * (3 - 2 * x);

/**
 * Where mallet `strikes`' head is at `t` (ms on the song's clock), into `out`: `null` when it is
 * resting (nothing near to strike), else the head's place.
 */
function headAt(
  strikes: readonly MalletStrike[],
  t: number,
  rest: THREE.Vector3,
  top: number,
  out: THREE.Vector3,
): THREE.Vector3 | null {
  const n = strikes.length;
  if (n === 0) return null;
  // The strike at or before `t`, and the next.
  let i = -1;
  for (let k = 0; k < n; k++) if (strikes[k]!.ms <= t) i = k;
  const prev = i >= 0 ? strikes[i]! : null;
  const next = i + 1 < n ? strikes[i + 1]! : null;
  if (!prev && !next) return null;
  if (!prev) {
    // Before the first strike: from rest to over its face, then down into it along the face's
    // own way out (a gong's, a chime cap's: toward the player), accelerating.
    const lead = next!.ms - t;
    if (lead > RISE_MS * 2) return null;
    const lift = strokeHeight(next!.vel, RISE_MS);
    if (lead > RISE_MS) {
      const u = 1 - (lead - RISE_MS) / RISE_MS;
      above.copy(next!.at).addScaledVector(next!.normal, lift);
      return out.lerpVectors(rest, above, smooth(u));
    }
    const u = lead / RISE_MS;
    return out.copy(next!.at).addScaledVector(next!.normal, lift * u * u);
  }
  if (!next) {
    // After the last: up from it to rest.
    const since = t - prev.ms;
    if (since > RISE_MS * 2) return null;
    const u = since / (RISE_MS * 2);
    out.lerpVectors(prev.at, rest, smooth(u));
    return out;
  }
  const gap = next.ms - prev.ms;
  const height =
    strokeHeight(next.vel, gap) +
    Math.max(0, top + CLEAR - Math.max(prev.at.y, next.at.y)) *
      Number(prev.at.distanceToSquared(next.at) > 1e-6);
  if (gap > LONG_GAP_MS) {
    const since = t - prev.ms;
    const until = next.ms - t;
    if (since > RISE_MS && until > RISE_MS) {
      // A long rest between notes: up, travelling over to where the next note is.
      const u = smooth(Math.min(1, since / (gap - RISE_MS)));
      out.lerpVectors(prev.at, next.at, u);
      out.addScaledVector(along.lerpVectors(prev.normal, next.normal, u).normalize(), height);
      return out;
    }
    if (since <= RISE_MS) {
      const u = since / RISE_MS;
      out.copy(prev.at).addScaledVector(prev.normal, height * Math.sin((u * Math.PI) / 2));
      return out;
    }
    const u = until / RISE_MS;
    // ⛔ Accelerating into the bar: the fall's last part the fastest.
    out.copy(next.at).addScaledVector(next.normal, height * u * u);
    return out;
  }
  const u = (t - prev.ms) / gap;
  out.lerpVectors(prev.at, next.at, smooth(u));
  // Up from the bar and back down into the next, the fall faster than the rise.
  const lift = u < 0.4 ? Math.sin((u / 0.4) * (Math.PI / 2)) : 1 - ((u - 0.4) / 0.6) ** 2;
  along.lerpVectors(prev.normal, next.normal, smooth(u)).normalize();
  out.addScaledVector(along, height * Math.max(0, lift));
  return out;
}

/** Each mallet head's place at a moment, and whether it is striking its own (not riding along). */
export type MalletHeads = Record<MalletId, THREE.Vector3>;

const scratch = new THREE.Vector3();
const along = new THREE.Vector3();
const above = new THREE.Vector3();

/** Every mallet head at `t` (ms on the song's clock) of `song`, into `out`. */
export function malletsAt(song: MalletSong, t: number, out: MalletHeads): MalletHeads {
  const at = t;
  const own = {} as Record<MalletId, boolean>;
  for (const id of MALLETS) {
    own[id] = headAt(song.strikes[id], at, song.rest[id], song.top, out[id]) !== null;
  }
  for (const hand of ['L', 'R'] as const) {
    const inner = `${hand}1` as MalletId;
    const outer = `${hand}2` as MalletId;
    const out_ = hand === 'L' ? -1 : 1;
    // A hand with nothing to strike rests on its own side.
    if (!own[inner] && !own[outer]) out[inner].copy(song.rest[inner]);
    if (!own[inner] && own[outer]) {
      out[inner].copy(out[outer]).add(scratch.set(-out_ * BESIDE.x, BESIDE.y, 0));
    }
    if (!own[outer]) out[outer].copy(out[inner]).add(scratch.set(out_ * BESIDE.x, BESIDE.y, 0));
  }
  return out;
}

/** Four fresh heads. */
export const newHeads = (): MalletHeads => ({
  L1: new THREE.Vector3(),
  L2: new THREE.Vector3(),
  R1: new THREE.Vector3(),
  R2: new THREE.Vector3(),
});

/** The way out of the face mallet `id` strikes next at `t` (else its last; up with none). */
export function normalAt(song: MalletSong, id: MalletId, t: number): THREE.Vector3 {
  const strikes = song.strikes[id];
  const next = strikes.find((s) => s.ms >= t) ?? strikes[strikes.length - 1];
  return next?.normal ?? UP;
}

/** Whether a head is on its bar now: within `slack` (m) of a strike point at its strike's moment. */
export function onBar(song: MalletSong, id: MalletId, t: number, slackMs = 8): MalletStrike | null {
  return song.strikes[id].find((s) => Math.abs(s.ms - t) <= slackMs) ?? null;
}
