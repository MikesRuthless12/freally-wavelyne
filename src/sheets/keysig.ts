/**
 * The key signature a sheet is written in (PRD FR-026), and how each pitch is
 * spelled in it.
 *
 * - A mode takes its parent major's signature (D Dorian is written with no
 *   sharps or flats); a pentatonic or blues scale its major's or relative
 *   major's.
 * - Harmonic and melodic minor take the natural minor's signature, as music
 *   is written, the raised notes as accidentals.
 * - Every other scale (whole tone, diminished, Messiaen's modes, the
 *   world scales…) is written in C with accidentals.
 *
 * ⛔ **And a key in words** ([`rootName`], [`scaleName`], [`keyName`]): the one spelling the
 * sheets' detail line (`track.ts`) and the PDF's cover (`src/pdf/facts.ts`) print. ⚠ No VexFlow
 * here, so the cover takes it without the engraver.
 */

import type { TFunction } from 'i18next';

import type { Scale } from '../bindings/score';

/** The twelve keys' names (Handscore's `SessionChips/values.ts`), by pitch class. */
const KEY_NAMES = ['C', 'C♯', 'D', 'E♭', 'E', 'F', 'F♯', 'G', 'A♭', 'A', 'B♭', 'B'];

/** A key's root by name: `rootName(14)` is `D`. */
export const rootName = (root: number) => KEY_NAMES[((root % 12) + 12) % 12]!;

/**
 * The thirteen scales a project's key can be in (the bridge's `stage.rs`' `scale_of`), each by its
 * name in the score namespace — ⚠ written out, so every key is one the catalogues are held to (a
 * templated key is invisible to those gates).
 */
const SCALE_NAMES: Partial<Record<Scale, string>> = {
  major: 'score:scale.major',
  natural_minor: 'score:scale.natural_minor',
  harmonic_minor: 'score:scale.harmonic_minor',
  melodic_minor: 'score:scale.melodic_minor',
  dorian: 'score:scale.dorian',
  phrygian: 'score:scale.phrygian',
  lydian: 'score:scale.lydian',
  mixolydian: 'score:scale.mixolydian',
  locrian: 'score:scale.locrian',
  major_pentatonic: 'score:scale.major_pentatonic',
  minor_pentatonic: 'score:scale.minor_pentatonic',
  blues: 'score:scale.blues',
  chromatic: 'score:scale.chromatic',
};

/** A scale in the producer's language. ⚠ One the project cannot hold is said by its own name. */
export function scaleName(t: TFunction, scale: Scale): string {
  const name = SCALE_NAMES[scale];
  return name ? t(name) : scale;
}

/** ⛔ **A key in words**: `D Major`. */
export const keyName = (t: TFunction, { root, scale }: { root: number; scale: Scale }): string =>
  `${rootName(root)} ${scaleName(t, scale)}`;

/** VexFlow's names for the twelve major keys, by the root's pitch class. */
const MAJOR_KEYS = ['C', 'Db', 'D', 'Eb', 'E', 'F', 'Gb', 'G', 'Ab', 'A', 'Bb', 'B'];
/** The keys whose signatures carry flats (the rest sharps, or nothing). */
const FLAT_KEYS = new Set([1, 3, 5, 6, 8, 10]);

/** Semitones from a scale's root down to its parent major's root, or `null` (written in C). */
const PARENT: Partial<Record<Scale, number>> = {
  major: 0,
  dorian: 2,
  phrygian: 4,
  lydian: 5,
  mixolydian: 7,
  natural_minor: 9,
  aeolian: 9,
  locrian: 11,
  major_pentatonic: 0,
  minor_pentatonic: 9,
  major_blues: 0,
  blues: 9,
  harmonic_minor: 9,
  melodic_minor: 9,
};

const SHARP_NAMES = ['c', 'c#', 'd', 'd#', 'e', 'f', 'f#', 'g', 'g#', 'a', 'a#', 'b'];
const FLAT_NAMES = ['c', 'db', 'd', 'eb', 'e', 'f', 'gb', 'g', 'ab', 'a', 'bb', 'b'];

export interface KeySignature {
  /** VexFlow's key, e.g. `Eb`. */
  vexKey: string;
  /** Black keys are spelled as flats in it. */
  flats: boolean;
}

/** The signature for `keyRoot` (pitch class) in `scale`. */
export function keySignature(keyRoot: number, scale: Scale): KeySignature {
  const down = PARENT[scale];
  if (down === undefined) return { vexKey: 'C', flats: false };
  const major = (((keyRoot - down) % 12) + 12) % 12;
  return { vexKey: MAJOR_KEYS[major]!, flats: FLAT_KEYS.has(major) };
}

/** `pitch` as VexFlow writes it in `sig`: `c#/4` (C4 is 60). */
export function vexPitch(pitch: number, sig: KeySignature): string {
  const names = sig.flats ? FLAT_NAMES : SHARP_NAMES;
  return `${names[pitch % 12]}/${Math.floor(pitch / 12) - 1}`;
}
