/**
 * ⛔⛔ **THE PROMO BEAT'S SCORE: every hit and note, on the take's own clock**
 * (TASK-679B; the owner, 2026-11-14: *"ensure that you create a demo video like
 * Freally MIDI Master just got done doing for Wavelyne"*).
 *
 * ▶ MIDI Master's promo beat (its `scripts/promo-beat.py`; the owner,
 * 2026-10-12: *"a promo story or 2 that has a dark trap beat like the one you
 * did for 'Freally Flipcopy' … no sound coming from my vst3/standalone in the
 * promo story"*) wrote its arrangement and its sounds in one Python file. Here
 * the two are split: **this module says when** — each hit, chord and lead note,
 * where the build rises and where the beat drops — and `scripts/promo-beat.py`,
 * run by Blender's Python, **says how it sounds**, synthesising each event of
 * the score it is handed. So the timing, which is what a filmed take is cut to,
 * is held by `scripts/promo-score.test.mjs`, and the synthesis stays Blender's.
 *
 * ▶ The arrangement is MIDI Master's, which the owner heard and kept (its
 * `65d9e0fc`, *"a dark synth lead, on the chords' own notes"*): F minor at 140
 * BPM, i – VI – iv – V with the dark V (C major) for its pull, Flipcopy's kit (a
 * deep 808, a hard kick, metallic hats; owner 2026-10-11).
 *
 * - **The intro**, everything before the build: the dark chord under a filter
 *   that opens across it, the lead in the dark, hats creeping in.
 * - **The build**, the bar before the drop: a riser and a snare roll in
 *   eighths, sixteenths, then thirty-seconds.
 * - **The drop**, on the `drop` mark (the frame the hand presses the story's
 *   key): a crash, the kick and the 808, the half-time clap, rolled hats, the
 *   lead on the chords' own tones — to the end card.
 * - **The end card**, on the `end` mark: the drums stop on a crash, a long 808
 *   on F and the chord ringing out under it.
 *
 * ⚠ Seeded: the same take gets the same beat every time.
 */

/** The tempo the arrangement is written at. */
export const BPM = 140;

/** The four bars, F minor: i – VI – iv – V (the dark V: C major, its E the pull home). */
export const CHORDS = Object.freeze([
  ['F2', 'Ab2', 'C3'],
  ['Db2', 'F2', 'Ab2'],
  ['Bb1', 'Db2', 'F2'],
  ['C2', 'E2', 'G2'],
]);

/** The 808 per bar: `[sixteenth, note, sixteenths, slide to or null]`. */
const BASS = [
  [
    [0, 'F1', 6, null],
    [6, 'F1', 4, null],
    [10, 'Ab1', 4, null],
    [14, 'F1', 2, 'C2'],
  ],
  [
    [0, 'Db1', 7, null],
    [7, 'Db1', 3, null],
    [10, 'Db1', 4, null],
    [14, 'Eb1', 2, null],
  ],
  [
    [0, 'Bb0', 6, null],
    [6, 'Bb0', 4, null],
    [10, 'Db1', 6, null],
  ],
  [
    [0, 'C1', 7, null],
    [7, 'C1', 3, null],
    [10, 'E1', 4, null],
    [14, 'C1', 2, 'F1'],
  ],
];

/** The kick's sixteenths per bar. */
const KICKS = [
  [0, 6, 10],
  [0, 7, 10],
  [0, 6, 10, 13],
  [0, 7, 10],
];

/**
 * The lead, a bar per chord: `[sixteenth, note, sixteenths]`. The 3-3-2 stabs
 * are detached; each bar's tail runs legato into the next. Chord tones, the odd
 * passing ninth, and the C bar's B♭ that makes it a C7.
 */
const MOTIF = [
  [
    [0, 'C5', 2],
    [3, 'Ab4', 2],
    [6, 'G4', 2],
    [8, 'F4', 4],
    [12, 'G4', 2],
    [14, 'Ab4', 2],
  ],
  [
    [0, 'F4', 2],
    [3, 'Ab4', 2],
    [6, 'F4', 2],
    [8, 'Eb4', 4],
    [12, 'Db4', 4],
  ],
  [
    [0, 'Db5', 2],
    [3, 'Bb4', 2],
    [6, 'Ab4', 2],
    [8, 'F4', 4],
    [12, 'Db4', 4],
  ],
  [
    [0, 'E4', 2],
    [3, 'G4', 2],
    [6, 'Bb4', 2],
    [8, 'C5', 4],
    [12, 'Bb4', 2],
    [14, 'G4', 2],
  ],
];

/** A bar's place in the four-bar loop, for bars before the drop (negative) too. */
export const barOf = (k) => ((k % 4) + 4) % 4;

/** A seeded stream of numbers in [0, 1) (mulberry32). */
function seeded(seed) {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** How far a played hit's level strays from the written one, either way. */
export const HUMAN = 0.12;

/**
 * @typedef {'drums' | 'bass' | 'keys' | 'intro' | 'lead'} Bus
 * @typedef {{ bus: Bus, sound: string, at: number, gain: number, pan: number,
 *   notes?: string[], note?: string, slideTo?: string | null, length?: number,
 *   decay?: number, cutoff?: number }} Hit
 * @typedef {{ at: number, note: string, length: number }} LeadNote
 * @typedef {{ bus: Bus, gain: number, notes: LeadNote[] }} Phrase
 */

/**
 * ⛔ **The score for one take.**
 *
 * @param {{ seconds: number, drop: number, end?: number | null, bpm?: number, seed?: number }} take
 * @returns {{ version: 1, bpm: number, seconds: number, drop: number, end: number | null,
 *   sweep: { from: number, to: number, over: number }, hits: Hit[], phrases: Phrase[],
 *   duck: number[] }}
 */
export function promoScore({ seconds, drop, end = null, bpm = BPM, seed = 1404 }) {
  if (!(Number.isFinite(seconds) && seconds > 0)) throw new Error(`a take of ${seconds} s`);
  if (!(Number.isFinite(drop) && drop > 0 && drop < seconds)) {
    throw new Error(`the drop at ${drop} s is not inside the ${seconds} s take`);
  }
  if (!(Number.isFinite(bpm) && bpm > 0)) throw new Error(`a tempo of ${bpm} BPM`);
  const s16 = 60 / bpm / 4;
  const bar = 16 * s16;
  const random = seeded(seed);
  const played = (gain) => gain * (1 + (random() * 2 - 1) * HUMAN);
  const card = end !== null && Number.isFinite(end) && end > drop ? end : null;

  /** @type {Hit[]} */
  const hits = [];
  const hit = (bus, sound, at, gain, pan = 0, more = {}) =>
    hits.push({ bus, sound, at, gain, pan, ...more });
  const pad = (bus, k, at, gain, length, cutoff) =>
    hit(bus, 'pad', at, gain, 0, { notes: [...CHORDS[barOf(k)]], length, cutoff });
  /** The lead over `bars` — each `[bar start, bar]` — as notes. */
  const phrase = (bars) =>
    bars.flatMap(([t0, k]) =>
      MOTIF[barOf(k)].map(([s, note, length]) => ({
        at: t0 + s * s16,
        note,
        length: length * s16,
      })),
    );

  // ── the intro: the pad's filter opening, the lead in the dark, hats creeping in
  const buildAt = drop - bar;
  const first = -Math.ceil(Math.max(buildAt, 0) / bar) - 1;
  const introBars = [];
  for (let k = first; k < -1; k++) {
    pad('intro', k, drop + k * bar, 0.95, bar + 0.25, 900);
    introBars.push([drop + k * bar, k]);
  }
  for (let k = first + 2; k < -1; k++) {
    for (let s = 0; s < 16; s += 2) hit('drums', 'hat', drop + k * bar + s * s16, played(0.2), 0.3);
  }

  // ── the build: the bar before the drop — a snare roll 8ths → 16ths → 32nds
  pad('keys', -1, buildAt, 0.4, bar, 900);
  hit('keys', 'riser', buildAt, 0.6, 0, { length: bar - s16 });
  const roll = [
    ...[0, 2, 4, 6].map((s) => [s, 0.35]),
    ...[8, 9, 10, 11].map((s) => [s, 0.5]),
    ...[0, 1, 2, 3, 4, 5].map((j) => [12 + j * 0.5, 0.65 + 0.04 * j]),
  ];
  for (const [s, gain] of roll) hit('drums', 'snare', buildAt + s * s16, gain, 0.05);
  for (let s = 0; s < 15; s++) {
    hit('drums', 'hat', buildAt + s * s16, played(0.18 + (0.15 * s) / 15), 0.3);
  }

  // ── the drop: on the mark, to the end card
  hit('drums', 'crash', drop, 0.55);
  const stop = card ?? seconds;
  const duck = [];
  const sung = [];
  for (let k = 0; k < Math.ceil((stop - drop) / bar); k++) {
    const t0 = drop + k * bar;
    const inside = (s) => t0 + s * s16 < stop;
    for (const [s, note, length, to] of BASS[barOf(k)]) {
      if (inside(s)) {
        hit('bass', '808', t0 + s * s16, 1, 0, {
          note,
          length: length * s16,
          slideTo: to,
          decay: 1.8,
        });
      }
    }
    for (const s of KICKS[barOf(k)]) {
      if (inside(s)) {
        hit('drums', 'kick', t0 + s * s16, 0.95);
        duck.push(t0 + s * s16);
      }
    }
    if (inside(8)) {
      hit('drums', 'clap', t0 + 8 * s16, 0.72, 0.05); // the half-time backbeat
      hit('drums', 'snare', t0 + 8 * s16, 0.35);
    }
    if (barOf(k) === 3 && inside(15)) hit('drums', 'clap', t0 + 15 * s16, 0.25, -0.1);
    for (let s = 0; s < 16; s += 2)
      if (inside(s)) hit('drums', 'hat', t0 + s * s16, played(0.42), 0.35);
    if (k % 2 === 0) {
      // rolled in 32nds on beat 4 …
      for (let j = 0; j < 8; j++) {
        const s = 12 + j * 0.5;
        if (inside(s)) hit('drums', 'hat', t0 + s * s16, played(0.2 + 0.03 * j), 0.35);
      }
    } else {
      // … in 16th triplets on beat 2
      for (let j = 0; j < 6; j++) {
        const s = 4 + (j * 4) / 6;
        if (inside(s)) hit('drums', 'hatUp', t0 + s * s16, played(0.3), 0.4);
      }
      if (inside(6)) hit('drums', 'openHat', t0 + 6 * s16, 0.3, -0.3);
    }
    if (t0 + bar <= stop) {
      pad('keys', k, t0, 0.32, bar + 0.1, 1100);
      sung.push([t0, k]);
    }
  }

  // ── the end card: a crash, one long 808 on F, the chord ringing out
  if (card !== null) {
    hit('drums', 'crash', card, 0.6);
    hit('drums', 'kick', card, 0.95);
    duck.push(card);
    hit('bass', '808', card, 1, 0, {
      note: 'F1',
      length: Math.max(0.5, seconds - card - 0.2),
      slideTo: null,
      decay: 2.6,
    });
    pad('keys', 0, card, 0.45, Math.max(0.6, seconds - card), 700);
  }

  return {
    version: 1,
    bpm,
    seconds,
    drop,
    end: card,
    // the intro's filter opens from the take's start to the build
    sweep: { from: 420, to: 5200, over: Math.max(buildAt, bar) },
    hits,
    phrases: [
      { bus: 'intro', gain: 0.6, notes: phrase(introBars) },
      { bus: 'lead', gain: 0.42, notes: phrase(sung) },
    ],
    duck,
  };
}

/** The score in a line, for `npm run promo`'s plan. */
export function scoreSaid(score) {
  const bar = (16 * 60) / score.bpm / 4;
  const bars = Math.ceil(((score.end ?? score.seconds) - score.drop) / bar);
  return (
    `${score.bpm} BPM, the build from ${(score.drop - bar).toFixed(2)} s, the drop at ` +
    `${score.drop.toFixed(2)} s, ${bars} bars to ` +
    `${score.end === null ? 'the take’s end' : `the end card at ${score.end.toFixed(2)} s`}, ` +
    `${score.hits.length} hits, ${score.phrases.reduce((n, p) => n + p.notes.length, 0)} lead notes`
  );
}
