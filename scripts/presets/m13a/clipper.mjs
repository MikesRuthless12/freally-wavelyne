/**
 * ⛔ **Wavelyne Clipper's factory library** — its primary reference's count, 13 (the register's
 * `devil-loc` row, counted from the maker's own archive). Three families, as the device's three
 * modes: **Clip** (the analytic knees, a peak taken off without a sound of its own), **Swell**
 * (the soft family that lifts the detail and lands the peaks level) and **Slam** (the
 * level-crusher: squashed, gritty, pumping). Rendered through the drum phrase, which is what a
 * clipper sits on most.
 *
 * ⚠ Choice controls are set by their index: knee Hard 0, Cubic 1, Tanh 2, Arctan 3; oversampling
 * 2× 0, 4× 1, 8× 2, 16× 3; mode Clip 0, Swell 1, Slam 2; release Slow 0, Fast 1.
 */

import { knob, row } from './row.mjs';

const DRIVE = knob('Drive', 'drive');
const CEILING = knob('Ceiling', 'ceiling');
const MIX = knob('Mix', 'mix');
const CURVE = knob('Curve', 'curve');
const SQUASH = knob('Squash', 'squash');
const GRIT = knob('Grit', 'grit');
const TONE = knob('Tone', 'high_cut');
const OUT = knob('Output', 'output');

export default {
  device: 'clipper',
  category: 'drums',
  count: 13,
  note: "Wavelyne Clipper's factory library (TASK-653; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'output', min: -24, max: 12 },
  presets: [
    // ── Clip: peaks taken off ──────────────────────────────────────────────────────────
    row('Drum Bus Peak Shave', ['clip', 'drum bus'], 'pop', 'transparent', [DRIVE, CEILING, OUT], {
      drive: 4,
      ceiling: -1,
      knee: 0,
      knee_width: 3,
      oversample: 2,
    }),
    row('Snare Crack Clip', ['clip', 'snare'], 'rock', 'cracking', [DRIVE, CEILING, OUT], {
      drive: 9,
      ceiling: -2,
      knee: 0,
      knee_width: 1,
      oversample: 2,
    }),
    row('Kick Square Off', ['clip', 'kick'], 'trap', 'square', [DRIVE, MIX, OUT], {
      drive: 12,
      ceiling: -3,
      knee: 1,
      bias: 0.12,
      oversample: 3,
    }),
    row('Round Tanh Edge', ['clip', 'mix bus'], 'any', 'warm', [DRIVE, MIX, OUT], {
      drive: 7,
      ceiling: -1.5,
      knee: 2,
      oversample: 1,
    }),
    row('Arctan Parallel Glue', ['clip', 'drum bus'], 'funk', 'glued', [DRIVE, MIX, OUT], {
      drive: 16,
      ceiling: -4,
      knee: 3,
      mix: 55,
      oversample: 2,
    }),
    // ── Swell: denser and louder ────────────────────────────────────────────────────────
    row('Swell Gentle Lift', ['swell', 'mix bus'], 'pop', 'dense', [CURVE, DRIVE, OUT], {
      mode: 1,
      drive: 3,
      curve: -25,
      oversample: 2,
    }),
    row('Swell Loud And Even', ['swell', 'master'], 'edm', 'loud', [CURVE, DRIVE, OUT], {
      mode: 1,
      drive: 6,
      curve: 30,
      internal_headroom: 1,
      oversample: 2,
    }),
    row('Swell Three Band Drums', ['swell', 'drum bus'], 'hip-hop', 'punchy', [CURVE, DRIVE, OUT], {
      mode: 1,
      drive: 5,
      curve: 10,
      bands: 1,
      oversample: 2,
    }),
    // ── Slam: the level crushed ─────────────────────────────────────────────────────────
    row('Slam Room Crush', ['crush', 'room mics'], 'rock', 'crushed', [SQUASH, GRIT, TONE, OUT], {
      mode: 2,
      squash: 70,
      grit: 40,
      release: 0,
      high_cut: 9000,
    }),
    row('Slam Fast Pump', ['crush', 'drum bus'], 'electronic', 'pumping', [SQUASH, GRIT, OUT], {
      mode: 2,
      squash: 85,
      grit: 25,
      release: 1,
    }),
    row('Slam Dusty Break', ['crush', 'breakbeat'], 'lo-fi', 'dusty', [SQUASH, GRIT, TONE, OUT], {
      mode: 2,
      squash: 60,
      grit: 65,
      release: 1,
      high_cut: 4200,
    }),
    row('Slam Parallel Smash', ['crush', 'drum bus'], 'hip-hop', 'parallel', [SQUASH, MIX, OUT], {
      mode: 2,
      squash: 95,
      grit: 50,
      mix: 40,
    }),
    row('Slam Wide Unlinked', ['crush', 'overheads'], 'indie', 'wide', [SQUASH, GRIT, OUT], {
      mode: 2,
      squash: 75,
      grit: 35,
      channel_link: 0,
      release: 0,
      high_cut: 14000,
    }),
  ],
};
