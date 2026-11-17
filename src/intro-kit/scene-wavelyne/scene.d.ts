/**
 * Freally Wavelyne's intro scene, typed. See `scene.js`. ⛔ Synced, never edited.
 */

import type { IntroScene } from '../core/intro.js';

export interface IntroNote {
  readonly beat: number;
  readonly len: number;
  readonly pitch: number;
  readonly vel: number;
  readonly hand?: 'L' | 'R';
  readonly finger?: number;
  /** A sampled voice's slide from the last note's pitch (`mix-stems.mjs`). */
  readonly glide?: boolean;
}

export interface IntroMusic {
  readonly bpm: number;
  readonly leadInMs: number;
  /** The last downbeat's beat: the hands hold it as the sound rings out. */
  readonly finalBeat: number;
  readonly endBeat: number;
  readonly tracks: readonly {
    readonly id: string;
    readonly name: string;
    /** A library instrument, rendered through Wavelyne; or none, when the part is sampled. */
    readonly device?: string;
    /** A role of the local samples file `mix-stems.mjs` plays the part from. */
    readonly sample?: string;
    readonly play?: string;
    readonly gainDb: number;
    readonly notes: readonly IntroNote[];
  }[];
}

export const FACE: number;
export const TIPS: readonly (readonly [number, number])[];
export const WRISTS: readonly (readonly [number, number])[];
export const HAMMERS: readonly number[];
export const BARS: readonly (readonly [number, number, number, number])[];
export const SHADER: string;

export function fingerOf(note: IntroNote): number;
export function hammerMap(pianoNotes: readonly IntroNote[]): Map<number, number>;
export function pressAt(windows: readonly (readonly [number, number])[], ms: number): number;
export function glowAt(windows: readonly (readonly [number, number])[], ms: number): number;
export function liftAt(starts: readonly number[], ms: number): number;
export function envelopeAt(hits: readonly (readonly [number, number])[], ms: number, fall: number): number;

export function wavelyneScene(
  music: IntroMusic,
  options?: { canvas?: number; fit?: number },
): IntroScene & { readonly pianoStarts: readonly number[] };
