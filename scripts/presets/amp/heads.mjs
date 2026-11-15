/**
 * ⛔ **The twenty-five heads, as the amp line's two libraries set them** — shared by
 * `amp/amp-head.mjs` (Wavelyne Amp Head) and `amp/guitar-amp.mjs` (Wavelyne Guitar Amp), which
 * run the one engine (`wavelyne_amp::Head`).
 *
 * Each head has a short name for its presets, its family, and two **gain ladders**: where it
 * plays clean, at the edge of breaking up, crunches, drives, leads and gives everything.
 *
 * - `amp`: the Guitar Amp's, as `[input dB, gain pot]` — its Input trim is the guitar's own level,
 *   so a head the pot alone cannot clean up is reached by turning the guitar down, as a player
 *   does;
 * - `head`: the Amp Head's, the gain pot alone (it has no input trim; its Gain is the pot × 48 dB).
 *
 * ⛔ **Read from the gate's own renderer**, on the guitar phrase (a −6 dBFS-peak DI, the engine's
 * half a volt: a hot pickup) through each head's paired cabinet: every head at eight gains, then
 * at six input trims by four gains (the probes in the report), each render's peak over its
 * loudness falling as it distorts (the dry phrase stands 15 dB over; clean is 15 and up, the edge
 * about 13, a crunch 10–11, a drive 8–9, a lead 6–7, full gain 4–5). Each rung is the setting
 * nearest its band, monotonic in gain, at a level the output trim can reach (within 21 dB). A
 * bass head is read on the bass phrase, whose dry crest is 3 dB lower, and its bands with it.
 *
 * ⚠ **The lead and high-gain heads never clean up**: with the guitar 24 dB down and the pot at a
 * fifth they still saturate (measured; the builder's own test says as much — "a high-gain head
 * is already saturated at a tenth by a note a clean one barely warms at full"). So they have no
 * clean, edge or crunch rung, and the jobs that need one are not set on them.
 */

/** The rungs, cleanest first. */
export const RUNGS = ['clean', 'edge', 'crunch', 'drive', 'lead', 'high'];

const _ = null;

/**
 * `[selector name, short name, family, amp ladder, head ladder, home]` — each ladder in rung
 * order; `home` is the rung the head was built for, where the Amp Head's voicings are set.
 */
const TABLE = [
  // prettier-ignore
  ['Fifties Small Combo', 'Fifties Small', 'vintage', [[0, 0.6], [0, 0.75], [0, 1], _, _, _], [0.6, 0.75, 1, _, _, _], 'edge'],
  // prettier-ignore
  ['Fifties Big Combo', 'Fifties Big', 'vintage', [[0, 0.15], [-12, 0.5], [0, 0.3], [0, 0.45], [0, 0.75], _], [0.15, _, 0.3, 0.45, 0.75, _], 'crunch'],
  // prettier-ignore
  ['Sixties Clean', 'Sixties', 'clean', [[0, 0.3], [0, 0.45], [0, 0.6], [0, 0.75], [0, 0.9], _], [0.3, 0.45, 0.6, 0.75, 0.9, _], 'clean'],
  // prettier-ignore
  ['Sixties Big Clean', 'Sixties Big', 'clean', [[0, 0.25], [0, 0.6], [0, 0.75], [0, 0.9], _, _], [0.25, 0.6, 0.75, 0.9, _, _], 'clean'],
  // prettier-ignore
  ['Chime Class A', 'Chime', 'chime', [[0, 0.45], [0, 0.6], [0, 0.75], [0, 0.9], [6, 1], _], [0.45, 0.6, 0.75, 0.9, _, _], 'edge'],
  // prettier-ignore
  ['Chime Bright', 'Chime Bright', 'chime', [[-24, 0.2], [-18, 0.2], [-12, 0.2], [-24, 0.5], [0, 0.3], _], [_, 0.05, _, _, 0.3, _], 'crunch'],
  // prettier-ignore
  ['British Crunch', 'British', 'british', [[0, 0.05], [-6, 0.2], [0, 0.15], [-12, 0.5], [0, 0.6], _], [0.05, _, 0.15, _, 0.6, _], 'crunch'],
  // prettier-ignore
  ['British Lead', 'British Lead', 'lead', [_, _, _, [-24, 0.2], [0, 0.3], [0, 0.75]], [_, _, _, _, 0.3, 0.75], 'lead'],
  // prettier-ignore
  ['British Hot Lead', 'Hot British', 'lead', [_, _, _, _, [-24, 0.2], [0, 0.6]], [_, _, _, _, 0.05, 0.6], 'high'],
  // prettier-ignore
  ['Low Voltage Crunch', 'Low Voltage', 'british', [[0, 0.05], [-24, 0.5], [-6, 0.2], [0, 0.15], [0, 0.45], _], [0.05, _, _, 0.15, 0.45, _], 'crunch'],
  // prettier-ignore
  ['Blues Combo', 'Blues Combo', 'blues', [_, [-24, 0.2], [-18, 0.2], [-12, 0.2], [0, 0.15], _], [_, _, 0.05, _, 0.15, _], 'crunch'],
  // prettier-ignore
  ['Smooth Overdrive', 'Smooth', 'lead', [_, _, _, _, [0, 0.15], [0, 0.6]], [_, _, _, _, 0.15, 0.6], 'lead'],
  // prettier-ignore
  ['Studio Lead', 'Studio', 'lead', [_, _, _, [-24, 0.2], [-18, 0.2], [0, 0.3]], [_, _, _, _, 0.05, 0.3], 'lead'],
  // prettier-ignore
  ['Modern High Gain', 'Modern', 'high gain', [_, _, _, _, [-24, 0.2], [0, 0.75]], [_, _, _, _, 0.05, 0.75], 'high'],
  // prettier-ignore
  ['Modern Metal', 'Modern Metal', 'high gain', [_, _, _, _, [-24, 0.2], [0, 0.75]], [_, _, _, _, 0.05, 0.75], 'high'],
  // prettier-ignore
  ['Saturated Lead', 'Saturated', 'lead', [_, _, _, _, [0, 0.15], [0, 0.6]], [_, _, _, _, 0.15, 0.6], 'lead'],
  // prettier-ignore
  ['Tight Modern', 'Tight Modern', 'high gain', [_, _, _, _, [-24, 0.2], [0, 0.5]], [_, _, _, _, 0.05, 0.5], 'high'],
  // prettier-ignore
  ['Dark Jazz Clean', 'Dark Jazz', 'clean', [[0, 0.45], [0, 0.9], [0, 1], _, _, _], [0.45, 0.9, 1, _, _, _], 'clean'],
  // prettier-ignore
  ['Small Studio Combo', 'Small Studio', 'vintage', [[0, 0.15], [0, 0.3], [0, 0.45], [0, 0.6], [0, 1], _], [0.15, 0.3, 0.45, 0.6, 1, _], 'edge'],
  // prettier-ignore
  ['Garage Combo', 'Garage Combo', 'vintage', [[0, 0.6], [0, 0.75], [0, 0.9], _, _, _], [0.6, 0.75, 0.9, _, _, _], 'crunch'],
  // prettier-ignore
  ['Bright Blues Combo', 'Bright Blues', 'blues', [[0, 0.15], [0, 0.3], [-12, 0.8], [0, 0.45], [0, 0.75], _], [0.15, 0.3, _, 0.45, 0.75, _], 'edge'],
  // prettier-ignore
  ['Vintage Bright Lead', 'Vintage Bright', 'british', [_, _, _, [0, 0.15], [0, 0.6], _], [_, _, _, 0.15, 0.6, _], 'drive'],
  // prettier-ignore
  ['Valve Bass', 'Valve Bass', 'bass', [[0, 0.6], [0, 0.75], [0, 0.9], [6, 1], _, _], [0.6, 0.75, 0.9, _, _, _], 'clean'],
  // prettier-ignore
  ['Big Bass Stack', 'Big Bass', 'bass', [[0, 0.6], [0, 1], [12, 1], _, _, _], [0.6, 1, _, _, _, _], 'clean'],
  // prettier-ignore
  ['Overdriven Bass', 'Overdriven Bass', 'bass', [_, [0, 0.15], [0, 0.3], [0, 1], _, _], [_, 0.15, 0.3, 1, _, _], 'crunch'],
];

/** A ladder in rung order as a map, rung → its setting or `null`. */
const byRung = (ladder) => Object.fromEntries(RUNGS.map((rung, i) => [rung, ladder[i]]));

/**
 * ⛔ Every head: `{ name, short, family, bass, amp: { rung: [input, gain] | null }, head: { rung:
 * gain | null }, home }`.
 */
export const HEADS = TABLE.map(([name, short, family, amp, head, home]) => ({
  name,
  short,
  family,
  bass: family === 'bass',
  amp: byRung(amp),
  head: byRung(head),
  home,
}));
