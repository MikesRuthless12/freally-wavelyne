/**
 * The virtual keyboard's arithmetic and its typing bed.
 *
 * ⛔⛔ **PORTED FROM Freally MIDI Master**, on the owner's instruction,
 * 2026-08-29: *"do the same one as 'Freally MIDI Master' for the virtual
 * keyboard."* The source is that project's `src/components/Keyboard/keys.ts`.
 *
 * ⚠ **Pure, and separate from the component for the same reason the piano
 * roll's `layout.ts` is:** the renderer draws the keys and the pointer handlers
 * hit-test them, and the two agreeing is the difference between a keyboard you
 * can play and one where the note is a few pixels from where it looks.
 *
 * ## ⚠ What was left behind, and why
 *
 * FMM's `typedNote` takes a `chordRow` — its chord mode replaces the home row
 * with scale degrees (its TASK-173). ⛔ Ronin has no chord mode, and porting the
 * parameter would be a branch nothing can ever take. It arrives with the
 * feature, if the feature arrives.
 */

/** Semitones of the white keys within one octave: C D E F G A B. */
export const WHITE_SEMIS = [0, 2, 4, 5, 7, 9, 11] as const;

/**
 * Which white key each black key sits after, within one octave.
 *
 * ⚠ **Index into {@link WHITE_SEMIS}, not a semitone.** A black key is
 * positioned by the gap it straddles, so the geometry needs the white key to its
 * left rather than its own pitch — and the gaps are after C, D, F, G and A,
 * which is what makes the 2-then-3 grouping a piano has.
 */
const BLACK_AFTER_WHITE = [0, 1, 3, 4, 5] as const;

/** The octave spans the keyboard offers. */
export const OCTAVE_RANGES = [3, 5, 7, 9, 10] as const;
export type OctaveRange = (typeof OCTAVE_RANGES)[number];

/** The lowest MIDI note the keyboard can be scrolled to, and the highest. */
export const MIN_START = 0;
export const MAX_NOTE = 127;

/** How far down the board a black key reaches, as a fraction of its height. */
export const BLACK_HEIGHT = 0.62;

/** How wide a black key is, as a share of a white one. */
const BLACK_WIDTH = 0.62;

/**
 * The typing bed, keyed by `KeyboardEvent.code`.
 *
 * ⛔ **`code`, not `key`.** `code` is the physical position, so the bed keeps
 * its piano *shape* on an AZERTY or Dvorak layout instead of scattering the
 * notes to wherever those letters happen to have moved. It is also what makes
 * the bed immune to a held Shift changing `key` from `a` to `A`.
 *
 * ⚠ Home row `A S D F G H J K L ; '` is the white keys, the row above
 * `W E T Y U O P` the black ones, and `Z X C V B N M` the octave below.
 */
export const TYPING_BED: Readonly<Record<string, number>> = {
  // Home row (white keys): A S D F G H J K L ; '
  KeyA: 0,
  KeyS: 2,
  KeyD: 4,
  KeyF: 5,
  KeyG: 7,
  KeyH: 9,
  KeyJ: 11,
  KeyK: 12,
  KeyL: 14,
  Semicolon: 16,
  Quote: 17,
  // Row above (black keys): W E T Y U O P
  KeyW: 1,
  KeyE: 3,
  KeyT: 6,
  KeyY: 8,
  KeyU: 10,
  KeyO: 13,
  KeyP: 15,
  // Bottom row: the octave below, white keys only
  KeyZ: -12,
  KeyX: -10,
  KeyC: -8,
  KeyV: -7,
  KeyB: -5,
  KeyN: -3,
  KeyM: -1,
};

/** One drawn key. `x` and `w` are fractions of the keyboard's width. */
export interface KeyBox {
  readonly note: number;
  readonly x: number;
  readonly w: number;
  readonly black: boolean;
}

/**
 * Every key of a keyboard `octaves` wide starting at `startNote`.
 *
 * ⚠ **White keys first, then black**, which is also paint order: a black key
 * overlaps the two whites it sits between, so it has to be drawn — and
 * hit-tested — after them.
 */
export function layout(startNote: number, octaves: number): KeyBox[] {
  const spans = Math.max(1, octaves);
  const whites = spans * WHITE_SEMIS.length;
  const w = 1 / whites;
  const white: KeyBox[] = [];
  const black: KeyBox[] = [];

  for (let octave = 0; octave < spans; octave += 1) {
    for (let index = 0; index < WHITE_SEMIS.length; index += 1) {
      const note = startNote + octave * 12 + (WHITE_SEMIS[index] ?? 0);
      if (note > MAX_NOTE) continue;
      white.push({ note, x: (octave * WHITE_SEMIS.length + index) * w, w, black: false });
    }
    for (const after of BLACK_AFTER_WHITE) {
      const note = startNote + octave * 12 + (WHITE_SEMIS[after] ?? 0) + 1;
      if (note > MAX_NOTE) continue;
      // Centred on the boundary between the two white keys it straddles.
      const boundary = (octave * WHITE_SEMIS.length + after + 1) * w;
      black.push({
        note,
        x: boundary - (w * BLACK_WIDTH) / 2,
        w: w * BLACK_WIDTH,
        black: true,
      });
    }
  }
  return [...white, ...black];
}

/**
 * Which key is under a point, in fractional coordinates.
 *
 * ⛔ **Black keys are tested first and that is the whole function.** They
 * overlap the white keys either side, so testing in draw order would answer
 * "white" for every press on the top half of a black key — the note a producer
 * sees under the pointer and the note that sounds would differ by a semitone.
 *
 * ⚠ A black key only occupies the **upper** part of the keyboard, which is why
 * `y` is taken: a press near the bottom of the board is always a white key,
 * even directly below a black one.
 */
export function keyAt(keys: readonly KeyBox[], x: number, y: number): KeyBox | null {
  if (y <= BLACK_HEIGHT) {
    for (const key of keys) {
      if (key.black && x >= key.x && x < key.x + key.w) return key;
    }
  }
  for (const key of keys) {
    if (!key.black && x >= key.x && x < key.x + key.w) return key;
  }
  return null;
}

/**
 * Velocity from where in the key's height the pointer is.
 *
 * ⛔ **Down is louder**, which is the way a weighted key behaves and the way
 * every soft keyboard that offers this reads: striking near the pivot is quiet,
 * striking at the tip is loud.
 *
 * ⚠ **Floored at 1 rather than 0.** Zero velocity is note-off in MIDI, so a
 * press at the very top of a key would be a silent note that never releases —
 * and `note_play` clamps to the same floor on the other side of the seam.
 */
export function velocityAt(y: number, height: number): number {
  if (!Number.isFinite(y) || !Number.isFinite(height) || height <= 0) return 100;
  const share = Math.min(1, Math.max(0, y / height));
  return Math.round(1 + share * 126);
}

/**
 * The note a typing-bed key plays, or `null`.
 *
 * ⚠ **`null` for out-of-range rather than clamped.** Clamping would make the top
 * of the bed play the same note several keys running, which reads as a stuck
 * keyboard rather than as the edge of the range.
 */
export function typedNote(code: string, startNote: number): number | null {
  const semis = TYPING_BED[code];
  if (semis === undefined) return null;
  // The bed is centred an octave above the low end, so the bottom row has
  // somewhere to go.
  const note = startNote + 12 + semis;
  return note >= 0 && note <= MAX_NOTE ? note : null;
}

/**
 * Clamp a start note so a keyboard of `octaves` still fits below 127.
 *
 * ⚠ **And snapped to a C.** A keyboard starting on F♯ draws a black key at its
 * left edge with no white key under it, which is not a piano.
 */
export function clampStart(startNote: number, octaves: number): number {
  const highest = MAX_NOTE + 1 - octaves * 12;
  const clamped = Math.min(Math.max(MIN_START, startNote), Math.max(MIN_START, highest));
  return Math.floor(clamped / 12) * 12;
}

/**
 * ⛔ **`60` → `C4`, the naming a DAW shows.**
 *
 * ⚠ **Sharps, never flats.** A key is one physical thing and `C#`/`D♭` are two
 * names for it; a board that showed both would be a board a player has to read
 * twice. Every DAW picks one, and the sharp is the one Ronin's piano roll, its
 * scale highlighting and `Freally MIDI Master`'s keyboard already use — which
 * matters more than the choice itself.
 */
export function noteName(note: number): string {
  const NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
  return `${NAMES[note % 12]}${Math.floor(note / 12) - 1}`;
}
