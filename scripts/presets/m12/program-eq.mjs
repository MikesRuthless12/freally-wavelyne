/**
 * ⛔ **Wavelyne Program EQ's factory library** — 10 presets, the count of its primary
 * reference's (the passive tube program EQ pair, TASK-602's register: 10, provisional — its
 * larger menu by a published review; the owner counts the plugin's own browser). Composed for
 * the four jobs a program EQ is put on, each through the phrase it is for (`phrase`):
 *
 * - **the voice**: sheen and air on the boost with the low cut under it, and the mid section's
 *   forward peak with the box dipped out;
 * - **the drums**: the low boost and cut on one corner (the lift under, the dip above — the
 *   network's own trick), the high-mid crack on a snare, and a drum bus's weight and snap;
 * - **the mix bus**: silk on the top, and the broadcast curves' punch;
 * - **the master**: air above the band, a warm tilt through the iron, and a gentle V.
 *
 * Each one leans on what this device does that a parametric does not: the boost and cut that
 * interact (`ℓ(B)`, TASK-628's circuit model), the stepped mid network, the curve families, and
 * the make-up stage's colours. ⚠ The output is the level match's (`m12-levels.json`); drive and
 * colour are part of each sound.
 */

import { knob, row } from './row.mjs';

const LOW = { hz20: 0, hz30: 1, hz60: 2, hz100: 3 };
const BOOST = { k3: 0, k4: 1, k5: 2, k8: 3, k10: 4, k12: 5, k16: 6 };
const CUT = { k5: 0, k10: 1, k20: 2 };
const LOW_PEAK = { hz200: 0, hz300: 1, hz500: 2, hz700: 3, k1: 4 };
const DIP = { hz200: 0, hz300: 1, hz500: 2, hz700: 3, k1: 4, k1_5: 5, k2: 6, k3: 7, k4: 8 };
const HIGH_PEAK = { k1_5: 0, k2: 1, k3: 2, k4: 3, k5: 4 };
const STAGE = {
  clean: 0,
  tube: 1,
  transistor: 2,
  open: 3,
  warm: 4,
  edge: 5,
  shine: 6,
  transformer: 7,
  iron: 8,
  transient: 9,
};
const TONE_MID = { hz700: 0, k1: 1, k1_5: 2, k2_3: 3, k3_5: 4, k5_6: 5 };
const CURVE = { broadcast: 0, proportional: 1, asymmetric: 2, gentle: 3, inverse: 4, surgical: 5 };
const AIR = { k10: 0, k20: 1, k40: 2 };

const LOW_BOOST = knob('Low Boost', 'low_boost');
const LOW_CUT = knob('Low Cut', 'low_cut');
const HIGH_BOOST = knob('High Boost', 'high_boost');
const HIGH_CUT = knob('High Cut', 'high_cut');
const DRIVE = knob('Drive', 'drive');
const PEAK = knob('High Peak', 'high_peak');
const DIP_KNOB = knob('Dip', 'dip');
const AIR_KNOB = knob('Air', 'air');
const TILT = knob('Tilt', 'tilt');
const TONE_LOW = knob('Low', 'tone_low');
const TONE_HIGH = knob('High', 'tone_high');

/** One Program EQ preset, heard through `phrase`. */
const p = (name, kind, genre, character, macros, phrase, set) => ({
  ...row(name, kind, genre, character, macros, set),
  phrase,
});

const presets = [
  // ── The voice ─────────────────────────────────────────────────────────────────────────────
  p(
    'Vocal Sheen Over A Trimmed Low',
    'lead vocal',
    'pop',
    'silky',
    [HIGH_BOOST, LOW_CUT, DRIVE],
    'vocal',
    {
      low_freq: LOW.hz100,
      low_cut: 4,
      high_boost: 5,
      boost_band: BOOST.k10,
      bandwidth: 0.5,
      high_cut: 1.5,
      high_cut_freq: CUT.k20,
      dip: 2,
      dip_freq: DIP.hz300,
      stage: STAGE.tube,
      drive: 4,
    },
  ),
  p(
    'Vocal Forward, Box Dipped',
    'lead vocal',
    'rock',
    'forward',
    [PEAK, DIP_KNOB, DRIVE],
    'vocal',
    {
      high_pass: 85,
      high_peak: 4,
      high_peak_freq: HIGH_PEAK.k3,
      dip: 3.5,
      dip_freq: DIP.hz500,
      low_peak: 1.5,
      low_peak_freq: LOW_PEAK.hz200,
      stage: STAGE.transformer,
      drive: 3,
    },
  ),
  // ── The drums ─────────────────────────────────────────────────────────────────────────────
  p('Kick Boost And Tuck', 'kick', 'hip-hop', 'deep', [LOW_BOOST, LOW_CUT, HIGH_BOOST], 'drums', {
    low_freq: LOW.hz60,
    low_boost: 8,
    low_cut: 6,
    high_boost: 4,
    boost_band: BOOST.k4,
    bandwidth: 1.2,
    dip: 4,
    dip_freq: DIP.hz300,
    stage: STAGE.tube,
    drive: 3,
  }),
  p('Snare Crack, Ring Held Back', 'snare', 'rock', 'cracking', [PEAK, DIP_KNOB, DRIVE], 'drums', {
    high_pass: 70,
    high_pass_slope: 1,
    high_peak: 5,
    high_peak_freq: HIGH_PEAK.k4,
    dip: 4,
    dip_freq: DIP.hz700,
    low_peak: 3,
    low_peak_freq: LOW_PEAK.hz200,
    stage: STAGE.edge,
    drive: 5,
  }),
  p(
    'Drum Bus Weight And Snap',
    'drum bus',
    'funk',
    'punchy',
    [LOW_BOOST, HIGH_BOOST, DRIVE],
    'drums',
    {
      low_freq: LOW.hz100,
      low_boost: 4,
      high_boost: 6,
      boost_band: BOOST.k5,
      bandwidth: 0.9,
      high_cut: 3,
      high_cut_freq: CUT.k20,
      stage: STAGE.transistor,
      drive: 6,
      boost_saturation: 1,
    },
  ),
  // ── The mix bus ───────────────────────────────────────────────────────────────────────────
  p('Mix Bus Silk', 'mix bus', 'pop', 'smooth', [HIGH_BOOST, HIGH_CUT, LOW_BOOST], 'mix', {
    low_freq: LOW.hz30,
    low_boost: 2.5,
    high_boost: 3,
    boost_band: BOOST.k16,
    bandwidth: 0.4,
    high_cut: 1,
    high_cut_freq: CUT.k20,
    stage: STAGE.tube,
    drive: 2,
  }),
  p('Mix Bus Broadcast Punch', 'mix bus', 'rock', 'punchy', [TONE_LOW, TONE_HIGH, DRIVE], 'mix', {
    tone_curve: CURVE.broadcast,
    tone_steps: 1,
    tone_low: 3,
    tone_low_freq: 60,
    tone_mid: 2,
    tone_mid_freq: TONE_MID.k2_3,
    tone_high: 2.5,
    tone_high_freq: 10_000,
    stage: STAGE.transistor,
    drive: 4,
  }),
  // ── The master ────────────────────────────────────────────────────────────────────────────
  p('Master Air Above The Band', 'master', 'pop', 'airy', [AIR_KNOB, LOW_BOOST], 'master', {
    air: 3.5,
    air_freq: AIR.k20,
    low_freq: LOW.hz30,
    low_boost: 2,
    low_cut: 1.5,
    stage: STAGE.open,
    drive: 1,
  }),
  p('Master Warm Iron Tilt', 'master', 'soul', 'warm', [TILT, DRIVE], 'master', {
    tilt: -1.5,
    low_freq: LOW.hz60,
    low_boost: 1.5,
    low_pass: 20_000,
    low_pass_slope: 1,
    stage: STAGE.iron,
    drive: 3,
  }),
  p('Master Gentle Smile', 'master', 'edm', 'bright', [TILT, AIR_KNOB], 'master', {
    tilt: 1.5,
    tilt_mode: 1,
    air: 1.5,
    air_freq: AIR.k40,
    stage: STAGE.shine,
    drive: 2,
  }),
];

export default {
  device: 'program_eq',
  category: 'mix',
  note: "Wavelyne Program EQ's factory library (TASK-634; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'output', min: -18, max: 18 },
  presets,
};
