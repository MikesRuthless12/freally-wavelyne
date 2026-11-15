/**
 * What the tables of `scripts/presets/m13d-libraries.mjs` share: a preset row (with the phrase
 * its job is for), a macro, and the device data each echo carries.
 *
 * The cut list (`without`), the seeded dice and base64 are Phase M13b's (`../m13b/row.mjs`).
 */

import { base64 } from '../m13b/row.mjs';

export { base64, dice, knob, without } from '../m13b/row.mjs';

/**
 * ⛔ **One preset**: its name (ours), its tags (type, genre, character — a word or a list each),
 * its quick controls, the controls it sets (every other at its default), the phrase its job is
 * for (`phrase`; `null` is its library's: `crate::factory::gate`'s own phrase) and, where the
 * device keeps what a control cannot hold (a drawn tap pattern, the LFOs' steps), that data as
 * base64.
 */
export const row = (
  name,
  kind,
  genre,
  character,
  macros,
  set,
  { phrase = null, state = null } = {},
) => ({
  name,
  kind,
  genre,
  character,
  macros,
  set,
  phrase,
  state,
});

/**
 * ⛔ **Wavelyne Tape Echo's drawn rhythm** — the state its `load_state` reads
 * (`devices/echo/tape_echo/rhythm.rs`, `Drawn::parse`): up to sixteen taps, each a place in beats
 * from the downbeat (0 … under 8) and a level in decibels. A tap on the downbeat is the dry note
 * itself, heard only as the pattern comes round. ⛔ Refused here what the device would refuse.
 */
export function echoPattern(taps) {
  if (taps.length > 16) throw new Error(`a rhythm of ${taps.length} taps`);
  for (const [at, db] of taps)
    if (!(at >= 0 && at < 8) || !Number.isFinite(db))
      throw new Error(`a rhythm tap at ${at} beats, ${db} dB`);
  const json = { version: 1, taps: taps.map(([at, db]) => ({ at, db })) };
  return base64(new TextEncoder().encode(JSON.stringify(json)));
}

/**
 * ⛔ **Wavelyne Delay's drawn taps and its LFOs' steps** — the state its `load_state` reads
 * (`devices/time/delay/taps.rs`, `parse`): up to sixty-four taps, each a fraction of the line's
 * time (over 0, up to 1), a level in decibels and a pan; and up to four lists of sixteen steps,
 * each a value −1 … 1 (or drawn anew each pass). ⚠ The last tap is the line's own read (its
 * place is the line's time, its pan the line's), so a drawn pattern ends at 1.
 */
export function delayState({ taps = [], steps = [] }) {
  if (taps.length > 64) throw new Error(`${taps.length} taps`);
  for (const [at, db, pan] of taps)
    if (!(at > 0 && at <= 1) || !Number.isFinite(db) || !(pan >= -1 && pan <= 1))
      throw new Error(`a tap at ${at}, ${db} dB, pan ${pan}`);
  if (taps.length > 0 && taps.at(-1)[0] !== 1) throw new Error('a drawn pattern ends at 1');
  if (steps.length > 4 || steps.some((lane) => lane.length > 16))
    throw new Error('four LFOs of sixteen steps at most');
  for (const lane of steps)
    for (const step of lane)
      if (step !== 'random' && !(step >= -1 && step <= 1)) throw new Error(`a step of ${step}`);
  const json = {
    version: 1,
    taps: taps.map(([at, db, pan]) => ({ at, db, pan })),
    ...(steps.length > 0
      ? {
          lfoSteps: steps.map((lane) =>
            lane.map((step) => (step === 'random' ? { random: true } : { value: step })),
          ),
        }
      : {}),
  };
  return base64(new TextEncoder().encode(JSON.stringify(json)));
}
