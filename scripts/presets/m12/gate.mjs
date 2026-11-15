/**
 * ⛔ **Wavelyne Gate's factory library** — 55 presets, the count of its primary reference's
 * (TASK-602's register: one count for each of the two gates). Composed by what is gated — each
 * drum, the overheads and the room, the kit, a voice, a guitar or a bass — and by how: hard
 * gates, smooth ones, gentle expanders, a floor left open so the room breathes, the ducking and
 * lifting styles, and mid/side.
 *
 * ⚠ Measured on the drum phrase (a kit in a room, ghost notes and tom tails). The wet level is
 * the level match's. Nothing listens to a key or to notes: a factory preset gates the track it is
 * put on.
 */

import { knob, row } from './row.mjs';

const STYLE = { gate: 0, smooth: 1, voice: 2, expander: 3, lift: 4, duck: 5 };
const SLOPE = { steep: 1, steepest: 2 };

const THRESHOLD = knob('Threshold', 'threshold');
const RELEASE = knob('Release', 'release');
const HOLD = knob('Hold', 'hold');
const FLOOR = knob('Floor', 'floor');
const RATIO = knob('Ratio', 'ratio_down');
const KEY_LOW = knob('Key Low Cut', 'sidechain_hpf');
const KEY_HIGH = knob('Key High Cut', 'sidechain_lpf');
const MIX = knob('Mix', 'mix');
const HYSTERESIS = knob('Hysteresis', 'hysteresis');

/** A gate: its style, threshold, release (ms), floor (dB), then anything else. */
const gate = (style, threshold, release, floor, extra = {}) => ({
  style: STYLE[style],
  threshold,
  release,
  floor,
  ...extra,
});

const g = (name, kind, genre, character, macros, set) =>
  row(name, kind, genre, character, macros, set);

const presets = [
  // ── Kick ──────────────────────────────────────────────────────────────────────────────────
  g(
    'Kick Only Tight',
    'kick',
    'rock',
    'tight',
    [THRESHOLD, RELEASE],
    gate('gate', -22, 60, -80, { hold: 20, sidechain_lpf: 260, sidechain_slope: SLOPE.steep }),
  ),
  g(
    'Kick Short And Dry',
    'kick',
    'metal',
    'dry',
    [RELEASE],
    gate('gate', -20, 25, -80, { hold: 5, sidechain_lpf: 200, attack: 0.05 }),
  ),
  g(
    'Kick Natural Tail',
    'kick',
    'pop',
    'natural',
    [RELEASE],
    gate('smooth', -26, 200, -30, { hold: 40, sidechain_lpf: 250 }),
  ),
  g(
    'Kick Bleed Lowered',
    'kick',
    'jazz',
    'open',
    [FLOOR],
    gate('expander', -28, 150, -15, { ratio_down: 2.5, sidechain_lpf: 200 }),
  ),
  g(
    'Kick Sub Trigger',
    'kick',
    'edm',
    'clean',
    [KEY_HIGH],
    gate('gate', -24, 90, -60, { sidechain_lpf: 200, sidechain_slope: SLOPE.steepest, hold: 30 }),
  ),
  g(
    'Kick Lookahead Click Kept',
    'kick',
    'funk',
    'punchy',
    [THRESHOLD],
    gate('gate', -24, 70, -70, { lookahead: 4, sidechain_lpf: 300 }),
  ),
  // ── Snare ─────────────────────────────────────────────────────────────────────────────────
  g(
    'Snare Hats Kept Out',
    'snare',
    'rock',
    'focused',
    [THRESHOLD, KEY_LOW],
    gate('gate', -24, 120, -80, { sidechain_hpf: 150, sidechain_lpf: 4_000, hold: 30 }),
  ),
  g(
    'Snare Ghost Notes Kept',
    'snare',
    'funk',
    'detailed',
    [THRESHOLD],
    gate('smooth', -38, 120, -40, { sidechain_hpf: 150, hysteresis: 6 }),
  ),
  g(
    'Snare Gated Burst',
    'snare',
    'synthwave',
    'gated',
    [HOLD, RELEASE],
    gate('gate', -26, 15, -80, { hold: 180, attack: 0.05 }),
  ),
  g(
    'Snare Ring Cut Short',
    'snare',
    'pop',
    'dry',
    [RELEASE],
    gate('gate', -22, 50, -80, { hold: 10, sidechain_hpf: 200 }),
  ),
  g(
    'Snare Room Breathing',
    'snare',
    'indie',
    'roomy',
    [FLOOR],
    gate('smooth', -27, 300, -12, { hold: 60, sidechain_hpf: 120 }),
  ),
  g(
    'Snare Bottom Wires',
    'snare',
    'rock',
    'crisp',
    [THRESHOLD],
    gate('gate', -34, 80, -60, { sidechain_hpf: 1_500, sidechain_lpf: 8_000 }),
  ),
  // ── Toms ──────────────────────────────────────────────────────────────────────────────────
  g(
    'Toms Long Ring',
    'toms',
    'rock',
    'big',
    [RELEASE, HOLD],
    gate('gate', -28, 600, -80, { hold: 120, sidechain_lpf: 1_000 }),
  ),
  g(
    'Toms Medium Ring',
    'toms',
    'pop',
    'controlled',
    [RELEASE],
    gate('smooth', -28, 300, -60, { hold: 60, sidechain_lpf: 1_200 }),
  ),
  g(
    'Toms Short Thud',
    'toms',
    'funk',
    'tight',
    [RELEASE],
    gate('gate', -26, 90, -80, { hold: 20, sidechain_lpf: 800 }),
  ),
  g(
    'Floor Tom Rumble Held',
    'toms',
    'metal',
    'heavy',
    [RELEASE],
    gate('gate', -30, 450, -70, { hold: 80, sidechain_lpf: 300, sidechain_slope: SLOPE.steep }),
  ),
  // ── Hats, overheads, room ─────────────────────────────────────────────────────────────────
  g(
    'Hats Only Crisp',
    'hi-hat',
    'pop',
    'crisp',
    [THRESHOLD, KEY_LOW],
    gate('gate', -40, 40, -70, { sidechain_hpf: 2_000, sidechain_slope: SLOPE.steepest }),
  ),
  g(
    'Hats Open Ring Kept',
    'hi-hat',
    'house',
    'open',
    [RELEASE],
    gate('smooth', -42, 300, -50, { sidechain_hpf: 1_800 }),
  ),
  g(
    'Overheads Low Bleed Down',
    'overheads',
    'rock',
    'clean',
    [FLOOR],
    gate('expander', -32, 200, -18, { ratio_down: 2 }),
  ),
  g(
    'Overheads Crash Tail Kept',
    'overheads',
    'cinematic',
    'natural',
    [RELEASE],
    gate('smooth', -36, 1200, -40, { sidechain_hpf: 2_000 }),
  ),
  g(
    'Room Mic Pumping Gate',
    'room',
    'indie',
    'pumping',
    [RELEASE],
    gate('gate', -24, 180, -40, { hold: 50 }),
  ),
  // ── The kit ───────────────────────────────────────────────────────────────────────────────
  g(
    'Kit Hard Gate',
    'drum bus',
    'electro',
    'gated',
    [THRESHOLD, RELEASE],
    gate('gate', -30, 40, -80, { hold: 10 }),
  ),
  g('Kit Smooth Clean Up', 'drum bus', 'pop', 'clean', [THRESHOLD], gate('smooth', -34, 160, -50)),
  g(
    'Kit Ghosts And Hits Only',
    'drum bus',
    'funk',
    'tight',
    [THRESHOLD],
    gate('gate', -31, 60, -70, { hysteresis: 8 }),
  ),
  g(
    'Kit Tails Shortened',
    'drum bus',
    'hip-hop',
    'dry',
    [RELEASE],
    gate('gate', -36, 30, -30, { hold: 5 }),
  ),
  g(
    'Kit Parallel Gate Blend',
    'drum bus',
    'rock',
    'punchy',
    [MIX],
    gate('gate', -28, 40, -80, { mix: 50 }),
  ),
  // ── Voices ────────────────────────────────────────────────────────────────────────────────
  g(
    'Vocal Between Phrases Quiet',
    'vocal',
    'rock',
    'quiet',
    [THRESHOLD],
    gate('voice', -28, 250, -40, { hold: 120, sidechain_hpf: 120 }),
  ),
  // ── Guitars and bass ──────────────────────────────────────────────────────────────────────
  g(
    'High Gain Guitar Noise Gate',
    'electric guitar',
    'metal',
    'tight',
    [THRESHOLD],
    gate('gate', -26, 25, -80, { attack: 0.05, hold: 5, hysteresis: 10 }),
  ),
  g(
    'Chug Stops Chopped',
    'electric guitar',
    'metal',
    'percussive',
    [RELEASE],
    gate('gate', -30, 10, -80, { attack: 0.05, hold: 0, hysteresis: 12, lookahead: 2 }),
  ),
  g(
    'Bass DI Hiss Gate',
    'bass',
    'rock',
    'clean',
    [THRESHOLD],
    gate('smooth', -38, 160, -40, { sidechain_lpf: 2_000 }),
  ),
  g(
    'Synth Bass Notes Separated',
    'synth bass',
    'techno',
    'separated',
    [RELEASE],
    gate('gate', -32, 35, -70, { hold: 10 }),
  ),
  // ── Expanders ─────────────────────────────────────────────────────────────────────────────
  g(
    'Expander Gentle Two To One',
    'expander',
    'any',
    'natural',
    [RATIO, THRESHOLD],
    gate('expander', -34, 200, -30, { ratio_down: 2 }),
  ),
  g(
    'Expander Deep Clean',
    'expander',
    'pop',
    'clean',
    [RATIO],
    gate('expander', -36, 120, -60, { ratio_down: 8 }),
  ),
  g(
    'Expander Hysteresis Wide',
    'expander',
    'rock',
    'steady',
    [HYSTERESIS],
    gate('expander', -30, 180, -36, { ratio_down: 4, hysteresis: 18 }),
  ),
  // ── Ducking, lifting and effects ──────────────────────────────────────────────────────────
  g(
    'Duck The Loud Hits',
    'effect',
    'ambient',
    'soft',
    [THRESHOLD, FLOOR],
    gate('duck', -24, 120, -8, { hold: 20 }),
  ),
  g(
    'Duck Room Under Hits',
    'effect',
    'indie',
    'breathing',
    [FLOOR],
    gate('duck', -30, 250, -6, { sidechain_lpf: 3_000 }),
  ),
  g(
    'Lift The Hits',
    'effect',
    'edm',
    'punchy',
    [THRESHOLD],
    gate('lift', -26, 80, -6, { ratio_up: 2 }),
  ),
  g(
    'Choppy Stutter Gate',
    'effect',
    'electro',
    'choppy',
    [THRESHOLD, RELEASE],
    gate('gate', -18, 5, -80, { attack: 0.02, hold: 0 }),
  ),
  g(
    'Slow Swell In',
    'effect',
    'ambient',
    'swelling',
    [knob('Attack', 'attack')],
    gate('smooth', -34, 400, -50, { attack: 50 }),
  ),
  g(
    'Reverse Feel Gate',
    'effect',
    'cinematic',
    'odd',
    [HOLD],
    gate('gate', -30, 5, -80, { attack: 40, hold: 250 }),
  ),
  g(
    'Gated Room Eighties',
    'effect',
    'synthwave',
    'gated',
    [HOLD],
    gate('gate', -22, 10, -80, { hold: 300, attack: 0.1 }),
  ),
  // ── Mid, side and stereo ──────────────────────────────────────────────────────────────────
  g(
    'Mid Side Sides Gated',
    'mid/side',
    'rock',
    'focused',
    [THRESHOLD],
    gate('gate', -40, 120, -40, { channel_mode: 1, stereo_link: 0 }),
  ),
  g(
    'Half Linked Overheads',
    'stereo',
    'rock',
    'natural',
    [knob('Link', 'stereo_link')],
    gate('expander', -30, 220, -20, { stereo_link: 50, ratio_down: 2.5 }),
  ),
  g(
    'Oversampled Fast Gate',
    'kick',
    'edm',
    'clean',
    [THRESHOLD],
    gate('gate', -24, 40, -80, { attack: 0.02, oversampling: 2, sidechain_lpf: 240 }),
  ),

  // ── The kit, by how deep a gate cuts ──────────────────────────────────────────────────────
  g(
    'Drum Bus Ghosts Out',
    'drum bus',
    'pop',
    'tight',
    [THRESHOLD],
    gate('gate', -30, 60, -80, { hold: 10 }),
  ),
  g(
    'Drum Bus Ghosts Ducked Half',
    'drum bus',
    'funk',
    'natural',
    [FLOOR],
    gate('gate', -30, 80, -10),
  ),
  g(
    'Main Hits Only Hard',
    'drum bus',
    'industrial',
    'gated',
    [THRESHOLD],
    gate('gate', -20, 30, -80),
  ),
  g('Main Hits Room Under', 'drum bus', 'rock', 'roomy', [FLOOR], gate('gate', -20, 120, -18)),
  g(
    'Snare Top Ring Choked',
    'snare',
    'metal',
    'dry',
    [RELEASE],
    gate('gate', -24, 15, -80, { sidechain_hpf: 150 }),
  ),
  g(
    'Kick Room Ducked',
    'effect',
    'house',
    'pumping',
    [FLOOR],
    gate('duck', -22, 150, -6, { sidechain_lpf: 250 }),
  ),
  g(
    'Hats Choke Tight',
    'hi-hat',
    'techno',
    'tight',
    [RELEASE],
    gate('gate', -36, 10, -80, { sidechain_hpf: 1_500 }),
  ),
  g(
    'Toms Gated Thick',
    'toms',
    'synthwave',
    'thick',
    [HOLD],
    gate('gate', -26, 120, -30, { hold: 100, sidechain_lpf: 800 }),
  ),
  g(
    'Expander Deep Kit',
    'expander',
    'rock',
    'clean',
    [RATIO],
    gate('expander', -28, 150, -60, { ratio_down: 6 }),
  ),
  g(
    'Expander Breath Kit',
    'expander',
    'indie',
    'open',
    [RATIO],
    gate('expander', -24, 300, -8, { ratio_down: 1.6 }),
  ),
  g(
    'Gate Half Wet Room',
    'drum bus',
    'indie',
    'roomy',
    [MIX],
    gate('gate', -34, 50, -80, { mix: 60 }),
  ),
];

export default {
  device: 'gate',
  category: 'drums',
  note: "Wavelyne Gate's factory library (TASK-634; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'wet_level', min: -36, max: 12 },
  presets,
};
