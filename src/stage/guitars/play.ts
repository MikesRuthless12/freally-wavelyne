/**
 * Play the guitar yourself (owner instruction 78; roadmap TASK-335): with the hands hidden, a
 * click or a touch on a string at a fret plucks that note on that guitar — or bass — ringing
 * while it is held; on the upright's fretless board, at the nearest 12-TET place. A MIDI key
 * plays the nearest string and fret it can. The sound is the plugin's (`keys_audition`, the pitch
 * only — no new command); the stage presses and rings the string.
 *
 * Millimetres in the neck's frame (`../frets/layout.ts`).
 */

import * as THREE from 'three';

import {
  MM,
  boardEnd,
  boardWidth,
  saddleX,
  stringPoint,
  stringZ,
  type Neck,
} from '../frets/layout';
import { stopAt } from '../frets/song';

/** A string and a fret on a neck, and the pitch it sounds. */
export interface NeckHit {
  string: number;
  fret: number;
  pitch: number;
}

/** A click this far beyond the nut, on the headstock's side (mm), still plays the open string. */
const NUT_MARGIN = 12;
/** …and this far beyond the outer strings (mm), still plays them. */
const EDGE_MARGIN = 3;

/**
 * The fret a point `x` (mm along the strings) presses: the wire just ahead of it — on a fretless
 * neck, the nearest 12-TET place, up to the board's end; 0 (the open string) at the nut or past
 * the last wire (the board), over the body; `null` off the strings' length.
 */
export function fretAt(neck: Neck, x: number): number | null {
  if (x < -NUT_MARGIN) return null;
  if (x <= 0) return 0;
  return stopAt(neck, x) || (x <= saddleX(neck, 0) ? 0 : null);
}

/** The string nearest `z` across the neck at `x` (mm), or `null` off the strings. */
export function stringAt(neck: Neck, x: number, z: number): number | null {
  const at = Math.max(0, x);
  const spacing = Math.abs(stringZ(neck, 0, at) - stringZ(neck, 1, at));
  let best: number | null = null;
  let bestD = Infinity;
  for (let s = 0; s < neck.strings; s++) {
    const d = Math.abs(z - stringZ(neck, s, at));
    if (d < bestD) {
      bestD = d;
      best = s;
    }
  }
  return bestD <= spacing / 2 + EDGE_MARGIN ? best : null;
}

/** The pitch string `s` sounds at `fret`, its open pitch in `tuning` (low to high). */
export const pitchOf = (tuning: readonly number[], s: number, fret: number) =>
  (tuning[s] ?? 0) + fret;

/**
 * Where `pitch` is played on a neck tuned `tuning` with `frets` frets: the place nearest `from`
 * (the hand's last), or with none the lowest fret (an open string first); `null` if none has it.
 */
export function nearestFret(
  pitch: number,
  tuning: readonly number[],
  frets: number,
  from: { string: number; fret: number } | null = null,
): { string: number; fret: number } | null {
  let best: { string: number; fret: number } | null = null;
  let bestCost = Infinity;
  tuning.forEach((open, s) => {
    const fret = pitch - open;
    if (fret < 0 || fret > frets) return;
    const cost = from
      ? Math.abs(fret - from.fret) + 0.3 * Math.abs(s - from.string)
      : fret + 0.01 * (tuning.length - s);
    if (cost < bestCost) {
      bestCost = cost;
      best = { string: s, fret };
    }
  });
  return best;
}

const inverse = new THREE.Matrix4();
const ray = new THREE.Ray();

/**
 * The string and fret under `raycaster`'s ray on a neck placed at `neckWorld` (its frame on
 * the stage, metres), tuned `tuning` — or `null` where it misses the strings.
 */
export function guitarAt(
  raycaster: THREE.Raycaster,
  neckWorld: THREE.Matrix4,
  neck: Neck,
  tuning: readonly number[],
): NeckHit | null {
  inverse.copy(neckWorld).invert();
  ray.copy(raycaster.ray).applyMatrix4(inverse);
  // The plane of the strings' tops over the neck (y up out of the board).
  const height = stringPoint(neck, 2, 100)[1] * MM;
  const dy = ray.direction.y;
  if (Math.abs(dy) < 1e-9) return null;
  const k = (height - ray.origin.y) / dy;
  if (k <= 0) return null;
  const x = (ray.origin.x + ray.direction.x * k) / MM;
  const z = (ray.origin.z + ray.direction.z * k) / MM;
  const fret = fretAt(neck, x);
  if (fret === null) return null;
  // Over the neck, the board's edges bound it; over the body, the strings' own spread.
  if (x <= boardEnd(neck) && Math.abs(z) > boardWidth(neck, Math.max(0, x)) / 2 + EDGE_MARGIN)
    return null;
  const string = stringAt(neck, x, z);
  if (string === null) return null;
  return { string, fret, pitch: pitchOf(tuning, string, fret) };
}
