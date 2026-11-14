/**
 * ⛔⛔ **THE SIX FACES' LAYOUTS, AND WHAT THEIR READINGS MEAN** — TASK-654: Wavelyne Tape,
 * Clipper, Chorus, Flanger, Phaser and Filter, each control of each once (`layouts.test.ts`, read
 * against the registry), grouped the way a producer works: the switches that change what the
 * device is at the head, the main controls large and first, the detail behind tabs. ⚠ No React.
 *
 * ⛔ **The readings' places are the devices' own** (`StockDevice::readings`): each list below names
 * the Rust module that writes them.
 */

import type { FaceLayout, FaceRail, FaceSection, FaceTab, ValueOf } from './layout';

// ── Wavelyne Tape ────────────────────────────────────────────────────────

/** ⛔ Where each of the Tape's readings is — `wavelyne_dsp::devices::amp::tape::reading`. */
export const TAPE_READING = {
  inputDb: 0,
  outputDb: 1,
  circuitsDb: 2,
  tapeDb: 3,
  transport: 4,
} as const;

/** The Echo selector's Off, and the Encoder's. */
const OFF = 0;
/** The Decoder's first type of its own (past Off and Same as Encoder). */
const DECODER_TYPE = 2;

/** ⛔ Every control of Wavelyne Tape, once. */
export const TAPE_LAYOUT: FaceLayout = {
  head: ['path', 'speed', 'formulation', 'transport'],
  main: ['input', 'saturation', 'bias', 'head_bump', 'mix', 'output', 'auto_gain'],
  rails: [
    {
      key: 'tapeDetail',
      tabs: [
        {
          key: 'machine',
          sections: [
            { key: 'machine', ids: ['varispeed', 'calibration', 'headroom', 'soft_clip', 'wear'] },
            {
              key: 'heads',
              ids: [
                'hf_loss',
                'gap_width',
                'left_azimuth',
                'right_azimuth',
                'stereo_tracks',
                'crosstalk',
              ],
            },
          ],
        },
        {
          key: 'equalisation',
          sections: [{ key: 'equalisation', ids: ['record_eq', 'playback_eq', 'pre_emphasis'] }],
        },
        {
          key: 'tapeMotion',
          sections: [
            { key: 'wowFlutter', ids: ['wow', 'wow_rate', 'flutter', 'flutter_rate'] },
            { key: 'transport', ids: ['stop_time'] },
          ],
        },
        {
          key: 'noise',
          sections: [
            { key: 'hiss', ids: ['hiss', 'modulation_noise', 'auto_mute'] },
            {
              key: 'noiseReduction',
              ids: ['encoder', 'decoder', 'compander_mix'],
              inUse: (value) => value('encoder') !== OFF || value('decoder') >= DECODER_TYPE,
            },
          ],
        },
        {
          key: 'echo',
          sections: [
            {
              key: 'echo',
              ids: [
                'echo',
                'echo_routing',
                'echo_time',
                'echo_sync',
                'echo_mix',
                'echo_feedback',
                'echo_offset',
              ],
              inUse: (value) => value('echo') !== OFF,
            },
            { key: 'echoTone', ids: ['echo_low_cut', 'echo_high_cut'] },
          ],
        },
      ],
    },
  ],
};

// ── Wavelyne Clipper ─────────────────────────────────────────────────────

/** ⛔ Where each of the Clipper's readings is — `wavelyne_dsp::devices::drive::clipper::reading`. */
export const CLIPPER_READING = {
  driveDb: 0,
  outputDb: 1,
  reductionDb: 2,
  changeDb: 3,
} as const;

/** The Clipper's Mode selector's positions. */
export const CLIPPER_MODE = { clip: 0, swell: 1, slam: 2 } as const;

/** ⛔ Every control of Wavelyne Clipper, once. */
export const CLIPPER_LAYOUT: FaceLayout = {
  head: ['mode', 'oversample', 'delta'],
  main: ['drive', 'ceiling', 'mix', 'output'],
  sections: [
    {
      key: 'clipShape',
      labelFrom: ['mode', CLIPPER_MODE.clip],
      ids: ['knee', 'knee_width', 'bias'],
      inUse: (value) => value('mode') === CLIPPER_MODE.clip,
    },
    {
      key: 'swell',
      labelFrom: ['mode', CLIPPER_MODE.swell],
      ids: ['curve', 'internal_headroom', 'bands'],
      inUse: (value) => value('mode') === CLIPPER_MODE.swell,
    },
    {
      key: 'slam',
      labelFrom: ['mode', CLIPPER_MODE.slam],
      ids: ['squash', 'grit', 'release', 'high_cut', 'channel_link'],
      inUse: (value) => value('mode') === CLIPPER_MODE.slam,
    },
  ],
};

// ── Wavelyne Chorus ──────────────────────────────────────────────────────

/** The Chorus's Mode selector's positions. */
const CHORUS_MODE = { chorus: 0, doubler: 1, ensemble: 2, diffuse: 3, lush: 4 } as const;

/** Whether the Mode is one of the chorus's own (Chorus, Diffuse, Lush). */
const chorusing = (mode: number) =>
  mode === CHORUS_MODE.chorus || mode === CHORUS_MODE.diffuse || mode === CHORUS_MODE.lush;

/** ⛔ Every control of Wavelyne Chorus, once. */
export const CHORUS_LAYOUT: FaceLayout = {
  head: ['mode'],
  main: ['rate', 'depth', 'feedback', 'width', 'mix'],
  rails: [
    {
      key: 'chorusDetail',
      follow: (value) => {
        const mode = value('mode');
        if (mode === CHORUS_MODE.doubler) return 'doubler';
        if (mode === CHORUS_MODE.ensemble) return 'ensemble';
        return chorusing(mode) ? 'chorusVoices' : null;
      },
      tabs: [
        {
          key: 'chorusVoices',
          sections: [
            {
              key: 'chorusVoices',
              ids: ['voices', 'spread', 'stages', 'companding', 'clock_noise', 'low_cut'],
              inUse: (value) => chorusing(value('mode')),
            },
          ],
        },
        {
          key: 'doubler',
          labelFrom: ['mode', CHORUS_MODE.doubler],
          sections: [
            {
              key: 'doubler',
              labelFrom: ['mode', CHORUS_MODE.doubler],
              ids: ['doubler_style', 'detune', 'drift', 'voice_balance', 'tone', 'low_keep'],
              inUse: (value) => value('mode') === CHORUS_MODE.doubler,
            },
            {
              key: 'voiceDelays',
              ids: ['up_delay', 'up_sync', 'down_delay', 'down_sync'],
              inUse: (value) => value('mode') === CHORUS_MODE.doubler,
            },
          ],
        },
        {
          key: 'ensemble',
          labelFrom: ['mode', CHORUS_MODE.ensemble],
          sections: [
            {
              key: 'ensemble',
              labelFrom: ['mode', CHORUS_MODE.ensemble],
              ids: ['ensemble_1', 'ensemble_2', 'ensemble_3', 'ensemble_4'],
              inUse: (value) => value('mode') === CHORUS_MODE.ensemble,
            },
          ],
        },
      ],
    },
  ],
};

// ── Wavelyne Flanger ─────────────────────────────────────────────────────

/** The Flanger's Mode selector's positions of the two random walks through zero. */
const RANDOM_ZERO = 6;
const RANDOM_ZERO_INVERTED = 7;

/** ⛔ Every control of Wavelyne Flanger, once. */
export const FLANGER_LAYOUT: FaceLayout = {
  head: ['mode', 'direction', 'through_zero'],
  main: ['delay', 'depth', 'feedback', 'rate', 'mix'],
  sections: [
    { key: 'sweep', ids: ['sync', 'manual', 'stereo_offset', 'envelope'] },
    { key: 'tone', ids: ['low_cut', 'pre_delay'] },
    {
      key: 'randomWalk',
      ids: ['seed'],
      inUse: (value) => {
        const mode = value('mode');
        return mode === RANDOM_ZERO || mode === RANDOM_ZERO_INVERTED;
      },
    },
  ],
};

// ── The shared modulation engine: Wavelyne Phaser and Wavelyne Filter ──

/**
 * ⛔ Where each reading of the shared engine's devices is — `phaser.rs`'s and `resonant.rs`'s
 * `readings`: the source's value, the level out, where the sweep is (Hz), the follower's level
 * (linear).
 */
export const MOTION_READING = {
  modulation: 0,
  outputDb: 1,
  sweptHz: 2,
  follower: 3,
} as const;

/** ⛔ The Mod Source selector's positions — `motion::Source`. */
export const SOURCE = {
  lfo: 0,
  rhythm: 1,
  envelope: 2,
  random: 3,
  triggerStep: 4,
  adsr: 5,
  steps: 6,
  midi: 7,
  drawn: 8,
} as const;

/** The Trigger Source's first position that hears MIDI — `motion::TriggerFrom`'s MIDI, then Both. */
const TRIGGER_MIDI = 1;

/** The tab of the modulation rail that shows what a source uses. */
function tabOf(source: number): string | null {
  switch (source) {
    case SOURCE.lfo:
    case SOURCE.drawn:
      return 'lfo';
    case SOURCE.rhythm:
    case SOURCE.random:
    case SOURCE.steps:
      return 'rhythmSteps';
    case SOURCE.envelope:
    case SOURCE.triggerStep:
    case SOURCE.adsr:
      return 'follower';
    case SOURCE.midi:
      return 'midi';
    default:
      return null;
  }
}

/** Whether the source is one of `sources`. */
const sourceIs =
  (...sources: number[]) =>
  (value: ValueOf) =>
    sources.includes(value('mod_source'));

/**
 * ⛔⛔ **The modulation rail**, from the device's own LFO controls and the amounts it routes the
 * source by — the rest of the shared engine's controls are the same ids on both devices. Its
 * sections name the editors (`pattern`, `steps`, `drawn`) the face puts under them.
 */
function modulationRail(lfo: readonly string[], amounts: readonly string[]): FaceRail {
  const lfoSections: FaceSection[] = [
    { key: 'lfoShape', ids: lfo, slot: 'drawn', inUse: sourceIs(SOURCE.lfo, SOURCE.drawn) },
    { key: 'modAmounts', ids: amounts },
  ];
  return {
    key: 'modulation',
    follow: (value) => tabOf(value('mod_source')),
    tabs: [
      { key: 'lfo', sections: lfoSections },
      {
        key: 'rhythmSteps',
        sections: [
          {
            key: 'rhythm',
            ids: ['grid', 'bars', 'swing'],
            slot: 'pattern',
            inUse: sourceIs(SOURCE.rhythm, SOURCE.random, SOURCE.steps),
          },
          {
            key: 'stepSequence',
            ids: ['steps', 'step_glide'],
            slot: 'steps',
            inUse: sourceIs(SOURCE.steps),
          },
        ],
      },
      {
        key: 'follower',
        sections: [
          {
            key: 'detector',
            ids: ['threshold', 'sensitivity', 'follower_mode', 'trigger_source'],
            inUse: sourceIs(SOURCE.envelope, SOURCE.triggerStep, SOURCE.adsr),
          },
          {
            key: 'adsr',
            ids: ['attack', 'decay', 'sustain', 'release'],
            inUse: sourceIs(SOURCE.envelope, SOURCE.adsr),
          },
        ],
      },
      {
        key: 'midi',
        sections: [
          {
            key: 'midi',
            ids: ['midi_source', 'cc_number', 'response_curve'],
            inUse: (value) =>
              value('mod_source') === SOURCE.midi || value('trigger_source') >= TRIGGER_MIDI,
          },
        ],
      },
    ],
  };
}

// ── Wavelyne Phaser ──────────────────────────────────────────────────────

/** ⛔ Every control of Wavelyne Phaser, once. */
export const PHASER_LAYOUT: FaceLayout = {
  head: ['style', 'mod_source'],
  main: ['stages', 'centre', 'spread', 'depth', 'feedback', 'rate', 'mix', 'output'],
  rails: [
    {
      key: 'character',
      tabs: [
        {
          key: 'styleEditor',
          sections: [
            {
              key: 'styleEditor',
              ids: [
                'peaks',
                'resonance_offset',
                'notch_colour',
                'intensity',
                'circuit_polarity',
                'resonance_polarity',
                'frequency_offset',
              ],
            },
          ],
        },
        {
          key: 'drive',
          sections: [{ key: 'drive', ids: ['character', 'input_drive', 'output_drive'] }],
        },
      ],
    },
    modulationRail(
      ['lfo_shape', 'lfo_range'],
      ['mod_depth', 'mod_phase', 'resonance_mod', 'offset_mod', 'envelope', 'smoothing', 'seed'],
    ),
  ],
};

// ── Wavelyne Filter ──────────────────────────────────────────────────────

/** ⛔ Filters 2 to 4: each its own twelve controls, lit while Filter Count reaches it. */
function laterFilter(n: 2 | 3 | 4): FaceTab {
  const id = (field: string) => `filter${String(n)}_${field}`;
  // ⚠ Filter Count's choices are 1 to 4 at positions 0 to 3.
  const inChain = (value: ValueOf) => value('filter_count') >= n - 1;
  return {
    key: `filter${String(n)}`,
    sections: [
      { key: 'filterTone', ids: [id('frequency'), id('resonance'), id('drive')], inUse: inChain },
      { key: 'filterCircuit', ids: [id('style'), id('shape'), id('slope'), id('character')] },
      {
        key: 'filterPlacement',
        ids: [id('mod_depth'), id('offset'), id('delay'), id('level'), id('pan')],
      },
    ],
  };
}

/** ⛔ Every control of Wavelyne Filter, once. */
export const FILTER_LAYOUT: FaceLayout = {
  head: ['filter_count', 'routing', 'channel_split', 'mod_source'],
  main: ['cutoff', 'resonance', 'drive', 'input', 'output', 'mix'],
  rails: [
    {
      key: 'filters',
      tabs: [
        {
          key: 'filter1',
          sections: [
            { key: 'filterCircuit', ids: ['topology', 'filter1_style', 'filter1_character'] },
            { key: 'filterShape', ids: ['mode', 'filter1_shape', 'slope', 'filter1_slope'] },
            {
              key: 'filterPlacement',
              ids: [
                'filter1_mod_depth',
                'filter1_offset',
                'filter1_delay',
                'filter1_level',
                'filter1_pan',
              ],
            },
          ],
        },
        laterFilter(2),
        laterFilter(3),
        laterFilter(4),
      ],
    },
    modulationRail(
      ['lfo_rate', 'lfo_shape', 'lfo_range'],
      [
        'mod_amount',
        'mod_phase',
        'resonance_mod',
        'level_mod',
        'envelope',
        'smoothing',
        'seed',
        'key_source',
      ],
    ),
  ],
};
