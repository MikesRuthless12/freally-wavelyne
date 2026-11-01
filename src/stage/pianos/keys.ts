/**
 * The 88 keys, where they are (PRD § 9 *3D Stage Specification*). Pure: every
 * piano model shares this keyboard, and the stage, the labels and the hands
 * (from Phase 2) all read the same layout.
 *
 * Units are metres; x = 0 is the centre of the keyboard, +x to the player's
 * right. The white key pitch is 23.5 mm (a 22.5 mm key and a 1 mm gap), so the
 * 52 whites span 1.222 m. Black keys sit on equal slots: the C–E group (3
 * whites) is divided into 5, C♯ and D♯ at 0.9 w and 2.1 w from C's left edge;
 * the F–B group (4 whites) into 7, F♯, G♯, A♯ at 0.857 w, 2.0 w and 3.143 w
 * from F's left edge.
 */

import type { PartKind } from '../../bindings/score';

/** A0 and C8. */
export const LOWEST = 21;
export const HIGHEST = 108;

/** The white key pitch, gap included. */
export const WHITE_PITCH = 0.0235;
/** A white key's own width; the rest of the pitch is the gap. */
export const WHITE_WIDTH = 0.0225;
/** Visible white key length, front to fallboard. */
export const WHITE_LENGTH = 0.15;
/** The white key's front face, where its label is printed. */
export const WHITE_FRONT = 0.012;
export const BLACK_WIDTH = 0.0125;
export const BLACK_LENGTH = 0.095;
/** How far a black key's top stands above the white keytops. */
export const BLACK_RISE = 0.012;
/** The white keytops' height above the floor. */
export const KEYTOP_HEIGHT = 0.72;
/** How far a key dips at its front edge when pressed. */
export const KEY_DIP = 0.01;
/** The balance rail a key pivots on, this far behind the white keys' front edge. */
export const PIVOT_DEPTH = 0.23;
/**
 * A key's name fills its front face: 21 × 11 mm on a white key, 11.8 × 10.5 mm on
 * a black key's front above the whites. ▶ Owner, 2026-10-12: *"you cannot see the
 * labels for the note names very clearly … it's small to the naked eye"* — so not
 * the PRD's 18 × 9 mm label area, but as much of each front as the key has.
 */
export const WHITE_LABEL = { width: 0.021, height: 0.011 } as const;
export const BLACK_LABEL = { width: 0.0118, height: 0.0105 } as const;
/** Where a black key's front stands: behind the white keys' front edge. */
export const BLACK_FRONT_Z = -(WHITE_LENGTH - BLACK_LENGTH);

/** The angle a key turns on its balance rail when its front is `dip` metres down. */
export const pivotAngle = (dip: number) => Math.asin(dip / PIVOT_DEPTH);

/** Each pitch class: whether it is black, and its centre from its group's left edge in white pitches. */
const PITCH_CLASS: { black: boolean; white?: number; offset?: number }[] = [
  { black: false, white: 0 }, // C
  { black: true, offset: 0.9 }, // C♯ (from C)
  { black: false, white: 1 }, // D
  { black: true, offset: 2.1 }, // D♯ (from C)
  { black: false, white: 2 }, // E
  { black: false, white: 3 }, // F
  { black: true, offset: 3 + 0.857 }, // F♯ (from C: F's left edge is 3 w)
  { black: false, white: 4 }, // G
  { black: true, offset: 3 + 2.0 }, // G♯
  { black: false, white: 5 }, // A
  { black: true, offset: 3 + 3.143 }, // A♯
  { black: false, white: 6 }, // B
];

export interface KeyPlace {
  pitch: number;
  black: boolean;
  /** Centre of the key, metres. */
  x: number;
  width: number;
  length: number;
  /** The index among the white keys (0 = A0), for whites only. */
  whiteIndex: number | null;
}

export const isBlack = (pitch: number) => PITCH_CLASS[((pitch % 12) + 12) % 12]!.black;

/** How many whites lie below C of `pitch`'s octave, measured from C-1 (pitch 0). */
const whitesBefore = (pitch: number) => {
  const octave = Math.floor(pitch / 12);
  return octave * 7;
};

/** The left edge of the keyboard in "whites from C-1" units: A0 is the 5th white of octave 1. */
const FIRST_WHITE = whitesBefore(LOWEST) + (PITCH_CLASS[LOWEST % 12]!.white ?? 0);

/** Number of white keys on the keyboard. */
export const WHITE_COUNT = Array.from(
  { length: HIGHEST - LOWEST + 1 },
  (_, i) => LOWEST + i,
).filter((p) => !isBlack(p)).length;

/** The keyboard's width, white edge to white edge. */
export const KEYBOARD_WIDTH = WHITE_COUNT * WHITE_PITCH;

/** Where the key with `pitch` is. Throws outside A0–C8. */
export function place(pitch: number): KeyPlace {
  if (!Number.isInteger(pitch) || pitch < LOWEST || pitch > HIGHEST) {
    throw new RangeError(`pitch ${pitch} is not on an 88-key keyboard`);
  }
  const pc = PITCH_CLASS[pitch % 12]!;
  const groupLeft = whitesBefore(pitch) - FIRST_WHITE; // C's left edge, in whites from A0's left edge
  const centreInWhites = pc.black
    ? groupLeft + (pc.offset ?? 0)
    : groupLeft + (pc.white ?? 0) + 0.5;
  const x = centreInWhites * WHITE_PITCH - KEYBOARD_WIDTH / 2;
  return {
    pitch,
    black: pc.black,
    x,
    width: pc.black ? BLACK_WIDTH : WHITE_WIDTH,
    length: pc.black ? BLACK_LENGTH : WHITE_LENGTH,
    whiteIndex: pc.black ? null : groupLeft + (pc.white ?? 0),
  };
}

/** Every key, A0 to C8. */
export function keyboard(): KeyPlace[] {
  return Array.from({ length: HIGHEST - LOWEST + 1 }, (_, i) => place(LOWEST + i));
}

/** Every white key's pitch, A0 first: the `whiteIndex`th is `WHITE_PITCHES[whiteIndex]`. */
export const WHITE_PITCHES: readonly number[] = keyboard()
  .filter((key) => !key.black)
  .map((key) => key.pitch);

/** The name printed on a key's front: C4 for 60 (MIDI Master's convention), with ♯ for blacks. */
export function keyName(pitch: number): string {
  const names = ['C', 'C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B'];
  return `${names[pitch % 12]}${Math.floor(pitch / 12) - 1}`;
}

/**
 * Key motion (PRD FR-011): a key goes down when its note starts, over an attack
 * of 12–20 ms (the harder the note, the quicker), and comes up over 35 ms when
 * it ends. Times are milliseconds.
 */
export const RELEASE_MS = 35;
/** A key struck again comes up for at least this long between the two notes. */
export const RESTRIKE_GAP_MS = 25;

/** The attack for a MIDI velocity (1–127): 20 ms at the softest, 12 ms at the hardest. */
export const attackMs = (velocity: number) => 20 - (8 * Math.min(127, Math.max(1, velocity))) / 127;

/** A note as the keys see it: when it starts and ends (ms; `end` is Infinity while held). */
export interface KeyNote {
  start: number;
  end: number;
  velocity: number;
  /**
   * The song's part it belongs to, for the tinted keys (FR-019).
   * ⚠ `| undefined` because a live note's is copied across as it is, absent or not
   * (`NoteIndex.add`), and Wavelyne checks optional fields exactly (`exactOptionalPropertyTypes`).
   */
  part?: PartKind | undefined;
}

const smooth = (x: number) => x * x * (3 - 2 * x);

/** How far down (0 up – 1 down) `note`'s key is at `now`. */
export function pressAt(note: KeyNote, now: number): number {
  if (now < note.start) return 0;
  const attack = attackMs(note.velocity);
  // How far the attack got before the note ended (a very short note never quite lands).
  const reached = smooth(Math.min(1, (Math.min(now, note.end) - note.start) / attack));
  if (now < note.end) return reached;
  return reached * (1 - smooth(Math.min(1, (now - note.end) / RELEASE_MS)));
}
