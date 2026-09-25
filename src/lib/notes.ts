import type { ScaleKind } from '../bindings/ScaleKind';

/**
 * ⛔ **The twelve pitch-class names, once.**
 *
 * ⚠ **There were four copies and the fourth disagreed.** `Editor.tsx`,
 * `keyboard/keys.ts` and `pianoroll/layout.ts` each had their own array; the
 * session card added a fifth using `C♯` where the other three use `C#`, so a
 * producer's shared card said `C♯ minor` while every surface in their own app
 * said `C# minor`. `/simplify` found it on the one artefact designed to be
 * posted publicly.
 *
 * ⛔ **`#`, not `♯`.** It is what the other three already drew, what a producer
 * types, and what survives a font that has no musical sharp — a card is rendered
 * to a PNG on somebody else's machine and cannot fall back.
 *
 * ⚠ **Sharps, not flats.** Wavelyne has no key-signature model that could decide
 * between `A#` and `Bb`, so it picks one and is consistent rather than guessing
 * per key. A flat spelling would need the model first.
 */
export const PITCH_NAMES = [
  'C',
  'C#',
  'D',
  'D#',
  'E',
  'F',
  'F#',
  'G',
  'G#',
  'A',
  'A#',
  'B',
] as const;

/** The name of a pitch class, 0–11 where 0 is C. ⚠ Wraps, so any integer works. */
export function pitchClassName(pitchClass: number): string {
  const index = ((Math.trunc(pitchClass) % 12) + 12) % 12;
  return PITCH_NAMES[index] ?? 'C';
}

/**
 * ⛔ **A pitch's name, with its octave** — `60` → `C4`, the naming a DAW shows.
 *
 * ⚠ **Middle C is C4**, which is the convention Ableton, Logic and Cubase use.
 * FL and some hardware call it C5; the difference is one line here and a
 * preference later rather than a number sprinkled through the drawing.
 *
 * ⚠ **Once, like the pitch classes above it.** The piano roll's gutter and the
 * virtual keyboard's keys each had a byte-identical copy — and a key labelled
 * one octave off the row it plays is the same defect as `C♯` against `C#`.
 */
export function pitchName(pitch: number): string {
  return `${pitchClassName(pitch)}${Math.floor(pitch / 12) - 1}`;
}

/**
 * ⛔⛔ **THE CATALOGUE KEY FOR EVERY SCALE, AND THE COMPILE-TIME GATE THAT WAS
 * NEARLY LOST.**
 *
 * ▶ The session card used to hold a thirteen-arm `switch` returning English
 * words, ending in `const unreachable: never = kind`. That was wrong about the
 * words — it drew English into a localised app — but **right about the
 * exhaustiveness**: a fourteenth `ScaleKind` in Rust broke the TypeScript build
 * until somebody named it. ⚠ Replacing it with `t(\`editor.kinds.${kind}\`)`
 * fixed the words and silently deleted the gate: a template literal is not
 * checked against anything, so a new kind would have painted the literal string
 * `editor.kinds.wholeTone` at 56px onto a PNG designed to be posted in public.
 *
 * ⛔ **`Record<ScaleKind, string>` keeps both.** A missing variant is a compile
 * error and so is a stray one — the type system as the gate, which this project
 * prefers to a test — and the words still come from the catalogue.
 *
 * ⚠ **Here rather than in `share/drawCard.ts`**, because the piano roll's scale
 * picker names the same thirteen kinds and was building the same keys with a
 * template literal of its own.
 */
export const SCALE_KEYS: Record<ScaleKind, string> = {
  major: 'editor.kinds.major',
  minor: 'editor.kinds.minor',
  harmonicMinor: 'editor.kinds.harmonicMinor',
  melodicMinor: 'editor.kinds.melodicMinor',
  dorian: 'editor.kinds.dorian',
  phrygian: 'editor.kinds.phrygian',
  lydian: 'editor.kinds.lydian',
  mixolydian: 'editor.kinds.mixolydian',
  locrian: 'editor.kinds.locrian',
  pentatonicMajor: 'editor.kinds.pentatonicMajor',
  pentatonicMinor: 'editor.kinds.pentatonicMinor',
  blues: 'editor.kinds.blues',
  chromatic: 'editor.kinds.chromatic',
};

/**
 * ⛔ **Every scale kind, in the order a picker shows them** — [[SCALE_KEYS]]'s
 * own order, so a kind added there is offered without a second list to update.
 */
export const SCALE_KINDS = Object.keys(SCALE_KEYS) as readonly ScaleKind[];
