/**
 * ⛔ **Every sentence the Listen dialog builds from a value, by its catalogue key** — TASK-405.
 *
 * ▶ Handscore built these keys from the value inside its `t()` calls, as templates the locale
 * gate cannot read. Here each is written out, one table a kind of sentence, keyed by the bridge's own unions — a quality, a
 * way to calibrate or a string set the Rust side adds without a sentence here fails `tsc` — and
 * `keys.test.ts` resolves every key below in all eighteen languages: the guarantee the locale
 * gate's templated groups give, held in this folder (as `score/components/Grade/found.ts` does).
 *
 * ⚠ All Handscore's own sentences, in its `score` namespace (`listen.…`), which every component
 * here asks for (`useTranslation('score')`). ⛔ `listen.sidechain.{ableton,fl,reaper}` did not come
 * (`i18n/score/left-out.json`): Wavelyne is the DAW, with no host to route through.
 */

import type { CalibrationMethod, ChordHeard, TunerStrings } from '../../../score/lib/bridge-types';

/** The Listen dialog's views: the input, the tuner, the calibration. */
export type View = 'input' | 'tuner' | 'calibrate';
export const VIEWS: readonly View[] = ['input', 'tuner', 'calibrate'];

export const VIEW_KEYS: Readonly<Record<View, string>> = {
  input: 'listen.views.input',
  tuner: 'listen.views.tuner',
  calibrate: 'listen.views.calibrate',
};

/** What the tuner names: only the note, or a guitar's or a bass's nearest open string. */
export type Choice = TunerStrings | 'chromatic';
export const CHOICES: readonly Choice[] = ['chromatic', 'guitar', 'bass'];

export const CHOICE_KEYS: Readonly<Record<Choice, string>> = {
  chromatic: 'listen.tuner.chromatic',
  guitar: 'listen.tuner.guitar',
  bass: 'listen.tuner.bass',
};

/** Why an open input may hear nothing: the system's own privacy setting, or nothing routed. */
export type Silence = 'sidechain' | 'windows' | 'mac' | 'linux';

export const SILENT_KEYS: Readonly<Record<Silence, string>> = {
  sidechain: 'listen.silent.sidechain',
  windows: 'listen.silent.windows',
  mac: 'listen.silent.mac',
  linux: 'listen.silent.linux',
};

/** A chord's quality, in words. */
export const QUALITY_KEYS: Readonly<Record<ChordHeard['quality'], string>> = {
  maj: 'listen.chord.quality.maj',
  min: 'listen.chord.quality.min',
  '7': 'listen.chord.quality.7',
  maj7: 'listen.chord.quality.maj7',
  m7: 'listen.chord.quality.m7',
  dim: 'listen.chord.quality.dim',
  aug: 'listen.chord.quality.aug',
  sus2: 'listen.chord.quality.sus2',
  sus4: 'listen.chord.quality.sus4',
  '5': 'listen.chord.quality.5',
};

/** A way to calibrate: its key, how it is done in one line, why a run of it was refused, and how
 * a kept number was measured. */
export interface MethodKeys {
  readonly label: string;
  readonly how: string;
  readonly refused: string;
  readonly kept: string;
}

export const METHODS: readonly CalibrationMethod[] = ['loop', 'playAlong'];

export const METHOD_KEYS: Readonly<Record<CalibrationMethod, MethodKeys>> = {
  loop: {
    label: 'listen.calibrate.loop',
    how: 'listen.calibrate.loopHow',
    refused: 'listen.calibrate.refusedLoop',
    kept: 'listen.calibrate.keptLoop',
  },
  playAlong: {
    label: 'listen.calibrate.playAlong',
    how: 'listen.calibrate.playAlongHow',
    refused: 'listen.calibrate.refusedPlayAlong',
    kept: 'listen.calibrate.keptPlayAlong',
  },
};

/** Every key of the tables above, for the test that resolves them all. */
export const ALL_KEYS: readonly string[] = [
  ...Object.values(VIEW_KEYS),
  ...Object.values(CHOICE_KEYS),
  ...Object.values(SILENT_KEYS),
  ...Object.values(QUALITY_KEYS),
  ...Object.values(METHOD_KEYS).flatMap((keys) => [keys.label, keys.how, keys.refused, keys.kept]),
];
