/**
 * ⛔ **Wavelyne Reverb's factory library** — its primary reference's count, 50 (the register's
 * `vintageverb` row; **provisional**: no count is published, 50 is the bar until the owner counts
 * the reference's own browser). Families as a reverb library is browsed: **halls**, **rooms**,
 * **plates**, **chambers**, **ambiences** and **special** (gated, reversed, shaped, echoed,
 * swept, crushed), across the device's twenty-two modes and three colour eras. Rendered through
 * the vocal phrase, a sung line whose gaps let a tail be heard.
 *
 * ⚠ The Output is the wet path's trim (the mix is a crossfade), so a level trim moves the
 * loudness less than a decibel a decibel (`follow` says by how much, and the loop takes a few
 * passes), and it changes the tail against the dry: so it is used only to bring a preset inside
 * 1.5 LU of the dry phrase (`window`), never to chase it to zero; each preset's own mix is first
 * written with the dry's loss halved (`balanced`).
 *
 * ⚠ Choice controls are set by their index. Mode: Grand Hall 0, Brilliant Hall 1, Studio Plate 2,
 * Live Room 3, Clear Chamber 4, Drifting Space 5, Swirling Space 6, Halo 7, Open Air 8, Rough
 * Hall 9, Rough Plate 10, Silk Plate 11, Silk Room 12, Drift Room 13, Shaped Tail 14, Warped
 * Hall 15, Warped Chamber 16, Warped Glass 17, Great Church 18, Room Machine 19, Machine
 * Chamber 20, Machine Hall 21. Era: Modern 0, Classic Digital 1, Early Digital 2. Early pattern:
 * Small Room 0, Medium Room 1, Large Room 2, Hall Front 3, Church 4, Slap 5, Dense 6, Sparse 7,
 * Corridor 8, Scatter 9. Input echoes: Off 0, Pair 1, Triplet 2, Gallop 3, Even Four 4, Spread
 * Six 5, Rising 6, Falling 7. Echo route Out 0, Into Reverb 1. Sweep Off 0, Envelope 1, LFO 2.
 * Switches Off 0, On 1.
 */

import { knob, row } from './row.mjs';

const DECAY = knob('Decay', 'decay');
const SIZE = knob('Size', 'size');
const PRE = knob('Pre-Delay', 'predelay');
const TONE = knob('Damping', 'damping');
const MIX = knob('Mix', 'mix');
const MOD = knob('Modulation', 'modulation');
const WIDTH = knob('Width', 'width');
const DUCK = knob('Duck', 'duck');
const OUT = knob('Output', 'output');

/** Every family's macros: the tail, the space, the gap and the blend. */
const CORE = [DECAY, SIZE, PRE, MIX];

/** How far a preset's crossfade is brought down: the dry keeps more of its level. */
const DRY_KEPT = 0.55;

/**
 * ⛔ **A preset's mix written as the tail it wants against the dry, the dry's loss halved.** The
 * mix is a crossfade, so a 22 % reverb takes 2.2 dB from the dry; the same tail against the
 * dry, at a little over half the mix with the Output (the wet path's trim) making up the rest,
 * takes 1.1 dB. The ratio of tail to dry, `mix · gain / (1 − mix)`, is kept exactly.
 */
function balanced(set) {
  const was = (set.mix ?? 25) / 100;
  const now = Math.round(was * DRY_KEPT * 1000) / 1000;
  const gain = (was * (1 - now)) / (now * (1 - was));
  return {
    ...set,
    mix: Math.round(now * 1000) / 10,
    output: Math.round(((set.output ?? 0) + 20 * Math.log10(gain)) * 10) / 10,
  };
}

export default {
  device: 'reverb',
  category: 'vocal',
  count: 50,
  note: "Wavelyne Reverb's factory library (TASK-653; the gate: TASK-604, crate::factory::gate). Its bar (50) is provisional: see the register's vintageverb row.",
  level: { param: 'output', min: -24, max: 24, follow: 0.5, window: 1.5 },
  presets: [
    // ── Halls ───────────────────────────────────────────────────────────────────────────
    row('Vocal Hall Classic', ['hall', 'vocal'], 'pop', 'classic', CORE, {
      mode: 0,
      era: 1,
      size: 30,
      decay: 2.4,
      predelay: 30,
      high_cut: 9000,
      mix: 22,
    }),
    row('Big Ballad Hall', ['hall', 'vocal'], 'ballad', 'huge', CORE, {
      mode: 0,
      size: 45,
      decay: 3.6,
      predelay: 45,
      mix: 26,
    }),
    row('Bright Pop Hall', ['hall', 'vocal'], 'pop', 'bright', [...CORE, TONE], {
      mode: 1,
      size: 28,
      decay: 2,
      damping: 15,
      high_cut: 16000,
      mix: 20,
    }),
    row('Dark Concert Hall', ['hall', 'strings'], 'orchestral', 'dark', [...CORE, TONE], {
      mode: 0,
      size: 50,
      decay: 3,
      damping: 3,
      high_cut: 5000,
      low_decay: 1.5,
      mix: 25,
    }),
    row('Rough Early Hall', ['hall', 'drums'], 'synthpop', 'grainy', CORE, {
      mode: 9,
      era: 2,
      size: 35,
      decay: 2.8,
      bit_depth: 12,
      mix: 22,
    }),
    row('Machine Hall Shine', ['hall', 'keys'], 'eighties', 'shiny', CORE, {
      mode: 21,
      era: 1,
      size: 32,
      decay: 2.2,
      brightness: 25,
      mix: 22,
    }),
    row('Warped Hall Drift', ['hall', 'pad'], 'ambient', 'drifting', [...CORE, MOD], {
      mode: 15,
      size: 40,
      decay: 4,
      modulation: 70,
      mix: 28,
    }),
    row('Endless Hall Pad', ['hall', 'pad'], 'cinematic', 'endless', CORE, {
      mode: 0,
      size: 58,
      decay: 12,
      predelay: 80,
      low_cut: 200,
      mix: 30,
    }),
    row('Hall Ducked Under Vocal', ['hall', 'vocal'], 'edm', 'ducking', [...CORE, DUCK], {
      mode: 1,
      size: 36,
      decay: 2.6,
      duck: 9,
      duck_release: 250,
      mix: 32,
    }),
    row('Stone Church', ['hall', 'choir'], 'sacred', 'vast', CORE, {
      mode: 18,
      size: 60,
      decay: 6,
      predelay: 60,
      high_cut: 7000,
      mix: 28,
    }),
    // ── Rooms ───────────────────────────────────────────────────────────────────────────
    row('Tight Vocal Room', ['room', 'vocal'], 'r&b', 'tight', CORE, {
      mode: 3,
      size: 6,
      decay: 0.6,
      predelay: 8,
      early_pattern: 0,
      mix: 18,
    }),
    row('Live Room Kit', ['room', 'drums'], 'rock', 'live', CORE, {
      mode: 3,
      size: 12,
      decay: 0.9,
      early_pattern: 1,
      mix: 24,
    }),
    row('Warm Wood Room', ['room', 'acoustic'], 'folk', 'warm', [...CORE, TONE], {
      mode: 12,
      size: 9,
      decay: 0.8,
      damping: 4,
      early_tone: -10,
      mix: 22,
    }),
    row('Drift Room Soft', ['room', 'keys'], 'neo-soul', 'soft', [...CORE, MOD], {
      mode: 13,
      size: 10,
      decay: 1.2,
      modulation: 50,
      mix: 24,
    }),
    row('Room Machine Snap', ['room', 'snare'], 'funk', 'snappy', CORE, {
      mode: 19,
      era: 2,
      size: 8,
      decay: 0.7,
      mix: 22,
    }),
    row('Small Booth', ['room', 'vocal'], 'podcast', 'close', CORE, {
      mode: 3,
      size: 3,
      decay: 0.35,
      early_pattern: 0,
      early_level: 3,
      mix: 16,
    }),
    row('Long Corridor', ['room', 'guitar'], 'indie', 'hallway', CORE, {
      mode: 3,
      size: 14,
      decay: 0.8,
      early_pattern: 8,
      early_size: 180,
      mix: 24,
    }),
    row('Large Room Natural', ['room', 'drums'], 'rock', 'natural', CORE, {
      mode: 3,
      size: 25,
      decay: 1.4,
      early_pattern: 2,
      mix: 24,
    }),
    row('Room Down The Hall', ['room', 'vocal'], 'indie', 'distant', CORE, {
      mode: 12,
      size: 12,
      decay: 1,
      distance: 70,
      mix: 26,
    }),
    // ── Plates ──────────────────────────────────────────────────────────────────────────
    row('Studio Plate Vocal', ['plate', 'vocal'], 'pop', 'smooth', CORE, {
      mode: 2,
      decay: 1.8,
      predelay: 20,
      high_cut: 10000,
      mix: 22,
    }),
    row('Silk Plate Glide', ['plate', 'vocal'], 'r&b', 'silky', CORE, {
      mode: 11,
      decay: 2.2,
      predelay: 25,
      mix: 22,
    }),
    row('Rough Plate Grit', ['plate', 'snare'], 'rock', 'gritty', CORE, {
      mode: 10,
      era: 2,
      decay: 1.6,
      drive: 6,
      mix: 22,
    }),
    row('Short Snare Plate', ['plate', 'snare'], 'pop', 'short', CORE, {
      mode: 2,
      decay: 0.9,
      predelay: 5,
      low_cut: 220,
      mix: 24,
    }),
    row('Long Plate Shine', ['plate', 'vocal'], 'ballad', 'shimmering', [...CORE, TONE], {
      mode: 11,
      decay: 4,
      damping: 15,
      brightness: 30,
      mix: 24,
    }),
    row('Dark Plate', ['plate', 'vocal'], 'soul', 'dark', [...CORE, TONE], {
      mode: 2,
      decay: 2,
      damping: 3.5,
      high_cut: 4500,
      mix: 24,
    }),
    row('Classic Digital Plate', ['plate', 'keys'], 'eighties', 'classic', CORE, {
      mode: 2,
      era: 1,
      decay: 1.1,
      predelay: 10,
      high_cut: 7500,
      mix: 22,
    }),
    row('Plate Ducked Lead', ['plate', 'lead'], 'pop', 'clear', [...CORE, DUCK], {
      mode: 11,
      decay: 2.5,
      duck: 10,
      mix: 30,
    }),
    // ── Chambers ────────────────────────────────────────────────────────────────────────
    row('Clear Chamber Vocal', ['chamber', 'vocal'], 'soul', 'clear', CORE, {
      mode: 4,
      size: 14,
      decay: 1.6,
      mix: 22,
    }),
    row('Warped Chamber Waver', ['chamber', 'synth'], 'psychedelic', 'wavering', [...CORE, MOD], {
      mode: 16,
      size: 16,
      decay: 1.8,
      modulation: 60,
      rate: 1.5,
      mix: 26,
    }),
    row('Machine Chamber', ['chamber', 'drums'], 'eighties', 'punchy', CORE, {
      mode: 20,
      era: 1,
      size: 14,
      decay: 1.4,
      mix: 22,
    }),
    row('Tiled Chamber Bright', ['chamber', 'vocal'], 'sixties soul', 'bright', CORE, {
      mode: 4,
      size: 12,
      decay: 1.9,
      brightness: 40,
      early_tone: 3,
      mix: 22,
    }),
    row('Deep Chamber', ['chamber', 'strings'], 'cinematic', 'deep', [...CORE, TONE], {
      mode: 4,
      size: 22,
      decay: 2.4,
      damping: 4,
      low_decay: 1.6,
      mix: 24,
    }),
    row('Early Digital Chamber', ['chamber', 'snare'], 'synthpop', 'lo-fi', CORE, {
      mode: 20,
      era: 2,
      size: 12,
      decay: 1.3,
      bit_depth: 14,
      mix: 22,
    }),
    row('Thick Choir Chamber', ['chamber', 'choir'], 'gospel', 'thick', CORE, {
      mode: 4,
      size: 20,
      decay: 2.8,
      thickness: 90,
      mix: 25,
    }),
    // ── Ambiences ───────────────────────────────────────────────────────────────────────
    row('Short Air', ['ambience', 'vocal'], 'pop', 'airy', CORE, {
      mode: 8,
      size: 8,
      decay: 0.5,
      mix: 20,
    }),
    row('Halo Around', ['ambience', 'vocal'], 'r&b', 'haloed', CORE, {
      mode: 7,
      size: 12,
      decay: 1,
      mix: 22,
    }),
    row('Glass Ambience', ['ambience', 'keys'], 'electronic', 'glassy', CORE, {
      mode: 17,
      size: 10,
      decay: 0.8,
      mix: 22,
    }),
    row('Wide Side Ambience', ['ambience', 'guitar'], 'indie', 'wide', [...CORE, WIDTH], {
      mode: 8,
      size: 10,
      decay: 0.7,
      width: 190,
      cross_feed: 30,
      mix: 24,
    }),
    row('Drifting Space Pad', ['ambience', 'pad'], 'ambient', 'floating', [...CORE, MOD], {
      mode: 5,
      size: 40,
      decay: 6,
      mix: 30,
    }),
    row('Swirling Space', ['ambience', 'synth'], 'chillwave', 'swirling', [...CORE, MOD], {
      mode: 6,
      size: 35,
      decay: 4,
      modulation: 80,
      mix: 28,
    }),
    row('Far Away Ambience', ['ambience', 'vocal'], 'cinematic', 'distant', CORE, {
      mode: 8,
      size: 10,
      decay: 0.7,
      distance: 90,
      mix: 26,
    }),
    // ── Special ─────────────────────────────────────────────────────────────────────────
    row('Gated Drum Burst', ['special', 'drums'], 'eighties', 'gated', [...CORE, OUT], {
      mode: 3,
      size: 20,
      decay: 2.5,
      auto_gate: 1,
      gate_hold: 220,
      mix: 30,
    }),
    row('Reverse Swell', ['special', 'vocal'], 'electronic', 'reversed', CORE, {
      mode: 14,
      size: 25,
      decay: 2,
      tail_shape: -100,
      mix: 30,
    }),
    row('Broken Slope Tail', ['special', 'vocal'], 'pop', 'shaped', CORE, {
      mode: 14,
      size: 30,
      decay: 3,
      break_time: 40,
      break_level: -25,
      mix: 26,
    }),
    row('Gallop Into Hall', ['special', 'vocal'], 'rock', 'echoing', CORE, {
      mode: 0,
      size: 30,
      decay: 2.2,
      input_echoes: 3,
      echo_time: 180,
      echo_route: 1,
      mix: 26,
    }),
    row('Echo Trails Out', ['special', 'lead'], 'synthwave', 'trailing', CORE, {
      mode: 1,
      size: 25,
      decay: 1.8,
      output_echoes: 50,
      echo_spacing: 250,
      mix: 26,
    }),
    row('Crushed Room', ['special', 'drums'], 'lo-fi', 'crushed', CORE, {
      mode: 19,
      era: 2,
      size: 6,
      decay: 0.6,
      bit_depth: 9,
      high_cut: 7000,
      mix: 26,
    }),
    row('Swept Filter Verb', ['special', 'synth'], 'house', 'sweeping', CORE, {
      mode: 1,
      size: 25,
      decay: 2,
      sweep: 2,
      sweep_frequency: 1200,
      resonance: 50,
      sweep_rate: 0.3,
      mix: 30,
    }),
    row('Chorused Tail', ['special', 'guitar'], 'dream pop', 'chorused', CORE, {
      mode: 0,
      size: 30,
      decay: 2.6,
      output_chorus: 60,
      mix: 28,
    }),
    row('Slow Bloom Halo', ['special', 'pad'], 'ambient', 'blooming', CORE, {
      mode: 7,
      size: 25,
      decay: 3,
      attack: 300,
      dry_delay: 120,
      mix: 30,
    }),
  ].map((preset) => ({ ...preset, set: balanced(preset.set) })),
};
