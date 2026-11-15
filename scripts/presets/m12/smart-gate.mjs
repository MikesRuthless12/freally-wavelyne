/**
 * ⛔ **Wavelyne Smart Gate's factory library** — 55 presets, the count of its primary
 * reference's (TASK-602's register: one count for each of the two gates). Composed for what this
 * gate is for — the parts an arrangement plays: each drum, the instruments a MIDI clip drives, a
 * voice, the noise under all of them — with its own way of hearing: a listening band
 * (`range_low` … `range_high`) instead of filters, the arrangement's next note opening it early
 * (`grid_bias`, `look_ahead`), and its four downward styles.
 *
 * ⚠ It has no output control: a gate takes away only what lies under its threshold, and every
 * preset sits in its window as it is. Measured on the drum phrase, which has no notes, so what a
 * preset does with the arrangement's notes is not what tells it from another: each also differs
 * in what it does to the sound.
 */

import { knob, row } from './row.mjs';

const STYLE = { gate: 0, smooth: 1, voice: 2, expander: 3 };

const THRESHOLD = knob('Threshold', 'threshold');
const RELEASE = knob('Release', 'release');
const HOLD = knob('Hold', 'hold');
const FLOOR = knob('Floor', 'floor');
const EARLY = knob('Open Early', 'grid_bias');
const LISTEN_LOW = knob('Listen From', 'range_low');
const LISTEN_HIGH = knob('Listen To', 'range_high');
const RATIO = knob('Ratio', 'ratio');
const MIX = knob('Mix', 'mix');

/** A smart gate: its style, threshold, release (ms), floor (dB), then anything else. */
const sg = (style, threshold, release, floor, extra = {}) => ({
  style: STYLE[style],
  threshold,
  release,
  floor,
  ...extra,
});

const s = (name, kind, genre, character, macros, set) =>
  row(name, kind, genre, character, macros, set);

const presets = [
  // ── Drums ─────────────────────────────────────────────────────────────────────────────────
  s(
    'Kick Hits Only',
    'kick',
    'techno',
    'tight',
    [THRESHOLD, RELEASE],
    sg('gate', -22, 50, -90, { hold: 15, range_high: 500 }),
  ),
  s(
    'Kick Body Kept Long',
    'kick',
    'hip-hop',
    'deep',
    [RELEASE],
    sg('smooth', -26, 260, -60, { hold: 40, range_high: 600 }),
  ),
  s(
    'Kick Bleed Softened',
    'kick',
    'rock',
    'natural',
    [FLOOR],
    sg('expander', -30, 180, -20, { ratio: 2.5, range_high: 700 }),
  ),
  s(
    'Snare Crack Isolated',
    'snare',
    'pop',
    'focused',
    [THRESHOLD, LISTEN_LOW],
    sg('gate', -24, 100, -90, { hold: 25, range_low: 180, range_high: 4_000 }),
  ),
  s(
    'Snare With Its Ghosts',
    'snare',
    'funk',
    'detailed',
    [THRESHOLD],
    sg('smooth', -38, 140, -45, { range_low: 150, hysteresis: 8 }),
  ),
  s(
    'Toms Fill Ring Kept',
    'toms',
    'rock',
    'big',
    [RELEASE, HOLD],
    sg('gate', -28, 700, -90, { hold: 150, range_high: 900 }),
  ),
  s(
    'Toms Short And Punchy',
    'toms',
    'funk',
    'tight',
    [RELEASE],
    sg('gate', -26, 110, -90, { hold: 20, range_high: 700 }),
  ),
  s(
    'Toms Half Open',
    'toms',
    'jazz',
    'natural',
    [FLOOR],
    sg('expander', -32, 300, -12, { ratio: 2 }),
  ),
  s(
    'Hats Bright Only',
    'hi-hat',
    'house',
    'crisp',
    [THRESHOLD, LISTEN_LOW],
    sg('gate', -42, 45, -80, { range_low: 2_000 }),
  ),
  s(
    'Hats Open Tails',
    'hi-hat',
    'disco',
    'open',
    [RELEASE],
    sg('smooth', -36, 320, -55, { range_low: 1_800 }),
  ),
  s(
    'Room Gated Hard',
    'room',
    'synthwave',
    'gated',
    [HOLD],
    sg('gate', -24, 12, -90, { hold: 260 }),
  ),
  s(
    'Drum Machine Tails Clean',
    'drum machine',
    'electro',
    'clean',
    [THRESHOLD],
    sg('gate', -38, 60, -90, { grid_bias: 10, look_ahead: 1 }),
  ),
  // ── Parts a clip plays ────────────────────────────────────────────────────────────────────
  s(
    'Synth Bass Notes Only',
    'synth bass',
    'techno',
    'separated',
    [EARLY, RELEASE],
    sg('gate', -34, 40, -90, { grid_bias: 15, look_ahead: 1, range_high: 800 }),
  ),
  s(
    'Lead Line Breathes Clean',
    'synth lead',
    'trance',
    'clean',
    [EARLY],
    sg('smooth', -31, 150, -70, { grid_bias: 25, look_ahead: 1.5, range_low: 300 }),
  ),
  s(
    'Pluck Staccato Sharpened',
    'pluck',
    'house',
    'staccato',
    [RELEASE],
    sg('gate', -30, 20, -90, { hold: 5, grid_bias: 5 }),
  ),
  s(
    'Arp Steps Separated',
    'arpeggio',
    'trance',
    'rhythmic',
    [THRESHOLD],
    sg('gate', -36, 30, -70, { hold: 10, grid_bias: 8, look_ahead: 0.5 }),
  ),
  s(
    'Brass Stabs Tight',
    'brass',
    'funk',
    'tight',
    [RELEASE],
    sg('gate', -32, 60, -90, { hold: 30, grid_bias: 12, range_low: 200 }),
  ),
  s(
    'Amp Sim Hum Between Riffs',
    'electric guitar',
    'metal',
    'tight',
    [THRESHOLD],
    sg('gate', -27, 25, -90, { hysteresis: 12, attack: 0.05, grid_bias: 5 }),
  ),
  s(
    'Bass Amp Noise Gate',
    'bass',
    'rock',
    'clean',
    [THRESHOLD],
    sg('smooth', -34, 140, -60, { range_high: 1_500 }),
  ),
  // ── Voices ────────────────────────────────────────────────────────────────────────────────
  s(
    'Vocal Gaps Quiet',
    'vocal',
    'pop',
    'clean',
    [THRESHOLD],
    sg('voice', -32, 220, -50, { hold: 100, range_low: 100, range_high: 8_000 }),
  ),
  s(
    'Rap Vocal Tight Cuts',
    'vocal',
    'hip-hop',
    'tight',
    [RELEASE],
    sg('voice', -36, 70, -80, { hold: 20 }),
  ),
  // ── Expanders ─────────────────────────────────────────────────────────────────────────────
  s(
    'Expander Soft Knee Wide',
    'expander',
    'jazz',
    'smooth',
    [knob('Knee', 'knee')],
    sg('expander', -32, 300, -30, { ratio: 3, knee: 20 }),
  ),
  s(
    'Expander Low Band Ears',
    'expander',
    'hip-hop',
    'tight',
    [LISTEN_HIGH],
    sg('expander', -36, 200, -40, { ratio: 4, range_high: 500 }),
  ),
  s(
    'Expander High Band Ears',
    'expander',
    'rock',
    'crisp',
    [LISTEN_LOW],
    sg('expander', -46, 150, -36, { ratio: 3, range_low: 2_000 }),
  ),
  // ── The noise under everything ────────────────────────────────────────────────────────────
  // ── Effects ───────────────────────────────────────────────────────────────────────────────
  s(
    'Chopped Hits',
    'effect',
    'electro',
    'choppy',
    [THRESHOLD, RELEASE],
    sg('gate', -18, 6, -90, { attack: 0.05 }),
  ),
  s(
    'Soft Swell Entrances',
    'effect',
    'ambient',
    'swelling',
    [knob('Attack', 'attack')],
    sg('smooth', -28, 500, -60, { attack: 80 }),
  ),
  s(
    'Half Wet Gate Blend',
    'effect',
    'rock',
    'punchy',
    [MIX],
    sg('gate', -28, 40, -90, { mix: 50 }),
  ),
  s(
    'Staccato Everything',
    'effect',
    'experimental',
    'clipped',
    [HOLD],
    sg('gate', -26, 5, -90, { hold: 30, attack: 0.05 }),
  ),
  s(
    'Breathing Floor',
    'effect',
    'indie',
    'breathing',
    [FLOOR],
    sg('smooth', -26, 900, -18, { hold: 0 }),
  ),
  // ── Listening bands ───────────────────────────────────────────────────────────────────────
  s(
    'Listen Low Gate All',
    'listening band',
    'edm',
    'tight',
    [LISTEN_HIGH],
    sg('gate', -28, 90, -70, { range_high: 500, sidechain_slope: 2 }),
  ),
  s(
    'Listen Mids Gate All',
    'listening band',
    'pop',
    'focused',
    [LISTEN_LOW, LISTEN_HIGH],
    sg('gate', -30, 120, -70, { range_low: 300, range_high: 2_500 }),
  ),
  s(
    'Listen Highs Gate All',
    'listening band',
    'house',
    'crisp',
    [LISTEN_LOW],
    sg('gate', -40, 90, -70, { range_low: 1_500, sidechain_slope: 2 }),
  ),
  s(
    'Listen Steep Narrow Band',
    'listening band',
    'techno',
    'precise',
    [LISTEN_LOW],
    sg('gate', -32, 100, -80, { range_low: 150, range_high: 600, sidechain_slope: 2 }),
  ),

  // ── The kit, by how deep a gate cuts ──────────────────────────────────────────────────────
  s(
    'Ghosts Removed',
    'drum bus',
    'rock',
    'clean',
    [THRESHOLD],
    sg('gate', -32, 50, -90, { hold: 10 }),
  ),
  s('Hits Only', 'drum bus', 'industrial', 'gated', [THRESHOLD], sg('gate', -26, 30, -90)),
  s('Hits With Room Under', 'drum bus', 'indie', 'roomy', [FLOOR], sg('smooth', -26, 200, -20)),
  s('Accents Only', 'drum bus', 'electro', 'choppy', [THRESHOLD], sg('gate', -20, 30, -90)),
  s(
    'Low Band Listening Gate',
    'listening band',
    'house',
    'tight',
    [LISTEN_HIGH],
    sg('gate', -30, 80, -90, { range_high: 500 }),
  ),
  s(
    'High Band Listening Gate',
    'listening band',
    'techno',
    'crisp',
    [LISTEN_LOW],
    sg('gate', -38, 60, -90, { range_low: 2_000 }),
  ),
  s(
    'Mid Band Listening Gate',
    'listening band',
    'pop',
    'focused',
    [LISTEN_LOW, LISTEN_HIGH],
    sg('gate', -32, 70, -60, { range_low: 300, range_high: 3_000 }),
  ),
  s(
    'Expander Deep Six',
    'expander',
    'rock',
    'clean',
    [RATIO],
    sg('expander', -30, 150, -60, { ratio: 6 }),
  ),
  s(
    'Half Wet Hard Gate',
    'drum bus',
    'rock',
    'punchy',
    [MIX],
    sg('gate', -30, 30, -90, { mix: 50 }),
  ),
  s(
    'Steep Low Listener',
    'listening band',
    'hip-hop',
    'precise',
    [LISTEN_HIGH],
    sg('gate', -28, 60, -60, { range_high: 500, sidechain_slope: 2 }),
  ),
  s(
    'Steep High Listener',
    'listening band',
    'house',
    'precise',
    [LISTEN_LOW],
    sg('gate', -40, 40, -60, { range_low: 2_000, sidechain_slope: 2 }),
  ),
  s(
    'Ratio Twenty Expander',
    'expander',
    'pop',
    'tight',
    [RATIO],
    sg('expander', -32, 100, -80, { ratio: 20 }),
  ),

  // ── More depths, floors and listening ─────────────────────────────────────────────────────
  s(
    'Ghosts Gate Long Hold',
    'drum bus',
    'funk',
    'tight',
    [HOLD],
    sg('gate', -32, 60, -90, { hold: 150 }),
  ),
  s(
    'Expander Firm Ten',
    'expander',
    'metal',
    'tight',
    [RATIO],
    sg('expander', -28, 80, -70, { ratio: 10 }),
  ),
  s('Voice Style Accents', 'drum bus', 'pop', 'punchy', [THRESHOLD], sg('voice', -22, 80, -60)),
  s(
    'Three Quarter Wet Gate',
    'drum bus',
    'rock',
    'punchy',
    [MIX],
    sg('gate', -28, 40, -90, { mix: 75 }),
  ),
  s(
    'High Band Smooth Gate',
    'listening band',
    'house',
    'crisp',
    [LISTEN_LOW],
    sg('smooth', -36, 200, -30, { range_low: 1_500 }),
  ),
  s(
    'Mid Band Expander',
    'listening band',
    'rock',
    'focused',
    [LISTEN_LOW, LISTEN_HIGH],
    sg('expander', -34, 200, -30, { ratio: 3, range_low: 400, range_high: 2_500 }),
  ),

  s(
    'Low Band Accent Gate',
    'listening band',
    'techno',
    'tight',
    [LISTEN_HIGH],
    sg('gate', -22, 60, -90, {
      range_high: 600,
    }),
  ),
  s(
    'High Band Light Expander',
    'listening band',
    'pop',
    'crisp',
    [LISTEN_LOW],
    sg('expander', -40, 200, -20, {
      ratio: 2,
      range_low: 1_500,
    }),
  ),

  s('Accents Gate Floor Six', 'drum bus', 'rock', 'open', [FLOOR], sg('gate', -20, 40, -6)),
  s(
    'Expander Twelve With Hold',
    'expander',
    'metal',
    'tight',
    [RATIO, HOLD],
    sg('expander', -26, 60, -80, {
      ratio: 12,
      hold: 80,
    }),
  ),
];

export default {
  device: 'smart_gate',
  category: 'drums',
  note: "Wavelyne Smart Gate's factory library (TASK-634; the gate: TASK-604, crate::factory::gate).",
  level: null,
  presets,
};
