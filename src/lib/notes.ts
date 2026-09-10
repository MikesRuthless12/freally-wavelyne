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
