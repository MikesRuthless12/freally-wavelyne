/**
 * ⛔ **A preset on one of MIDI Master's library instruments** (THE FLAGSHIP STANDARD rule 5:
 * the pinned library, by id, never copied out of it) — played by the Multisample kind, layered
 * with the synth's own oscillators, filters and matrix, so it sounds at least as good as the
 * library's instrument and adds what a synth can: movement, a layer, macros.
 *
 * ⛔ Every such preset's first macro is **Character** (the owner's word, 2026-11-14): one knob
 * through what the library's expansion variants offer — dark to bright, dry to spacious, clean
 * to driven — so one preset reaches what several of its variants are.
 */

import { amp, lfo, Patch, preset } from './common.mjs';
import { drive, reverb, route } from './fxkit.mjs';

/**
 * @param {string} name
 * @param {object} v
 * @param {string} v.family the library family
 * @param {string} v.base the library base type
 * @param {string} v.instrument `factory.<slug>`
 */
export function fromLibrary(name, v) {
  const p = new Patch();
  p.v('voices', v.voices ?? 16);
  if (v.mono) p.v('voice_mode', 'Legato').v('glide', v.glide ?? 40);
  // ⚠ Zones only across the preset's own range (a few semitones past each end): the library's
  // renderer is one at a time, so a zone nobody plays is time the browser waits for.
  const range = v.range ?? [36, 96];
  p.multisample(1, v.instrument, {
    low: v.low ?? Math.max(0, range[0] - 3),
    high: v.high ?? Math.min(127, range[1] + 3),
    step: v.step ?? 6,
    layers: v.layers ?? (v.sustained ? 1 : 2),
    hold: v.hold ?? (v.sustained ? 1.5 : 2.5),
  });
  p.v('osc1_level', 85);
  if (v.sustained) {
    // ⛔ A held note holds: the zone's steady middle loops until the key is let go, then its
    // own release plays.
    p.v('osc1_loop_mode', 'Until Release')
      .v('osc1_loop_start', 30)
      .v('osc1_loop_end', 60)
      .v('osc1_loop_crossfade', 40);
  }
  if (v.semi) p.v('osc1_semi', v.semi);
  // ⚠ The synth layer is always present, at its level (zero leaves it to the Layer macro).
  p.osc(2, {
    table: v.layer ?? 'Saw',
    position: v.layerPos ?? 0,
    level: v.layerLevel ?? 0,
    unison: v.layerUni ?? 1,
    detune: 20,
    octave: v.layerOct ?? 0,
    route: 'Filter 1',
  });
  if (v.sub) p.sub({ shape: 'Sine', octave: -1, level: v.sub, route: 'Direct' });
  if (v.air) p.noise({ type: 'Pink', level: v.air, route: 'Filter 1' });
  p.filter(1, {
    type: v.ftype ?? 'Low Pass 12',
    cutoff: v.cut ?? 6000,
    resonance: v.res ?? 5,
    key_track: 30,
  });
  if (v.oneShot) {
    // ⛔ A hit plays its whole length however short the key: held, then let go.
    amp(p, 0, 100, 100, v.r ?? 1500, { mode: 'One Shot', hold: v.oneShot });
  } else {
    amp(p, v.a ?? 1, v.d ?? 3000, v.s ?? 100, v.r ?? 300);
  }
  // Movement: a slow sway on the tone (or a tremolo where the instrument has one).
  lfo(p, 1, { shape: 'Sine', rate: v.moveRate ?? 4.5 });
  const moveTo = v.tremolo ? 'osc1_level' : 'filter1_cutoff';
  if (v.tremolo) p.mod('lfo1', 'osc1_level', v.tremolo);
  const rv = reverb(p, { mix: v.space ?? 14 });
  const dr = drive(p, { mix: 0 });
  p.macro(
    1,
    'Character',
    [
      ['filter1_cutoff', 0.32],
      route(p, rv, ['mix', 'wet', 'dry_wet'], 0.3),
      route(p, dr, ['mix', 'wet', 'dry_wet'], 0.3),
    ],
    v.character ?? 25,
  );
  p.macro(
    2,
    'Tone',
    [
      ['filter1_cutoff', 0.25],
      ['filter1_resonance', 0.1],
    ],
    0,
  );
  p.macro(3, 'Layer', [['osc2_level', 0.5]], 0);
  p.macro(
    4,
    v.tremolo ? 'Tremolo' : 'Movement',
    [{ aux: ['lfo1', moveTo, v.tremolo ? 0.3 : 0.08] }],
    0,
  );
  p.macro(5, 'Attack', [['env1_attack', 0.25]], 0);
  p.macro(6, 'Release', [['env1_release', 0.3]], 0);
  p.macro(7, 'Drive', [route(p, dr, ['mix', 'wet', 'dry_wet'], 0.7)], 0);
  p.macro(8, 'Space', [route(p, rv, ['mix', 'wet', 'dry_wet'], 0.45)], 0);
  if (v.extra) v.extra(p);
  return preset(name, {
    family: v.family,
    base: v.base,
    range: v.range ?? [36, 96],
    type: v.type,
    genre: v.genre,
    character: v.characterTags,
    patch: p,
  });
}
