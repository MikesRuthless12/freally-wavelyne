/**
 * The strings (PRD FR-065; roadmap TASK-080; owner instruction 79): each string a curve, never a
 * straight rod, drawn every frame from the moment's state — a pure function of it, one function
 * for the picture and the tests.
 *
 * - **A fretted note is pressed down and in**: from the nut the string runs down to the
 *   fingertip (just behind its wire, pushed a little below the crown's top — on tall wire it
 *   still clears the wood), up onto the crown of the wire ahead of it, and on to the saddle: a V
 *   toward the board, held while the note holds and let go with it — with the hands shown or
 *   hidden, from playback, a click or MIDI.
 * - **A plucked string vibrates only over its sounding length** — from the wire it is pressed
 *   onto (the nut, open) to the saddle — at a velocity's amplitude, dying away over the note's
 *   length and damped within `DAMP_MS` of its end; a muted string barely moves. The vibration is
 *   drawn at a low visual rate (16–30 Hz), so it reads as a shimmer, not a blur. A bass's heavy
 *   strings swing wider and slower (9–16 Hz), and ring on longer (`swingOf`).
 * - **A fretless neck's string is stopped by the fingertip itself**: pressed onto the board at
 *   the 12-TET place, no wire ahead of it — the V meets the board there.
 * - **A ghost note is muted** by its finger lying on the string: it barely moves. **A pop**
 *   pulls its string up and away from the board before its onset, and lets it go on it.
 * - **Reduce motion**: no vibration; the pressed V stays.
 *
 * Millimetres in the neck's frame (`layout.ts`); the meshes are in the model's metres.
 */

import * as THREE from 'three';

import { lastAtOrBefore } from '../noteIndex';
import {
  MM,
  NECKS,
  boardHeight,
  crownMm,
  fretX,
  isBass,
  saddleX,
  slapX,
  stringLift,
  stringPoint,
  stringZ,
  type FretProfile,
  type Neck,
} from './layout';
import { POP, popPull, pressingAt, ringingAt, stopAt, tipX, type GuitarSong } from './song';

/** A string's vibration dies within this long of its note's end (ms). */
export const DAMP_MS = 40;
/** The widest a guitar's string swings, at the loudest stroke (mm; drawn, not measured). */
export const MAX_AMPLITUDE_MM = 1.1;
/** A muted string's share of its widest swing, and how fast it dies (ms). */
export const MUTED_SHARE = 0.12;
const MUTED_DECAY_MS = 50;
/** How fast an open note dies: half its length, held to 120 ms – the neck's most (a time constant). */
const DECAY = { share: 0.5, least: 120 };

/**
 * How a neck's strings swing as drawn: the widest (mm, at the loudest stroke), the range of its
 * rate (Hz, the lowest string open to the highest stopped high), and the longest an open note
 * takes to die (a time constant, ms).
 */
export interface Swing {
  maxMm: number;
  hz: readonly [number, number];
  decayMostMs: number;
}

/** The guitars' light strings: narrow and quick. */
export const GUITAR_SWING: Swing = { maxMm: MAX_AMPLITUDE_MM, hz: [16, 30], decayMostMs: 1500 };
/** The basses' heavy ones (2–3.5 mm): wider, slower, ringing on longer (TASK-092). */
export const BASS_SWING: Swing = { maxMm: 2, hz: [9, 16], decayMostMs: 3000 };

/** How `neck`'s strings swing. */
export const swingOf = (neck: Neck): Swing => (isBass(neck) ? BASS_SWING : GUITAR_SWING);
/** A pluck's swing builds over this long (ms). */
const ATTACK_MS = 6;
/** The fingertip pushes the string this share of the crown's height below its top. */
export const PRESS_SINK = 0.3;
/** How much of the swing is toward the board (the rest is across it). */
const TOWARD_BOARD = 0.25;

const smooth = (s: number) => THREE.MathUtils.smoothstep(s, 0, 1);

/**
 * How far a string swings (mm) `sinceMs` after it was struck at `vel` (1–127), its note
 * `lenMs` long, on a neck that swings `swing`; `muted`: barely, and briefly.
 */
export function amplitude(
  vel: number,
  sinceMs: number,
  lenMs: number,
  muted: boolean,
  swing: Swing = GUITAR_SWING,
): number {
  if (sinceMs < 0) return 0;
  const loud = 0.3 + 0.7 * Math.min(1, Math.max(0, vel / 127));
  const peak = swing.maxMm * loud * (muted ? MUTED_SHARE : 1);
  const tau = muted
    ? MUTED_DECAY_MS
    : Math.min(swing.decayMostMs, Math.max(DECAY.least, DECAY.share * lenMs));
  const attack = Math.min(1, sinceMs / ATTACK_MS);
  const after = sinceMs - lenMs;
  const damp = after <= 0 ? 1 : 1 - smooth(after / DAMP_MS);
  return peak * attack * Math.exp(-sinceMs / tau) * damp;
}

/**
 * String `s`'s drawn rate of swing (Hz) when it sounds from wire `wire`: 16–30 on a guitar, 9–16
 * on a bass (`swing`).
 */
export function swingHz(s: number, wire: number, swing: Swing = GUITAR_SWING): number {
  const [lo, hi] = swing.hz;
  return Math.min(hi, lo + ((hi - lo) * (1.6 * s + 0.35 * wire)) / 14);
}

/** What a string is doing at a moment. */
export interface StringState {
  /** Pressed: the fingertip's x along it (mm) and the wire it is pressed onto. */
  pressed: boolean;
  tip: number;
  wire: number;
  /** Its swing now (mm) and where in its cycle it is (radians). */
  amp: number;
  phase: number;
  /** How far a popping finger has it pulled up off the board (mm, at the slap zone). */
  pull: number;
}

export const stringState = (): StringState => ({
  pressed: false,
  tip: 0,
  wire: 0,
  amp: 0,
  phase: 0,
  pull: 0,
});

/** How far string `s` of `song` is pulled up by a popping finger at `t` (mm): to its onset. */
function pulledAt(song: GuitarSong, s: number, t: number): number {
  const pops = song.popsOn[s];
  if (!pops?.length) return 0;
  const i = lastAtOrBefore(pops, t + POP.ms, (at) => at);
  const at = i >= 0 ? pops[i] : -Infinity;
  if (t >= at! || t < at! - POP.ms) return 0;
  return popPull(at!, t);
}

/** String `s` of `song` at `t` (ms on the song's clock), into `out`; Reduce motion: no swing. */
export function songString(
  song: GuitarSong,
  s: number,
  t: number,
  reduced: boolean,
  out: StringState,
): StringState {
  const neck = NECKS[song.neck];
  const hold = pressingAt(song, s, t);
  out.pressed = hold !== null;
  out.tip = hold ? tipX(neck, hold, t) : 0;
  out.wire = hold ? stopAt(neck, out.tip) : 0;
  // A popping finger pulls it up before its onset (Reduce motion too: it is the finger's).
  out.pull = pulledAt(song, s, t);
  const note = ringingAt(song, s, t);
  if (!note || reduced) {
    out.amp = 0;
    out.phase = 0;
    return out;
  }
  const since = t - note.struck;
  const swing = swingOf(neck);
  // A ghost note's finger lies on the string: it barely moves, as a muted one.
  const muted = song.muted || note.technique === 'ghost';
  out.amp = amplitude(note.vel, since, note.off - note.struck, muted, swing);
  out.phase = (2 * Math.PI * swingHz(s, out.wire, swing) * since) / 1000;
  return out;
}

/** The rings a string's curve is drawn through: nut, to the fingertip, the wire, to the saddle. */
const TO_TIP = 6;
const TO_SADDLE = 40;
export const RINGS = TO_TIP + TO_SADDLE + 4;
/** Where the V's two points are among the rings. */
export const TIP_RING = TO_TIP + 1;
export const WIRE_RING = TO_TIP + 2;

/**
 * String `s`'s centre line on `neck` in `state`, with `profile`'s wire on the neck: `RINGS`
 * points (mm, the neck's frame) into `out` (x, y, z each), nut to saddle. On a fretless neck the
 * fingertip is its own stop: the V's two points are one, on the board.
 */
export function stringCurve(
  neck: Neck,
  s: number,
  state: StringState,
  profile: FretProfile | null,
  out: Float64Array,
): Float64Array {
  const lift = stringLift(neck, profile);
  const crown = crownMm(neck, profile);
  const half = neck.gaugesMm[s]! / 2;
  const end = saddleX(neck, s);
  const at = (k: number, x: number, y: number) => {
    out[k * 3] = x;
    out[k * 3 + 1] = y;
    out[k * 3 + 2] = stringZ(neck, s, x);
  };
  const rest = (x: number) => stringPoint(neck, s, x)[1] + lift;
  const nutY = rest(0);
  const saddleY = rest(end);
  // The V: the fingertip's point, and the crown it presses the string onto.
  let tipX = 0;
  let tipY = nutY;
  let wireX = 0;
  let wireY = nutY;
  const fretless = neck.wire === null;
  if (state.pressed && (fretless ? state.tip > 0 : state.wire > 0)) {
    wireX = fretless ? state.tip : fretX(neck.scaleMm, state.wire);
    tipX = Math.min(state.tip, wireX);
    const crownAt = (x: number) => boardHeight(neck, stringZ(neck, s, x)) + crown;
    wireY = crownAt(wireX) + half;
    tipY = crownAt(tipX) - PRESS_SINK * crown + half;
  }
  at(0, 0, nutY);
  for (let k = 1; k <= TO_TIP; k++) {
    const x = (tipX * k) / (TO_TIP + 1);
    at(k, x, nutY + ((tipY - nutY) * x) / Math.max(1e-9, tipX));
  }
  at(TIP_RING, tipX, tipY);
  at(WIRE_RING, wireX, wireY);
  // On to the saddle, swinging between the wire and the saddle — and pulled up to a peak at
  // the slap zone by a popping finger.
  const span = end - wireX;
  const across = Math.cos(state.phase) * state.amp;
  const toward = Math.sin(state.phase) * state.amp * TOWARD_BOARD;
  const peak = slapX(neck);
  const tent = (x: number) =>
    x <= peak ? (x - wireX) / Math.max(1e-6, peak - wireX) : (end - x) / Math.max(1e-6, end - peak);
  for (let k = 1; k <= TO_SADDLE; k++) {
    const u = k / (TO_SADDLE + 1);
    const x = wireX + span * u;
    const shape = Math.sin(Math.PI * u);
    const pulled = state.pull > 0 ? state.pull * Math.max(0, tent(x)) : 0;
    at(WIRE_RING + k, x, wireY + (saddleY - wireY) * u + toward * shape + pulled);
    out[(WIRE_RING + k) * 3 + 2]! += across * shape;
  }
  at(RINGS - 1, end, saddleY);
  return out;
}

/** Each ring's sides, and each side's angle round the string. */
const SIDES = 6;
const COS = Float64Array.from({ length: SIDES }, (_, k) => Math.cos((2 * Math.PI * k) / SIDES));
const SIN = Float64Array.from({ length: SIDES }, (_, k) => Math.sin((2 * Math.PI * k) / SIDES));

/** The neck's strings as curves the stage draws: tubes rebuilt from their curves every frame. */
export class GuitarStrings {
  readonly group = new THREE.Group();
  readonly meshes: THREE.Mesh[] = [];
  /** Each string's curve as last drawn (mm, the neck's frame). */
  readonly curves: Float64Array[] = [];
  /** …and as its tube was last built: a string at rest is not built again. */
  private readonly built: Float64Array[] = [];
  private readonly neck: Neck;

  /** The strings of `neck`, each in `materials[s]` (the model's own string materials). */
  constructor(neck: Neck, materials: THREE.Material[]) {
    this.neck = neck;
    this.group.name = 'strings';
    for (let s = 0; s < neck.strings; s++) {
      const geometry = new THREE.BufferGeometry();
      const position = new Float32Array(RINGS * SIDES * 3);
      const normal = new Float32Array(RINGS * SIDES * 3);
      for (let r = 0; r < RINGS; r++)
        for (let k = 0; k < SIDES; k++) {
          const a = (2 * Math.PI * k) / SIDES;
          normal.set([0, Math.cos(a), Math.sin(a)], (r * SIDES + k) * 3);
        }
      const index: number[] = [];
      for (let r = 0; r + 1 < RINGS; r++)
        for (let k = 0; k < SIDES; k++) {
          const a = r * SIDES + k;
          const b = r * SIDES + ((k + 1) % SIDES);
          index.push(a, a + SIDES, b, b, a + SIDES, b + SIDES);
        }
      geometry.setAttribute('position', new THREE.BufferAttribute(position, 3));
      geometry.setAttribute('normal', new THREE.BufferAttribute(normal, 3));
      geometry.setIndex(index);
      const mesh = new THREE.Mesh(geometry, materials[s]);
      mesh.name = `string_${s}_curve`;
      mesh.castShadow = true;
      mesh.frustumCulled = false;
      this.meshes.push(mesh);
      this.group.add(mesh);
      this.curves.push(new Float64Array(RINGS * 3));
    }
  }

  /** String `s` drawn in `state` with `profile`'s wire on the neck. */
  draw(s: number, state: StringState, profile: FretProfile | null): void {
    const curve = stringCurve(this.neck, s, state, profile, this.curves[s]!);
    const built = (this.built[s] ??= new Float64Array(curve.length).fill(NaN));
    if (built.every((v, i) => v === curve[i])) return;
    built.set(curve);
    const mesh = this.meshes[s]!;
    const position = mesh.geometry.getAttribute('position') as THREE.BufferAttribute;
    const array = position.array as Float32Array;
    const r = this.neck.gaugesMm[s]! / 2;
    for (let ring = 0; ring < RINGS; ring++) {
      const x = curve[ring * 3]!;
      const y = curve[ring * 3 + 1]!;
      const z = curve[ring * 3 + 2]!;
      for (let k = 0; k < SIDES; k++) {
        const at = (ring * SIDES + k) * 3;
        array[at] = x * MM;
        array[at + 1] = (y + r * COS[k]!) * MM;
        array[at + 2] = (z + r * SIN[k]!) * MM;
      }
    }
    position.needsUpdate = true;
  }

  dispose(): void {
    for (const mesh of this.meshes) mesh.geometry.dispose();
  }
}

/** For the tests: the curve's height (its centre, mm) at `x` along it, between its points. */
export function curveAt(curve: Float64Array, x: number): { y: number; z: number } {
  for (let k = 0; k + 1 < RINGS; k++) {
    const x0 = curve[k * 3]!;
    const x1 = curve[(k + 1) * 3]!;
    if (x >= x0 && x <= x1 && x1 > x0) {
      const u = (x - x0) / (x1 - x0);
      return {
        y: curve[k * 3 + 1]! + (curve[(k + 1) * 3 + 1]! - curve[k * 3 + 1]!) * u,
        z: curve[k * 3 + 2]! + (curve[(k + 1) * 3 + 2]! - curve[k * 3 + 2]!) * u,
      };
    }
  }
  const last = RINGS - 1;
  return x <= curve[0]!
    ? { y: curve[1]!, z: curve[2]! }
    : { y: curve[last * 3 + 1]!, z: curve[last * 3 + 2]! };
}
