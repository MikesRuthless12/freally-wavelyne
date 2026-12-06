#!/usr/bin/env node
/**
 * ⛔⛔ **THE LOW-END PAIR'S FACTORY LIBRARIES, AUTHORED HERE** — TASK-612 (PRD FR-195–FR-197;
 * `build-prompts-guide.md` § F-48).
 *
 * Every preset below is a setting of Wavelyne Sub's or Wavelyne Width's own controls, written by
 * hand for a job a producer has — an 808 that needs weight, a pad that needs air — and named by
 * us. ⛔ None is a copy of another product's preset, by its settings or by its name, and none
 * holds a sound from anywhere: the devices make what they make from the track they sit on. So
 * every one's provenance is `code:wavelyne-authored`.
 *
 * This writes `crates/wavelyne-dsp/presets/{sub,width,pair}.toml`, which the product reads
 * (`wavelyne_dsp::factory`); the gate (`factory::gate`, `tests/the_preset_gate.rs`) renders every
 * one through its category's phrase and refuses a clip, a level outside its window, a near-copy,
 * a missing tag or macro, a mark of somebody else's in its name, and any other provenance.
 *
 * Usage: `node scripts/presets/lowend-library.mjs` (then run the gate).
 */

import { writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { ROOT } from '../lib/files.mjs';

const PROVENANCE = 'code:wavelyne-authored';

/** A preset row: name, its tags (type, genre, character), its macros, its settings. */
const row = (name, kind, genre, character, macros, set) => ({
  name,
  kind,
  genre,
  character,
  macros,
  set,
});

// ── Wavelyne Sub ───────────────────────────────────────────────────────────────────────────────
// ⚠ Every control left out is its default: Sub 1 on (tracking, −6 dB, 1 ms attack, 400 ms decay,
// aligned), Sub 2 off, Tone and Steady at nothing, Blend 100 %, the detector 20–400 Hz, the
// crossover 120 Hz, Balanced.
const DEPTH = { label: 'Depth', param: 'sub1_gain' };
const OCTAVE = { label: 'Octave', param: 'sub2_gain' };
const GRIT = { label: 'Grit', param: 'tone' };
const EVEN = { label: 'Even', param: 'steady' };
const RING = { label: 'Ring', param: 'decay' };
const MIX = { label: 'Mix', param: 'blend' };

const SUB = [
  // 808s
  row('Sub Weight', 'sub bass', 'trap', 'deep', [DEPTH, RING], {
    sub1_gain: -6,
    decay: 900,
    tone: 15,
    steady: 20,
    output: -2,
  }),
  row('Sub Long Tail', 'sub bass', 'trap', 'sustained', [DEPTH, RING], {
    sub1_gain: -4,
    decay: 2500,
    output: -3.5,
  }),
  row('Sub Small Speaker', 'sub bass', 'hip-hop', 'audible', [GRIT, DEPTH], {
    sub1_gain: -8,
    tone: 55,
    character: 3,
    output: -1,
  }),
  row('Sub Glide Lock', 'sub bass', 'drill', 'locked', [DEPTH, RING], {
    sub1_gain: -3,
    attack: 0.5,
    decay: 1200,
    tone: 20,
    character: 2,
    steady: 30,
    output: -3.5,
  }),
  row('Sub Short Knock', 'sub bass', 'trap', 'tight', [DEPTH, EVEN], {
    sub1_gain: -5,
    decay: 180,
    steady: 35,
  }),
  row('Sub Even Notes', 'sub bass', 'trap', 'steady', [EVEN, DEPTH], {
    sub1_gain: -10,
    steady: 70,
  }),
  row('Sub Octave Under', 'sub bass', 'trap', 'huge', [OCTAVE, DEPTH], {
    sub2_on: 1,
    sub2_freq: 30,
    sub2_gain: -10,
    quality: 0,
    output: -2,
  }),
  row('Sub Grit', 'sub bass', 'drill', 'distorted', [GRIT, DEPTH], {
    tone: 45,
    character: 2,
    oversample: 1,
    sub1_gain: -9,
    output: -1.5,
  }),
  // Kicks
  row('Kick Body 45', 'kick', 'house', 'round', [DEPTH, RING], {
    sub1_mode: 1,
    sub1_freq: 45,
    decay: 220,
  }),
  row('Kick Body 52', 'kick', 'techno', 'punchy', [DEPTH, RING], {
    sub1_mode: 1,
    sub1_freq: 52,
    decay: 140,
    sub1_gain: -4,
    output: -2,
  }),
  row('Kick Replace Low', 'kick', 'edm', 'clean', [DEPTH, RING], {
    sub1_mode: 1,
    sub1_freq: 48,
    decay: 250,
    sub1_gain: 0,
    low_mute: 1,
  }),
  row('Kick Room Tail', 'kick', 'hip-hop', 'roomy', [RING, GRIT], {
    sub1_mode: 1,
    sub1_freq: 42,
    decay: 600,
    tone: 10,
    character: 1,
  }),
  row('Kick Short Sub', 'kick', 'drum and bass', 'tight', [DEPTH, EVEN], {
    sub1_mode: 1,
    sub1_freq: 58,
    decay: 90,
    steady: 30,
  }),
  row('Kick Knock Up', 'kick', 'hip-hop', 'knocking', [GRIT, RING], {
    sub1_mode: 1,
    sub1_freq: 50,
    decay: 200,
    tone: 40,
    character: 3,
  }),
  // Bass instruments
  row('Bass DI Deepen', 'bass', 'rock', 'natural', [DEPTH, RING], {
    sub1_gain: -10,
    decay: 300,
    low_pass: 250,
    tone: 20,
    character: 1,
  }),
  row('Bass Even Fingers', 'bass', 'funk', 'even', [EVEN, DEPTH], { steady: 60, sub1_gain: -16 }),
  row('Bass Octave Pad', 'bass', 'pop', 'smooth', [OCTAVE, MIX], {
    sub1_on: 0,
    sub2_on: 1,
    sub2_freq: 45,
    sub2_gain: -8,
    smooth: 60,
  }),
  row('Bass Muddy Rebuild', 'bass', 'live', 'rebuilt', [DEPTH, OCTAVE], {
    low_mute: 1,
    sub1_gain: -4,
    sub2_on: 1,
    sub2_gain: -12,
    crossover: 100,
  }),
  row('Bass Warm Tape', 'bass', 'soul', 'warm', [GRIT, DEPTH], {
    tone: 35,
    character: 1,
    sub1_gain: -12,
  }),
  row('Bass Phone Reach', 'bass', 'pop', 'audible', [GRIT], {
    sub1_on: 0,
    tone: 70,
    character: 3,
    output: 1,
  }),
  row('Synth Bass Layer', 'bass', 'synthwave', 'solid', [DEPTH, RING], {
    sub1_gain: -6,
    attack: 0.3,
    decay: 150,
  }),
  row('Synth Bass Fifth Below', 'bass', 'cinematic', 'wide', [OCTAVE, DEPTH], {
    sub2_on: 1,
    shift: -7,
    sub2_freq: 40,
    sub2_gain: -12,
    quality: 0,
    output: -2,
  }),
  row('Reese Foundation', 'bass', 'drum and bass', 'focused', [DEPTH, EVEN], {
    sub1_gain: -2,
    low_mute: 1,
    crossover: 140,
    steady: 30,
    output: 3,
  }),
  row('Upright Bloom', 'bass', 'jazz', 'woody', [RING, GRIT], {
    decay: 700,
    sub1_gain: -16,
    sub2_on: 1,
    sub2_gain: -10,
    smooth: 70,
    steady: 30,
  }),
  // Genres
  row('Trap Floor', 'sub bass', 'trap', 'heavy', [DEPTH, EVEN], {
    sub1_gain: -4,
    decay: 1800,
    steady: 55,
    tone: 10,
    character: 3,
    sub2_on: 1,
    sub2_gain: -12,
    output: -4,
  }),
  row('Drill Slide Sub', 'sub bass', 'drill', 'gliding', [DEPTH, GRIT], {
    attack: 0.2,
    decay: 1400,
    tone: 25,
    character: 2,
    sub1_gain: -7,
    output: -2,
  }),
  row('House Pump Low', 'bass', 'house', 'bouncy', [EVEN, RING], {
    decay: 250,
    steady: 70,
    sub1_gain: -6,
  }),
  row('Techno Rumble', 'bass', 'techno', 'rumbling', [OCTAVE, RING], {
    sub2_on: 1,
    smooth: 80,
    sub2_gain: -8,
    decay: 500,
    sub1_gain: -14,
  }),
  row('DnB Sub Line', 'bass', 'drum and bass', 'clean', [DEPTH, RING], {
    sub1_gain: 0,
    low_mute: 1,
    crossover: 150,
    attack: 0.5,
    decay: 250,
  }),
  row('Dubstep Weight', 'bass', 'dubstep', 'massive', [OCTAVE, GRIT], {
    sub1_gain: -3,
    sub2_on: 1,
    shift: -24,
    sub2_freq: 25,
    sub2_gain: -16,
    tone: 30,
    character: 3,
    output: -1,
  }),
  row('Hip-Hop Boom', 'sub bass', 'hip-hop', 'booming', [DEPTH, GRIT], {
    sub1_gain: -5,
    decay: 1100,
    tone: 30,
    character: 1,
    sub2_on: 1,
    sub2_gain: -16,
    output: -3,
  }),
  row('Reggaeton Low', 'kick', 'reggaeton', 'bright', [DEPTH, RING], {
    sub1_mode: 1,
    sub1_freq: 61,
    decay: 300,
    sub1_gain: -8,
  }),
  row('Afrobeats Bottom', 'bass', 'afrobeats', 'warm', [EVEN, GRIT], {
    sub1_gain: -7,
    steady: 65,
    tone: 20,
    character: 2,
  }),
  row('Lo-Fi Warmth', 'bass', 'lo-fi', 'dusty', [GRIT, DEPTH], {
    tone: 50,
    character: 1,
    sub1_gain: -12,
    low_pass: 200,
    output: -1,
  }),
  // Buses and masters
  row('Bus Low Glue', 'bus', 'any', 'glued', [EVEN], { sub1_on: 0, steady: 35 }),
  row('Master Low Even', 'master', 'any', 'subtle', [EVEN, GRIT], {
    sub1_on: 0,
    steady: 15,
    tone: 22,
    character: 1,
  }),
  row('Parallel Sub Blend', 'bus', 'any', 'blended', [MIX, DEPTH], {
    blend: 40,
    sub1_gain: 6,
    sub2_on: 1,
    sub2_gain: -6,
    decay: 1500,
    tone: 40,
    character: 1,
    output: -2,
  }),
  row('Low-End Rebuild', 'bass', 'mix fix', 'rebuilt', [DEPTH, OCTAVE], {
    low_mute: 1,
    sub1_gain: 0,
    sub2_on: 1,
    sub2_gain: -8,
  }),
  row('Gentle Lift', 'bass', 'any', 'subtle', [DEPTH], { sub1_gain: -18 }),
  row('Heavy Lift', 'bass', 'any', 'heavy', [DEPTH, OCTAVE], {
    sub1_gain: -2,
    sub2_on: 1,
    sub2_gain: -6,
    output: -3.5,
  }),
  row('Stereo Octave Spread', 'synth', 'electronic', 'wide', [OCTAVE, MIX], {
    sub1_on: 0,
    sub2_on: 1,
    stereo: 1,
    sub2_gain: -6,
  }),
  row('Fixed E Sub', 'kick', 'any', 'tuned', [DEPTH, RING], {
    sub1_mode: 1,
    sub1_freq: 41.2,
    decay: 200,
    attack: 3,
    sub1_gain: -2,
    steady: 40,
  }),
  row('Fixed G Sub', 'kick', 'any', 'tuned', [DEPTH, RING], {
    sub1_mode: 1,
    sub1_freq: 49,
    decay: 800,
    sub1_gain: -10,
    tone: 18,
  }),
  row('Fixed A Sub', 'kick', 'any', 'tuned', [DEPTH, RING], {
    sub1_mode: 1,
    sub1_freq: 55,
    decay: 120,
    sub1_gain: -3,
    steady: 20,
    output: -2,
  }),
  row('Fixed C Sub', 'kick', 'any', 'tuned', [DEPTH, RING], {
    sub1_mode: 1,
    sub1_freq: 65.4,
    decay: 260,
    sub1_gain: -7,
  }),
  // Sound design
  row('Impact Sub Drop', 'fx', 'cinematic', 'dramatic', [RING, OCTAVE], {
    decay: 3500,
    sub1_gain: -4,
    sub2_on: 1,
    shift: -24,
    sub2_freq: 25,
    smooth: 50,
    sub2_gain: -4,
    tone: 25,
    character: 1,
    output: -5,
  }),
  row('Cinematic Rumble', 'fx', 'cinematic', 'dark', [OCTAVE, RING], {
    sub1_on: 0,
    sub2_on: 1,
    smooth: 90,
    sub2_width: 2.5,
    sub2_gain: -6,
  }),
  row('Transistor Fuzz Low', 'fx', 'rock', 'fuzzy', [GRIT], {
    sub1_on: 0,
    tone: 85,
    character: 2,
    oversample: 1,
    output: -2,
  }),
  row('Rectified Octave Up', 'fx', 'electronic', 'buzzy', [GRIT], {
    sub1_on: 0,
    tone: 90,
    character: 3,
    output: 4,
  }),
  row('Light Live Octave', 'bass', 'live', 'immediate', [OCTAVE, DEPTH], {
    quality: 2,
    sub2_on: 1,
    smooth: 0,
    sub2_gain: -10,
    sub1_gain: -12,
  }),
];

// ── Wavelyne Width ─────────────────────────────────────────────────────────────────────────────
// ⚠ Defaults: Low 0 %, Mid 100 %, High 100 %, Strength 4, crossovers 120 Hz and 8 kHz.
// ⛔⛔ No live patent (the owner, 2026-12-05; US 8,391,498 B2): Crossover 1 is 40–150 Hz and
// Crossover 2 6–16 kHz, so no preset holds the lows back from the widening between 150 Hz and
// 6 kHz. Every split below was moved to those ranges that day (a preset written with 500 Hz is
// 150 now, one with 2 kHz is 6 kHz).
const LOWW = { label: 'Low', param: 'low_width' };
const MIDW = { label: 'Mid', param: 'mid_width' };
const HIGHW = { label: 'High', param: 'high_width' };
const STRENGTH = { label: 'Strength', param: 'strength' };
const W = (low, mid, high, extra = {}) => ({
  low_width: low,
  mid_width: mid,
  high_width: high,
  ...extra,
});

const WIDTH = [
  row('Pad Wide Air', 'pad', 'ambient', 'airy', [HIGHW, MIDW], W(0, 120, 190)),
  row('Pad Huge', 'pad', 'cinematic', 'huge', [MIDW, HIGHW], W(0, 180, 200, { level_match: 1 })),
  row('Pad Soft Spread', 'pad', 'lo-fi', 'soft', [MIDW, STRENGTH], W(0, 70, 90, { strength: 3 })),
  row('Keys Room', 'keys', 'pop', 'roomy', [MIDW, HIGHW], W(0, 90, 60, { strength: 5 })),
  row('Keys Glossy Top', 'keys', 'r&b', 'glossy', [HIGHW], W(0, 40, 160)),
  row(
    'Pluck Shimmer',
    'pluck',
    'edm',
    'bright',
    [HIGHW, STRENGTH],
    W(0, 60, 200, { strength: 3, crossover2: 6_000 }),
  ),
  row('Pluck Narrow Focus', 'pluck', 'house', 'focused', [MIDW], W(0, 40, 50)),
  row('Lead Gentle', 'lead', 'pop', 'gentle', [MIDW, HIGHW], W(0, 30, 120, { strength: 4 })),
  row('Lead Wall', 'lead', 'trance', 'big', [MIDW, HIGHW], W(0, 160, 160, { level_match: 1 })),
  row(
    'Vocal Doubled Feel',
    'vocal',
    'pop',
    'doubled',
    [MIDW, STRENGTH],
    W(0, 60, 70, { strength: 6, crossover1: 150 }),
  ),
  row('Vocal Air Only', 'vocal', 'r&b', 'airy', [HIGHW], W(0, 0, 140, { crossover2: 6_000 })),
  row(
    'Backing Vocals Wide',
    'vocal',
    'gospel',
    'wide',
    [MIDW, HIGHW],
    W(0, 150, 170, { strength: 5, level_match: 1 }),
  ),
  row(
    'Guitar Stereo Lift',
    'guitar',
    'rock',
    'lifted',
    [MIDW, STRENGTH],
    W(0, 110, 100, { strength: 6 }),
  ),
  row(
    'Guitar Acoustic Space',
    'guitar',
    'folk',
    'natural',
    [MIDW, HIGHW],
    W(0, 80, 120, { crossover1: 150 }),
  ),
  row(
    'Strings Section',
    'strings',
    'cinematic',
    'wide',
    [MIDW, HIGHW],
    W(0, 140, 120, { crossover1: 150 }),
  ),
  row('Brass Spread', 'brass', 'funk', 'bold', [MIDW], W(0, 100, 40, { strength: 4.5 })),
  row(
    'Drum Overheads Open',
    'drums',
    'rock',
    'open',
    [HIGHW],
    W(0, 30, 130, { crossover2: 6_000 }),
  ),
  row(
    'Hats Wide',
    'drums',
    'trap',
    'wide',
    [HIGHW, STRENGTH],
    W(0, 0, 200, { crossover2: 7_000, strength: 2 }),
  ),
  row(
    'Percussion Scatter',
    'drums',
    'afrobeats',
    'scattered',
    [MIDW, HIGHW],
    W(0, 120, 150, { strength: 7, level_match: 1 }),
  ),
  row(
    'Room Mics Bigger',
    'drums',
    'live',
    'roomy',
    [MIDW, HIGHW],
    W(20, 90, 90, { strength: 6, crossover1: 150 }),
  ),
  row(
    'Synth Arp Width',
    'synth',
    'synthwave',
    'moving',
    [MIDW, HIGHW],
    W(0, 130, 110, { strength: 3.5 }),
  ),
  row(
    'Synth Stab Wide',
    'synth',
    'house',
    'punchy',
    [MIDW, STRENGTH],
    W(0, 90, 140, { strength: 2.5 }),
  ),
  row(
    'Supersaw Wider',
    'synth',
    'edm',
    'huge',
    [MIDW, HIGHW],
    W(0, 200, 180, { level_match: 1, strength: 5 }),
  ),
  row(
    'Bass Top Width',
    'bass',
    'dubstep',
    'wide',
    [MIDW, HIGHW],
    W(0, 120, 160, { crossover1: 150, strength: 3 }),
  ),
  row(
    'Reese Top Spread',
    'bass',
    'drum and bass',
    'wide',
    [MIDW, HIGHW],
    W(0, 90, 120, { crossover1: 150, strength: 2 }),
  ),
  row('Sub Top Only', 'sub bass', 'trap', 'focused', [MIDW], W(0, 70, 30, { crossover1: 150 })),
  row('Mix Bus Subtle', 'bus', 'any', 'subtle', [MIDW, HIGHW], W(0, 20, 40)),
  row(
    'Mix Bus Open',
    'bus',
    'any',
    'open',
    [MIDW, HIGHW],
    W(0, 80, 140, { crossover1: 150, strength: 5 }),
  ),
  row('Master Air Lift', 'master', 'any', 'polished', [HIGHW], W(0, 10, 70, { crossover2: 8_000 })),
  row('Master Mid Spread', 'master', 'any', 'balanced', [MIDW], W(0, 30, 20, { crossover1: 150 })),
  row(
    'Ambient Wash',
    'pad',
    'ambient',
    'washed',
    [MIDW, STRENGTH],
    W(10, 160, 200, { strength: 9, level_match: 1 }),
  ),
  row(
    'Drone Wide',
    'pad',
    'experimental',
    'deep',
    [LOWW, MIDW],
    W(40, 120, 100, { strength: 8, crossover1: 120 }),
  ),
  row(
    'Mono Synth To Stereo',
    'synth',
    'electronic',
    'stereo',
    [MIDW, HIGHW],
    W(0, 140, 140, { strength: 5, crossover1: 150, level_match: 1 }),
  ),
  row(
    'Mono Vocal Haze',
    'vocal',
    'indie',
    'hazy',
    [MIDW],
    W(0, 90, 0, { strength: 7, crossover2: 6_000 }),
  ),
  row(
    'Telephone Narrow',
    'fx',
    'any',
    'narrow',
    [MIDW],
    W(0, 15, 0, { crossover1: 150, crossover2: 6_000 }),
  ),
  row(
    'Mids Only',
    'fx',
    'any',
    'warm',
    [MIDW],
    W(0, 110, 0, { crossover1: 150, crossover2: 6_000 }),
  ),
  row('Highs Only', 'fx', 'any', 'bright', [HIGHW], W(0, 0, 180, { crossover2: 6_000 })),
  row(
    'Wide Low Mid',
    'synth',
    'electronic',
    'thick',
    [LOWW, MIDW],
    W(60, 80, 40, { crossover1: 150, strength: 4 }),
  ),
  row(
    'Gentle Everything',
    'bus',
    'any',
    'gentle',
    [MIDW, HIGHW],
    W(10, 40, 60, { crossover1: 150 }),
  ),
  row(
    'Extreme Spread',
    'fx',
    'experimental',
    'extreme',
    [MIDW, HIGHW],
    W(30, 200, 200, { strength: 10, level_match: 1 }),
  ),
  row(
    'Short Strength Wide',
    'synth',
    'pop',
    'tight',
    [MIDW, STRENGTH],
    W(0, 150, 130, { strength: 1.5 }),
  ),
  row(
    'Long Strength Wide',
    'synth',
    'ambient',
    'smeared',
    [MIDW, STRENGTH],
    W(0, 80, 90, { strength: 8.5 }),
  ),
  row(
    'Crossover Low Split',
    'bus',
    'any',
    'open',
    [MIDW],
    W(0, 60, 60, { crossover1: 100, crossover2: 10_000 }),
  ),
  row(
    'Crossover High Split',
    'bus',
    'any',
    'focused',
    [MIDW, HIGHW],
    W(0, 60, 150, { crossover1: 150, crossover2: 12_000 }),
  ),
  row(
    'Piano Wide Hall',
    'keys',
    'classical',
    'spacious',
    [MIDW, HIGHW],
    W(0, 120, 90, { strength: 6, crossover1: 150 }),
  ),
  row(
    'Organ Spread',
    'keys',
    'gospel',
    'full',
    [MIDW],
    W(0, 100, 70, { strength: 4, crossover1: 150 }),
  ),
  row(
    'Choir Space',
    'vocal',
    'cinematic',
    'spacious',
    [MIDW, HIGHW],
    // ⚠ Re-voiced 2026-12-05 (the new crossovers left it a copy of Percussion Scatter): a choir's
    // low end a little spread, its top wider and softer.
    W(30, 140, 190, { strength: 4.5, level_match: 1 }),
  ),
  row(
    'FX Riser Wide',
    'fx',
    'edm',
    'rising',
    [HIGHW, STRENGTH],
    W(0, 100, 200, { strength: 6, crossover2: 6_000, level_match: 1 }),
  ),
  row(
    'Clap Spread',
    'drums',
    'house',
    'wide',
    [MIDW, HIGHW],
    W(0, 70, 150, { strength: 2, crossover1: 150 }),
  ),
  row(
    'Snare Room Width',
    'drums',
    'pop',
    'roomy',
    [MIDW, HIGHW],
    W(0, 50, 90, { strength: 5, crossover1: 150 }),
  ),
];

// ── The pair ────────────────────────────────────────────────────────────────────────────────────
// ⚠ Each holds both devices' states; applying one links them and the Width takes the Sub's crossover.
const PAIR = [
  row('Trap Sub And Pad', 'pair', 'trap', 'deep', [DEPTH], {
    sub: { sub1_gain: -6, decay: 1200, crossover: 120, output: -2.5 },
    width: W(0, 120, 160),
  }),
  row('House Bass And Chords', 'pair', 'house', 'bouncy', [DEPTH], {
    sub: { steady: 40, decay: 250, crossover: 140 },
    width: W(0, 100, 120, { strength: 3 }),
  }),
  row('Techno Floor And Air', 'pair', 'techno', 'rumbling', [OCTAVE], {
    sub: { sub2_on: 1, smooth: 70, sub2_gain: -10, crossover: 100, output: -2 },
    width: W(0, 80, 150),
  }),
  row('DnB Sub And Reese', 'pair', 'drum and bass', 'focused', [DEPTH], {
    sub: { low_mute: 1, sub1_gain: -4, crossover: 150 },
    width: W(0, 110, 130, { strength: 2.5 }),
  }),
  row('Pop Mix Low And Wide', 'pair', 'pop', 'polished', [DEPTH], {
    sub: { sub1_gain: -14, steady: 25, crossover: 110 },
    width: W(0, 40, 80),
  }),
  row('Cinematic Floor', 'pair', 'cinematic', 'huge', [OCTAVE], {
    sub: { sub2_on: 1, smooth: 85, decay: 2500, crossover: 90, output: -3 },
    width: W(0, 160, 180, { level_match: 1 }),
  }),
  row('Hip-Hop Boom And Space', 'pair', 'hip-hop', 'booming', [DEPTH], {
    sub: { sub1_gain: -5, tone: 20, character: 1, crossover: 130, output: -2 },
    width: W(0, 70, 110, { strength: 5 }),
  }),
  row('Dubstep Weight And Wide', 'pair', 'dubstep', 'massive', [GRIT], {
    sub: { sub1_gain: -3, tone: 30, character: 3, output: -1, crossover: 150 },
    width: W(0, 150, 170, { level_match: 1 }),
  }),
  row('Lo-Fi Warm And Soft', 'pair', 'lo-fi', 'dusty', [GRIT], {
    sub: { tone: 45, character: 1, sub1_gain: -12, crossover: 120 },
    width: W(0, 60, 70, { strength: 3 }),
  }),
  row('Ambient Rumble And Wash', 'pair', 'ambient', 'washed', [OCTAVE], {
    sub: { sub1_on: 0, sub2_on: 1, smooth: 90, sub2_gain: -8, crossover: 80 },
    width: W(0, 180, 200, { strength: 9, level_match: 1 }),
  }),
  row('Master Low Mono High Wide', 'pair', 'any', 'balanced', [DEPTH], {
    sub: { sub1_on: 0, steady: 25, crossover: 120 },
    width: W(0, 20, 50, { crossover2: 6_000 }),
  }),
  row('Live Band Glue', 'pair', 'live', 'natural', [EVEN], {
    sub: { steady: 50, sub1_gain: -16, crossover: 100 },
    width: W(0, 50, 60, { strength: 5 }),
  }),
];

/** A TOML value. */
const value = (v) => (Number.isInteger(v) ? `${v}.0` : String(v));
const list = (items) => `[${items.map((item) => JSON.stringify(item)).join(', ')}]`;

/** One `[[preset]]` table. */
function table(preset, sets) {
  const lines = [
    '[[preset]]',
    `name = ${JSON.stringify(preset.name)}`,
    `tags = { type = ${list([preset.kind])}, genre = ${list([preset.genre])}, character = ${list([preset.character])} }`,
    `macros = [${preset.macros.map((m) => `{ label = ${JSON.stringify(m.label)}, param = ${JSON.stringify(m.param)}${m.device ? `, device = ${JSON.stringify(m.device)}` : ''} }`).join(', ')}]`,
    `provenance = ${JSON.stringify(PROVENANCE)}`,
  ];
  for (const [header, set] of sets) {
    lines.push(`[${header}]`);
    for (const [key, v] of Object.entries(set)) lines.push(`${key} = ${value(v)}`);
  }
  return lines.join('\n');
}

function library(device, category, note, presets, sets, chain) {
  const head = [
    `# ⛔ ${note}`,
    '# ⚠ Written by scripts/presets/lowend-library.mjs — edit the table there, then run it.',
    '[library]',
    `device = ${JSON.stringify(device)}`,
    `category = ${JSON.stringify(category)}`,
    ...(chain ? [`chain = ${list(chain)}`] : []),
  ].join('\n');
  return `${head}\n\n${presets.map((preset) => table(preset, sets(preset))).join('\n\n')}\n`;
}

const out = join(ROOT, 'crates', 'wavelyne-dsp', 'presets');
writeFileSync(
  join(out, 'sub.toml'),
  library(
    'sub',
    'low-end',
    "Wavelyne Sub's factory library (TASK-612; the gate: TASK-604, crate::factory::gate).",
    SUB,
    (p) => [['preset.set', p.set]],
  ),
);
writeFileSync(
  join(out, 'width.toml'),
  library(
    'width',
    'stereo',
    "Wavelyne Width's factory library (TASK-612; the gate: TASK-604, crate::factory::gate).",
    WIDTH,
    (p) => [['preset.set', p.set]],
  ),
);
writeFileSync(
  join(out, 'pair.toml'),
  library(
    'pair',
    'low-end',
    "The pair's presets: Wavelyne Sub then Wavelyne Width, both devices' states (TASK-610, TASK-612).",
    PAIR.map((p) => ({ ...p, macros: p.macros.map((m) => ({ ...m, device: 'sub' })) })),
    (p) => [
      ['preset.chain.sub', p.set.sub],
      // ⚠ Linked, its low crossover the Sub's: what applying the preset makes of it (pair::apply_pair_preset).
      ['preset.chain.width', { ...p.set.width, link: 1, crossover1: p.set.sub.crossover ?? 120 }],
    ],
    ['sub', 'width'],
  ),
);
console.log(
  `wrote ${SUB.length} Sub presets, ${WIDTH.length} Width presets, ${PAIR.length} pair presets`,
);
