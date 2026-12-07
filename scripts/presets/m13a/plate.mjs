/**
 * ⛔ **Wavelyne Plate's factory library** — its primary reference's count, 50 (the register's
 * `superplate` row; **provisional**: the reference's own count is unpublished, 50 is the bar until
 * the owner counts its browser). Families by use: **vocals**, **drums**, **instruments** and
 * **special** (infinite, warbled, twin, driven, ducked, filtered), across the device's fifteen
 * plate types. Rendered through the vocal phrase, whose gaps let a tail be heard.
 *
 * ⚠ The Output is the plate's own trim, so a level trim moves the loudness less than a decibel a
 * decibel (`follow` says by how much, and the loop takes a few passes), and it changes the tail
 * against the dry: so it is used only to bring a preset inside 1.5 LU of the dry phrase
 * (`window`), never to chase it to zero.
 *
 * ⚠ Choice controls are set by their index. Plate: Steel 0, Thin Sheet 1, Punchy Steel 2, Bright
 * Alloy 3, Stainless 4, Dark Steel 5, Distant Steel 6, Sharp Steel 7, Dense Sheet 8, Deep Sheet 9,
 * Long Air 10, Light Sheet 11, Dark Sheet 12, Boom Sheet 13, Plate Chamber 14. Damper Off 0, then
 * positions 1 (hard on the sheet) … 11. Preamp Clean 0, Tube 1, Solid State 2, Hybrid 3. Bass cut
 * Off 0, Low 1, Mid 2, High 3. Slopes 6 dB 0, 12 dB 1, 24 dB 2. Inputs Mono 0, Stereo 1, Twin 2.
 * Mix law Linear 0, Return 1. Chorus position Before 0, After 1. Switches Off 0, On 1.
 */

import { knob, row } from './row.mjs';

const DECAY = knob('Decay', 'decay');
const PRE = knob('Pre-Delay', 'predelay');
const DAMP = knob('Damping', 'damping');
const MIX = knob('Mix', 'mix');
const DRIVE = knob('Drive', 'drive');
const WARBLE = knob('Warble', 'warble');
const CHORUS = knob('Chorus', 'chorus');

/** The macros most plates share. */
const CORE = [DECAY, PRE, DAMP, MIX];

/**
 * A plate of `type` with `set` on top, mixed by the **return law**: the dry kept whole and the
 * plate added at the mix, as a plate on a send is heard — so a preset keeps its dry's level and
 * its Mix means how much plate, not how much dry is taken away.
 */
const plate = (type, set) => ({ plate: type, mix_law: 1, ...set });

export default {
  device: 'plate',
  category: 'vocal',
  count: 50,
  note: "Wavelyne Plate's factory library (TASK-653; the gate: TASK-604, crate::factory::gate). Its bar (50) is provisional: see the register's superplate row.",
  level: { param: 'output', min: -24, max: 24, follow: 0.5, window: 1.5 },
  presets: [
    // ── Vocals ──────────────────────────────────────────────────────────────────────────
    row(
      'Lead Vocal Steel',
      ['vocal plate', 'vocal'],
      'pop',
      'classic',
      CORE,
      plate(0, {
        decay: 1.8,
        predelay: 25,
        mix: 18,
      }),
    ),
    row(
      'Breathy Thin Sheet',
      ['vocal plate', 'vocal'],
      'r&b',
      'breathy',
      CORE,
      plate(1, {
        decay: 1.5,
        predelay: 30,
        high_cut: 14000,
        mix: 18,
      }),
    ),
    row(
      'Ballad Long Air',
      ['vocal plate', 'vocal'],
      'ballad',
      'long',
      CORE,
      plate(10, {
        decay: 3.5,
        predelay: 40,
        mix: 22,
      }),
    ),
    row(
      'Rap Vocal Short Plate',
      ['vocal plate', 'vocal'],
      'hip-hop',
      'short',
      CORE,
      plate(2, {
        decay: 0.8,
        predelay: 10,
        low_cut: 300,
        mix: 14,
      }),
    ),
    row(
      'Dark Soul Plate',
      ['vocal plate', 'vocal'],
      'soul',
      'dark',
      CORE,
      plate(5, {
        decay: 2.2,
        damping: 5,
        mix: 20,
      }),
    ),
    row(
      'Bright Alloy Vocal',
      ['vocal plate', 'vocal'],
      'pop',
      'bright',
      CORE,
      plate(3, {
        decay: 1.6,
        treble: 3,
        mix: 16,
      }),
    ),
    row(
      'Ducking Lead Plate',
      ['vocal plate', 'vocal'],
      'edm',
      'ducking',
      CORE,
      plate(0, {
        decay: 2.4,
        decay_ducking: 1,
        threshold: -30,
        target_decay: 0.4,
        mix: 22,
      }),
    ),
    row(
      'Distant Steel Backing',
      ['vocal plate', 'backing vocals'],
      'indie',
      'distant',
      CORE,
      plate(6, {
        decay: 2,
        predelay: 60,
        mix: 24,
      }),
    ),
    row(
      'Stainless Shine',
      ['vocal plate', 'vocal'],
      'pop',
      'shiny',
      CORE,
      plate(4, {
        decay: 2.6,
        mix: 18,
      }),
    ),
    row(
      'Harmony Dense Sheet',
      ['vocal plate', 'backing vocals'],
      'gospel',
      'dense',
      CORE,
      plate(8, {
        decay: 3,
        mix: 24,
      }),
    ),
    row(
      'Light Sheet Whisper',
      ['vocal plate', 'vocal'],
      'folk',
      'soft',
      CORE,
      plate(11, {
        decay: 1.2,
        mix: 16,
      }),
    ),
    row(
      'Warm Valve Plate',
      ['vocal plate', 'vocal'],
      'soul',
      'warm',
      [...CORE, DRIVE],
      plate(0, {
        preamp: 1,
        drive: 25,
        decay: 1.9,
        mix: 20,
      }),
    ),
    row(
      'Spoken Word Plate',
      ['vocal plate', 'voice-over'],
      'podcast',
      'subtle',
      CORE,
      plate(12, {
        decay: 0.6,
        mix: 12,
      }),
    ),
    row(
      'Chamber Plate Vocal',
      ['vocal plate', 'vocal'],
      'classic soul',
      'roomy',
      CORE,
      plate(14, {
        // ⚠ Re-voiced 2026-12-05: its type's own size retired (no live patent); roomy by a later,
        // longer tail.
        decay: 2.5,
        predelay: 35,
        mix: 20,
      }),
    ),
    // ── Drums ───────────────────────────────────────────────────────────────────────────
    row(
      'Snare Crack Plate',
      ['drum plate', 'snare'],
      'rock',
      'cracking',
      CORE,
      plate(7, {
        decay: 1,
        predelay: 0,
        low_cut: 250,
        mix: 20,
      }),
    ),
    row(
      'Snare Fat Plate',
      ['drum plate', 'snare'],
      'funk',
      'fat',
      CORE,
      plate(13, {
        decay: 1.4,
        mix: 22,
      }),
    ),
    row(
      'Tom Bloom Plate',
      ['drum plate', 'toms'],
      'rock',
      'blooming',
      CORE,
      plate(9, {
        decay: 1.8,
        mix: 20,
      }),
    ),
    row(
      'Clap Shine Plate',
      ['drum plate', 'claps'],
      'house',
      'shiny',
      CORE,
      plate(3, {
        decay: 1.1,
        high_cut: 15000,
        mix: 18,
      }),
    ),
    row(
      'Drum Chamber Plate',
      ['drum plate', 'drum bus'],
      'indie',
      'roomy',
      CORE,
      plate(14, {
        decay: 1,
        mix: 18,
      }),
    ),
    row(
      'Damped Snare Snap',
      ['drum plate', 'snare'],
      'pop',
      'tight',
      [MIX, PRE],
      plate(2, {
        damper: 2,
        mix: 22,
      }),
    ),
    row(
      'Kick Body Plate',
      ['drum plate', 'kick'],
      'hip-hop',
      'weighty',
      CORE,
      plate(13, {
        decay: 0.7,
        low_cut: 60,
        mix: 14,
      }),
    ),
    row(
      'Hats Air Plate',
      ['drum plate', 'hats'],
      'electronic',
      'airy',
      CORE,
      plate(1, {
        decay: 0.9,
        low_cut: 800,
        mix: 14,
      }),
    ),
    row(
      'Percussion Stainless',
      ['drum plate', 'percussion'],
      'latin',
      'bright',
      CORE,
      plate(4, {
        decay: 1.3,
        mix: 18,
      }),
    ),
    row(
      'Big Eighties Snare',
      ['drum plate', 'snare'],
      'eighties',
      'huge',
      CORE,
      plate(7, {
        decay: 2.2,
        predelay: 15,
        mix: 26,
      }),
    ),
    row(
      'Dark Drum Bus Plate',
      ['drum plate', 'drum bus'],
      'lo-fi',
      'dark',
      CORE,
      plate(5, {
        decay: 1.2,
        high_cut: 6000,
        mix: 16,
      }),
    ),
    row(
      'Gritty Snare Plate',
      ['drum plate', 'snare'],
      'garage rock',
      'gritty',
      [...CORE, DRIVE],
      plate(2, {
        preamp: 2,
        drive: 45,
        decay: 1.1,
        mix: 20,
      }),
    ),
    // ── Instruments ─────────────────────────────────────────────────────────────────────
    row(
      'Acoustic Guitar Plate',
      ['instrument plate', 'acoustic guitar'],
      'folk',
      'natural',
      CORE,
      plate(0, {
        decay: 1.6,
        mix: 18,
      }),
    ),
    row(
      'Piano Long Air',
      ['instrument plate', 'piano'],
      'ballad',
      'spacious',
      CORE,
      plate(10, {
        decay: 2.8,
        mix: 20,
      }),
    ),
    row(
      'Strings Deep Sheet',
      ['instrument plate', 'strings'],
      'cinematic',
      'deep',
      CORE,
      plate(9, {
        decay: 3.2,
        mix: 24,
      }),
    ),
    row(
      'Synth Lead Alloy',
      ['instrument plate', 'synth lead'],
      'synthwave',
      'bright',
      CORE,
      plate(3, {
        decay: 1.8,
        predelay: 30,
        mix: 20,
      }),
    ),
    row(
      'Organ Dense Sheet',
      ['instrument plate', 'organ'],
      'gospel',
      'thick',
      CORE,
      plate(8, {
        decay: 2.4,
        mix: 22,
      }),
    ),
    row(
      'Electric Piano Shimmer',
      ['instrument plate', 'electric piano'],
      'neo-soul',
      'shimmering',
      [...CORE, CHORUS],
      plate(11, {
        decay: 1.6,
        chorus: 30,
        mix: 20,
      }),
    ),
    row(
      'Horn Section Plate',
      ['instrument plate', 'horns'],
      'funk',
      'punchy',
      CORE,
      plate(2, {
        decay: 1.4,
        mix: 18,
      }),
    ),
    row(
      'Bass Safe Plate',
      ['instrument plate', 'bass'],
      'r&b',
      'clean',
      CORE,
      plate(0, {
        bass_cut: 3,
        decay: 1.2,
        mix: 14,
      }),
    ),
    row(
      'Guitar Solo Distant',
      ['instrument plate', 'electric guitar'],
      'rock',
      'soaring',
      CORE,
      plate(6, {
        decay: 2.5,
        predelay: 80,
        mix: 22,
      }),
    ),
    row(
      'Pad Dark Sheet',
      ['instrument plate', 'pad'],
      'ambient',
      'dark',
      CORE,
      plate(12, {
        decay: 4,
        mix: 26,
      }),
    ),
    row(
      'Pluck Sharp Steel',
      ['instrument plate', 'pluck'],
      'edm',
      'sharp',
      CORE,
      plate(7, {
        decay: 1.2,
        mix: 18,
      }),
    ),
    row(
      'Choir Plate Chamber',
      ['instrument plate', 'choir'],
      'sacred',
      'wide',
      CORE,
      plate(14, {
        decay: 2.6,
        mix: 24,
      }),
    ),
    // ── Special ─────────────────────────────────────────────────────────────────────────
    row(
      'Endless Steel Hold',
      ['special', 'pad'],
      'drone',
      'endless',
      [MIX, DAMP],
      plate(0, {
        infinite: 1,
        damping: 4,
        mix: 12,
      }),
    ),
    row(
      'Warbled Tape Plate',
      ['special', 'keys'],
      'lo-fi',
      'warbled',
      [...CORE, WARBLE],
      plate(0, {
        warble: 60,
        rate: 0.5,
        decay: 2,
        mix: 22,
      }),
    ),
    row(
      'Twin Plates Wide',
      ['special', 'guitar'],
      'shoegaze',
      'wide',
      CORE,
      plate(4, {
        inputs: 2,
        pickup_spread: 100,
        decay: 2.2,
        mix: 22,
      }),
    ),
    row(
      'Driven Hybrid Plate',
      ['special', 'drums'],
      'industrial',
      'driven',
      [...CORE, DRIVE],
      plate(2, {
        preamp: 3,
        drive: 70,
        noise: -60,
        decay: 1.5,
        mix: 20,
      }),
    ),
    row(
      'Chorus After Plate',
      ['special', 'synth'],
      'dream pop',
      'chorused',
      [...CORE, CHORUS],
      plate(10, {
        chorus: 70,
        decay: 2.4,
        mix: 22,
      }),
    ),
    row(
      'Hum And Hiss Plate',
      ['special', 'vocal'],
      'vintage',
      'noisy',
      CORE,
      plate(5, {
        preamp: 1,
        noise: -52,
        decay: 1.8,
        mix: 20,
      }),
    ),
    row(
      'Cross-Fed Stereo Plate',
      ['special', 'stereo bus'],
      'pop',
      'blended',
      CORE,
      plate(11, {
        inputs: 1,
        cross_feed: 60,
        decay: 2.4,
        mix: 20,
      }),
    ),
    row(
      'Telephone Band Plate',
      ['special', 'vocal'],
      'alternative',
      'narrow',
      CORE,
      plate(3, {
        post_eq: 1,
        band1_frequency: 400,
        band1_gain: -12,
        band2_frequency: 1500,
        band2_gain: 6,
        band3_frequency: 5000,
        band3_gain: -12,
        decay: 1.6,
        mix: 24,
      }),
    ),
    row(
      'Sixty Second Sheet',
      ['special', 'pad'],
      'ambient',
      'vast',
      CORE,
      plate(10, {
        decay: 20,
        damping: 6,
        mix: 16,
      }),
    ),
    row(
      'Tight Damper Plate',
      ['special', 'vocal'],
      'pop',
      'tight',
      [MIX, PRE],
      plate(0, {
        damper: 1,
        mix: 20,
      }),
    ),
    row(
      'Steep Band Plate',
      ['special', 'vocal'],
      'indie',
      'focused',
      CORE,
      plate(8, {
        low_cut: 400,
        low_cut_slope: 2,
        high_cut: 5000,
        high_cut_slope: 2,
        decay: 2,
        mix: 24,
      }),
    ),
    row(
      'Tight Sheet Ring',
      ['special', 'percussion'],
      'experimental',
      'metallic',
      [DAMP, DECAY, MIX],
      plate(7, {
        driver: 0.9,
        decay: 1.5,
        mix: 20,
      }),
    ),
  ],
};
