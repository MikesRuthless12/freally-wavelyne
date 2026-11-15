/**
 * ⛔ **Wavelyne Tape's factory library** — its primary reference's count, 50 (the register's
 * `waves-tape` row; **provisional**: no count is published, 50 is the bar until the owner counts
 * the reference's own browser). Families by **era** (the machine: its speed, its oxide, its
 * record and playback curves, its compander) and by **use**: mastering, the mix bus, drums,
 * vocals, bass and keys, worn and lo-fi decks, and the machine's own echo. Rendered through the
 * mix phrase (a pop beat, a bass, a pad and a sung line), which is what a tape machine sits on.
 *
 * ⚠ Choice controls are set by their index: speed 7.5 ips 0, 15 ips 1, 30 ips 2; formulation
 * Type I 0, Type II 1, Type IV 2, Aged 3; path Tape 0, Circuits Only 1, Full Band 2; record EQ
 * Flat 0, International Slow 1, International Fast 2, American 3, Mastering 4; playback EQ Same as
 * Record 0, then the record list from 1; encoder Off 0, Four Band 1, Treble Bands 2, Sliding Band
 * 3, Wide Studio 4, Wide Home 5; decoder Off 0, Same as Encoder 1, then the encoder list from 2;
 * echo Off 0, Slap 1, Feedback 2, Ping-Pong 3; sync Free 0, 1/16 1, 1/8T 2, 1/8 3, 1/4T 4, 1/4 5,
 * 1/2 6, 1 bar 7; stereo tracks Matched 0, Per Side 1; switches Off 0, On 1.
 */

import { knob, row } from './row.mjs';

const INPUT = knob('Drive', 'input');
const BIAS = knob('Bias', 'bias');
const BUMP = knob('Head Bump', 'head_bump');
const HF = knob('HF Loss', 'hf_loss');
const WOW = knob('Wow', 'wow');
const FLUTTER = knob('Flutter', 'flutter');
const HISS = knob('Hiss', 'hiss');
const SAT = knob('Saturation', 'saturation');
const MIX = knob('Mix', 'mix');
const OUT = knob('Output', 'output');
const ECHO_MIX = knob('Echo Mix', 'echo_mix');
const ECHO_FB = knob('Repeats', 'echo_feedback');
const WEAR = knob('Wear', 'wear');

/** The machines, by era: what each sets before a use moves it. */
const MASTER_30 = { speed: 2, formulation: 2, record_eq: 4, wow: 3, flutter: 4, hiss: -110 };
const STUDIO_15_US = { speed: 1, formulation: 1, record_eq: 3, wow: 8, flutter: 12, hiss: -100 };
const STUDIO_15_EU = { speed: 1, formulation: 1, record_eq: 2, wow: 8, flutter: 12, hiss: -100 };
const SIXTIES_15 = { speed: 1, formulation: 0, record_eq: 2, wow: 15, flutter: 20, hiss: -88 };
const SEVENTIES_15 = { speed: 1, formulation: 0, record_eq: 3, wow: 12, flutter: 16, hiss: -92 };
const SLOW_7 = { speed: 0, formulation: 0, record_eq: 1, wow: 22, flutter: 25, hiss: -84 };
const WORN = { speed: 0, formulation: 3, record_eq: 1, wow: 45, flutter: 40, hiss: -70, wear: 0.7 };

export default {
  device: 'tape',
  category: 'mix',
  count: 50,
  note: "Wavelyne Tape's factory library (TASK-653; the gate: TASK-604, crate::factory::gate). Its bar (50) is provisional: see the register's waves-tape row.",
  level: { param: 'output', min: -18, max: 18 },
  presets: [
    // ── Mastering: thirty inches, the quietest oxide ─────────────────────────────────────
    row('Master Thirty Clean', ['mastering', 'master'], 'any', 'transparent', [INPUT, BUMP, OUT], {
      ...MASTER_30,
      input: 0,
      head_bump: 1.2,
      hf_loss: 19,
    }),
    row('Master Thirty Warm', ['mastering', 'master'], 'pop', 'warm', [INPUT, BUMP, OUT], {
      ...MASTER_30,
      input: 4,
      head_bump: 2.5,
      hf_loss: 16,
      saturation: 15,
    }),
    row('Master Glue Thirty', ['mastering', 'master'], 'rock', 'glued', [INPUT, SAT, OUT], {
      ...MASTER_30,
      input: 7,
      calibration: 400,
      saturation: 25,
      soft_clip: 1,
    }),
    row('Master Air Lift', ['mastering', 'master'], 'edm', 'airy', [INPUT, OUT], {
      ...MASTER_30,
      input: 2,
      pre_emphasis: 45,
      hf_loss: 20,
      head_bump: 0.8,
    }),
    row('Master Round Lows', ['mastering', 'master'], 'hip-hop', 'round', [BUMP, INPUT, OUT], {
      ...MASTER_30,
      input: 3,
      head_bump: 5,
      hf_loss: 15,
    }),
    row('Master Compander Sheen', ['mastering', 'master'], 'pop', 'polished', [INPUT, OUT], {
      ...MASTER_30,
      encoder: 4,
      decoder: 1,
      compander_mix: 100,
      input: 3,
    }),
    // ── The mix bus: fifteen inches ──────────────────────────────────────────────────────
    row('Bus Fifteen American', ['mix bus', 'bus'], 'rock', 'punchy', [INPUT, BUMP, OUT], {
      ...STUDIO_15_US,
      input: 5,
      head_bump: 3.5,
    }),
    row('Bus Fifteen European', ['mix bus', 'bus'], 'pop', 'smooth', [INPUT, HF, OUT], {
      ...STUDIO_15_EU,
      input: 4,
      head_bump: 2,
      hf_loss: 13,
    }),
    row('Bus Gentle Glue', ['mix bus', 'bus'], 'any', 'subtle', [INPUT, MIX, OUT], {
      ...STUDIO_15_US,
      input: 2,
      mix: 60,
    }),
    row('Bus Pushed Hard', ['mix bus', 'bus'], 'rock', 'driven', [INPUT, SAT, OUT], {
      ...STUDIO_15_US,
      input: 11,
      saturation: 35,
      calibration: 520,
    }),
    row('Bus Sixties Valve', ['mix bus', 'bus'], 'soul', 'vintage', [INPUT, BIAS, OUT], {
      ...SIXTIES_15,
      input: 6,
      bias: 0.4,
      headroom: 12,
      hf_loss: 10,
    }),
    row('Bus Seventies Fat', ['mix bus', 'bus'], 'funk', 'fat', [INPUT, BUMP, OUT], {
      ...SEVENTIES_15,
      input: 7,
      head_bump: 6,
      hf_loss: 12,
    }),
    row('Bus Circuits Only', ['mix bus', 'bus'], 'pop', 'colour', [INPUT, OUT], {
      ...STUDIO_15_US,
      path: 1,
      input: 9,
      headroom: 8,
    }),
    row('Bus Full Band Drive', ['mix bus', 'bus'], 'electronic', 'open', [INPUT, SAT, OUT], {
      ...STUDIO_15_EU,
      path: 2,
      input: 8,
      saturation: 30,
    }),
    // ── Drums ────────────────────────────────────────────────────────────────────────────
    row('Drums Hit The Tape', ['drums', 'drum bus'], 'rock', 'compressed', [INPUT, BUMP, OUT], {
      ...STUDIO_15_US,
      input: 13,
      calibration: 600,
      head_bump: 4,
    }),
    row('Drums Soft Transients', ['drums', 'drum bus'], 'r&b', 'rounded', [INPUT, BIAS, OUT], {
      ...SEVENTIES_15,
      input: 9,
      bias: 0.3,
      soft_clip: 1,
    }),
    row('Drums Seven Inch Thud', ['drums', 'drum bus'], 'hip-hop', 'thuddy', [INPUT, BUMP, OUT], {
      ...SLOW_7,
      input: 10,
      head_bump: 7,
      hf_loss: 7,
    }),
    row('Drums Bright Overheads', ['drums', 'overheads'], 'indie', 'bright', [INPUT, HF, OUT], {
      ...STUDIO_15_EU,
      input: 5,
      pre_emphasis: 60,
      hf_loss: 18,
      saturation: 40,
    }),
    row('Drums Parallel Squash', ['drums', 'drum bus'], 'funk', 'parallel', [INPUT, MIX, OUT], {
      ...SEVENTIES_15,
      input: 16,
      calibration: 800,
      mix: 45,
    }),
    row('Drums Metal Oxide Snap', ['drums', 'snare'], 'pop', 'snappy', [INPUT, SAT, OUT], {
      ...MASTER_30,
      formulation: 2,
      speed: 1,
      input: 8,
      saturation: 55,
    }),
    // ── Vocals ───────────────────────────────────────────────────────────────────────────
    row('Vocal Velvet', ['vocals', 'vocal'], 'soul', 'velvet', [INPUT, HF, OUT], {
      ...SEVENTIES_15,
      input: 4,
      hf_loss: 11,
      head_bump: 1.5,
    }),
    row('Vocal Forward Push', ['vocals', 'vocal'], 'pop', 'present', [INPUT, SAT, OUT], {
      ...STUDIO_15_US,
      input: 6,
      pre_emphasis: 35,
      saturation: 30,
    }),
    row('Vocal Old Radio Tape', ['vocals', 'vocal'], 'lo-fi', 'nostalgic', [INPUT, WOW, OUT], {
      ...SLOW_7,
      input: 8,
      hf_loss: 5,
      head_bump: 0,
      wow: 30,
    }),
    row('Vocal Sixties Double', ['vocals', 'vocal'], 'rock', 'vintage', [ECHO_MIX, INPUT, OUT], {
      ...SIXTIES_15,
      input: 5,
      echo: 1,
      echo_time: 32,
      echo_mix: 45,
    }),
    // ── Bass and keys ────────────────────────────────────────────────────────────────────
    row('Bass Bump Thirty', ['bass', 'bass'], 'r&b', 'deep', [BUMP, INPUT, OUT], {
      ...MASTER_30,
      speed: 2,
      head_bump: 7.5,
      input: 5,
    }),
    row('Bass Growl Fifteen', ['bass', 'bass'], 'rock', 'growling', [INPUT, SAT, OUT], {
      ...SEVENTIES_15,
      input: 12,
      saturation: 45,
      head_bump: 4.5,
    }),
    row('Bass Soft Felt', ['bass', 'bass'], 'neo-soul', 'soft', [INPUT, HF, OUT], {
      ...SLOW_7,
      input: 6,
      hf_loss: 6,
      head_bump: 5,
      wow: 10,
      flutter: 10,
    }),
    row('Keys Seventies Warmth', ['keys', 'keys'], 'soul', 'warm', [INPUT, WOW, OUT], {
      ...SEVENTIES_15,
      input: 5,
      wow: 25,
      hf_loss: 9,
    }),
    row('Guitar Crunch Tape', ['guitar', 'guitar'], 'rock', 'crunchy', [INPUT, SAT, OUT], {
      ...STUDIO_15_US,
      input: 15,
      saturation: 60,
      headroom: 6,
    }),
    row('Synth Chrome Sheen', ['synth', 'synth'], 'synthwave', 'sheen', [INPUT, OUT], {
      ...STUDIO_15_EU,
      formulation: 1,
      speed: 0,
      encoder: 3,
      decoder: 1,
      input: 4,
      pre_emphasis: 25,
    }),
    // ── Worn and lo-fi decks ────────────────────────────────────────────────────────────
    row('Worn Cassette Dub', ['lo-fi', 'bus'], 'lo-fi', 'worn', [WOW, FLUTTER, HISS, WEAR], {
      ...WORN,
      input: 6,
      hf_loss: 4,
    }),
    row('Warped Summer Reel', ['lo-fi', 'keys'], 'chillhop', 'warped', [WOW, FLUTTER, MIX], {
      ...WORN,
      wow: 75,
      wow_rate: 60,
      flutter: 30,
      hf_loss: 6,
    }),
    row('Flutter Shiver', ['lo-fi', 'pad'], 'ambient', 'shivering', [FLUTTER, WOW, MIX], {
      ...SLOW_7,
      flutter: 85,
      flutter_rate: 160,
      wow: 10,
      hf_loss: 8,
    }),
    row('Hissy Home Four Track', ['lo-fi', 'bus'], 'bedroom pop', 'hissy', [HISS, INPUT, OUT], {
      ...SLOW_7,
      formulation: 0,
      hiss: -58,
      auto_mute: 0,
      input: 7,
      hf_loss: 5,
    }),
    row('Dropout Memory', ['lo-fi', 'bus'], 'lo-fi', 'damaged', [WEAR, MIX, OUT], {
      ...WORN,
      wear: 1,
      modulation_noise: -60,
      hf_loss: 3.5,
      input: 4,
    }),
    row('Dark Basement Reel', ['lo-fi', 'drum bus'], 'boom bap', 'dark', [INPUT, HF, OUT], {
      ...SLOW_7,
      formulation: 3,
      hf_loss: 3,
      head_bump: 6,
      input: 9,
    }),
    row('Skewed Heads Stereo', ['lo-fi', 'bus'], 'indie', 'phasey', [WOW, OUT], {
      ...SEVENTIES_15,
      left_azimuth: 1.5,
      right_azimuth: -1.2,
      stereo_tracks: 1,
      crosstalk: -35,
    }),
    row('Compander Breathing', ['lo-fi', 'bus'], 'experimental', 'breathing', [INPUT, OUT], {
      ...SLOW_7,
      encoder: 1,
      decoder: 0,
      input: 3,
    }),
    row('Slow Varispeed Sag', ['lo-fi', 'keys'], 'chillhop', 'sagging', [WOW, MIX], {
      ...SLOW_7,
      varispeed: -12,
      wow: 35,
      hf_loss: 7,
    }),
    row('Undecoded Treble Rush', ['lo-fi', 'guitar'], 'shoegaze', 'bright', [INPUT, OUT], {
      ...SEVENTIES_15,
      encoder: 2,
      decoder: 0,
      input: 5,
    }),
    // ── The machine's echo ───────────────────────────────────────────────────────────────
    row('Echo Short Slap', ['echo', 'vocal'], 'rockabilly', 'slapback', [ECHO_MIX, INPUT, OUT], {
      ...SIXTIES_15,
      echo: 1,
      echo_time: 110,
      echo_mix: 50,
      input: 4,
    }),
    row('Echo Quarter Repeats', ['echo', 'guitar'], 'rock', 'rhythmic', [ECHO_MIX, ECHO_FB, OUT], {
      ...SEVENTIES_15,
      echo: 2,
      echo_sync: 5,
      echo_feedback: 40,
      echo_mix: 35,
      echo_high_cut: 5000,
    }),
    row('Echo Dotted Dub', ['echo', 'keys'], 'dub', 'deep', [ECHO_MIX, ECHO_FB, OUT], {
      ...SLOW_7,
      echo: 2,
      echo_sync: 4,
      echo_feedback: 62,
      echo_mix: 40,
      echo_low_cut: 300,
      echo_high_cut: 2800,
    }),
    row(
      'Echo Ping-Pong Eighths',
      ['echo', 'synth'],
      'synthpop',
      'bouncing',
      [ECHO_MIX, ECHO_FB, OUT],
      {
        ...STUDIO_15_EU,
        echo: 3,
        echo_sync: 3,
        echo_feedback: 45,
        echo_mix: 35,
        echo_offset: 12,
      },
    ),
    row('Echo Only Wash', ['echo', 'send'], 'ambient', 'washed', [ECHO_FB, ECHO_MIX, OUT], {
      ...WORN,
      wear: 0.4,
      echo: 2,
      echo_routing: 1,
      echo_time: 420,
      echo_feedback: 70,
      echo_mix: 100,
      echo_high_cut: 3500,
    }),
    row('Echo Tight Doubling', ['echo', 'vocal'], 'pop', 'doubled', [ECHO_MIX, OUT], {
      ...STUDIO_15_US,
      echo: 1,
      echo_time: 45,
      echo_offset: 9,
      echo_mix: 40,
    }),
    // ── More by era ─────────────────────────────────────────────────────────────────────
    row('Fifties Mono Deck', ['era', 'bus'], 'rockabilly', 'mono', [INPUT, HF, OUT], {
      ...SIXTIES_15,
      speed: 0,
      crosstalk: -20,
      hf_loss: 6,
      head_bump: 3,
      input: 6,
    }),
    row('Sixties Studio Reel', ['era', 'bus'], 'sixties soul', 'vintage', [INPUT, BUMP, OUT], {
      ...SIXTIES_15,
      input: 8,
      head_bump: 4,
      hf_loss: 11,
    }),
    row('Eighties Digital Era Tape', ['era', 'bus'], 'synthpop', 'clean', [INPUT, OUT], {
      ...STUDIO_15_US,
      formulation: 2,
      encoder: 5,
      decoder: 1,
      input: 2,
      hf_loss: 18,
    }),
    row('Nineties Demo Deck', ['era', 'bus'], 'grunge', 'gritty', [INPUT, SAT, OUT], {
      ...SLOW_7,
      formulation: 1,
      input: 12,
      saturation: 40,
      hf_loss: 8,
    }),
  ],
};
