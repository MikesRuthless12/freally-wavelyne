/**
 * ⛔ **How long the count-in is** — owner's requirement, TASK-045H.
 *
 * **Owner, 2026-08-26:** *"it shouldn't have a count in delay unless you have
 * it on in the Settings modal"*, and *"you should be able to have it count in
 * by 3-5 seconds or 1-4 bars"*. Off is the default: Record means record, on the
 * press. A count-in is a thing a producer asks for, not a thing that happens to
 * them.
 *
 * ⛔ **This list IS the specification**, which is why it is written out rather
 * than generated from a range — a range would quietly grow a two-second option
 * the next time somebody adjusted a bound.
 *
 * ⚠ **Its own module, and that is not tidiness.** Two things need it and they
 * must not disagree: `state/preferences` validates what a preferences file may
 * name, and `components/settings/RecordingSection` draws the picker. When the
 * list lived in the component, preferences carried a second hand-maintained
 * copy of the ids — and two copies drift, which here would mean a picker
 * offering a value the parser silently threw away. Preferences is also read at
 * startup, so it must not pull React in behind it.
 *
 * ⚠ **Seconds and bars are one mechanism.** The mode and the amount travel to
 * the engine as one choice — `wavelyne_audio::transport::CountIn` — and
 * `Transport::record` turns it into a distance at the moment Record is pressed,
 * which is the only moment the tempo and the position are both known. Two
 * mechanisms would be two answers to "how long is the count-in".
 *
 * ⛔ **Nothing on this side resolves it, and that is the fix.** The seam used
 * to compute a distance in subticks when this picker changed, against whatever
 * project happened to be open — so the count-in was wrong for every project but
 * the one that was open when it was chosen.
 */

/** One choice in the picker. */
export interface CountInChoice {
  /** What a preferences file stores. ⚠ One field, not a mode and an amount. */
  readonly id: string;
  /** `off`, `seconds` or `bars`, as Rust reads it. */
  readonly mode: string;
  /** How many of them. */
  readonly amount: number;
}

/** ⛔ Off, 3–5 seconds, or 1–4 bars. The owner's list, exactly. */
export const COUNT_IN_CHOICES: readonly CountInChoice[] = [
  { id: 'off', mode: 'off', amount: 0 },
  { id: 'seconds-3', mode: 'seconds', amount: 3 },
  { id: 'seconds-4', mode: 'seconds', amount: 4 },
  { id: 'seconds-5', mode: 'seconds', amount: 5 },
  { id: 'bars-1', mode: 'bars', amount: 1 },
  { id: 'bars-2', mode: 'bars', amount: 2 },
  { id: 'bars-3', mode: 'bars', amount: 3 },
  { id: 'bars-4', mode: 'bars', amount: 4 },
];

/** Off, which is the default and the first entry. */
export const NO_COUNT_IN: CountInChoice = COUNT_IN_CHOICES[0] as CountInChoice;

/**
 * The choice a stored id names.
 *
 * ⛔ **Falls back to off rather than to anything else.** A hand-edited
 * `"countIn": "bars-97"` must not reach the engine as a ninety-seven-bar
 * count-in — the transport would bound it, but nothing in the interface could
 * explain what happened.
 */
export function countInFor(id: string): CountInChoice {
  return COUNT_IN_CHOICES.find((choice) => choice.id === id) ?? NO_COUNT_IN;
}

/** Whether a preferences file's value is one this build offers. */
export function isCountInId(value: unknown): value is string {
  return typeof value === 'string' && COUNT_IN_CHOICES.some((choice) => choice.id === value);
}
