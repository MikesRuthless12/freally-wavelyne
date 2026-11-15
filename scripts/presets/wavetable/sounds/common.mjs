/**
 * The shared moves every family's recipes are written with: envelopes, a filter's envelope,
 * vibrato, the effects rack, and the eight macros, each from musical intent.
 */

import { Patch } from '../patch.mjs';

export { Patch };

/** The factory tables by name (the selector's labels). */
export const T = {
  saw: 'Saw',
  basic: 'Basic Shapes',
  square: 'Square',
  pulse: 'Pulse Sweep',
  vowel: 'Vowel Sweep',
  formant: 'Formant Sweep',
  additive: 'Additive Morph',
  sync: 'Sync Sweep',
  odd: 'Odd Harmonics',
};

/** Basic Shapes' four frames, by name, as a position. */
export const SHAPE = { sine: 0, triangle: 100 / 3, saw: 200 / 3, square: 100 };

/** The amp envelope (envelope 1), times in ms, sustain in %. */
export function amp(p, a, d, s, r, extra = {}) {
  return p.env(1, { attack: a, decay: d, sustain: s, release: r, ...extra });
}

/**
 * ⛔ A filter's own envelope: envelope `env` (2–4) with its times, moving filter `unit`'s
 * cutoff by `amount` of its sweep.
 */
export function filterEnv(
  p,
  { unit = 1, env = 2, amount, a = 1, d = 300, s = 0, r = 300, vel = 0 },
) {
  p.env(env, { attack: a, decay: d, sustain: s, release: r });
  if (vel) p.v(`env${env}_velocity`, vel);
  return p.mod(`env${env}`, `filter${unit}_cutoff`, amount);
}

/** A pitch envelope: envelope `env` dropping oscillators `oscs` by `semis` over `d` ms. */
export function pitchEnv(p, { env = 3, semis, d = 60, oscs = [1], sub = false }) {
  p.env(env, { attack: 0, decay: d, sustain: 0, release: d });
  const amount = semis / 96;
  for (const n of oscs) p.mod(`env${env}`, `osc${n}_coarse`, amount);
  if (sub) p.mod(`env${env}`, 'sub_coarse', semis / 24);
  return p;
}

/** Vibrato: LFO `lfo` at `rate` Hz, `cents` deep, rising in over `rise` ms. */
export function vibrato(
  p,
  { lfo = 8, rate = 5.5, cents = 18, rise = 400, oscs = [1], delay = 200 },
) {
  p.lfo(lfo, { shape: 'Sine', rate, rise, delay });
  for (const n of oscs) p.mod(`lfo${lfo}`, `osc${n}_coarse`, cents / 100 / 96, { bipolar: false });
  return p;
}

/** A plain LFO, synced or free. */
export function lfo(p, n, { shape = 'Sine', rate, sync, mode, phase, rise, smooth } = {}) {
  const f = {};
  if (shape !== undefined) f.shape = shape;
  if (rate !== undefined) f.rate = rate;
  if (sync !== undefined) f.sync = sync;
  if (mode !== undefined) f.mode = mode;
  if (phase !== undefined) f.phase = phase;
  if (rise !== undefined) f.rise = rise;
  if (smooth !== undefined) f.smooth = smooth;
  return p.lfo(n, f);
}

/** A seeded choice from `list` by `i`. */
export const pick = (list, i) => list[((i % list.length) + list.length) % list.length];

/** `n` evenly from `a` to `b`. */
export const spread = (a, b, n) =>
  Array.from({ length: n }, (_, i) => (n === 1 ? a : a + ((b - a) * i) / (n - 1)));

/** A preset entry. */
export function preset(
  name,
  { family, base, range, type, genre, character, patch, library = false },
) {
  if (!patch.macroList || patch.macroList.length !== 8) {
    throw new Error(`${name}: ${patch.macroList?.length ?? 0} macros, eight wanted`);
  }
  return { name, family, base, range, tags: { type, genre, character }, patch, library };
}
