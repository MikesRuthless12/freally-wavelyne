/**
 * ⛔ **Wavelyne Stutter's lane and family names, in the producer's language** — TASK-654: the
 * control labels' own words where a lane is named as a control is (`controlLabels`), never a
 * second copy. ⚠ Each key written out whole, so the catalogues' gate sees every one
 * (`locales.test.ts`, *resolves every literal key*), never a templated group.
 */

import type { TFunction } from 'i18next';

import type { LaneKey } from './StepGrid';

/** A lane's name. */
export function laneName(t: TFunction, key: LaneKey): string {
  switch (key) {
    case 'repeat':
      return t('m13cFaces.stutter.lanes.repeat');
    case 'reverse':
      return t('controlLabels.reverse');
    case 'gate':
      return t('controlLabels.gate');
    case 'tapeStop':
      return t('m13cFaces.stutter.lanes.tapeStop');
    case 'halfTime':
      return t('controlLabels.halfTime');
    case 'scratch':
      return t('m13cFaces.stutter.lanes.scratch');
    case 'pitch':
      return t('controlLabels.pitch');
    case 'shuffle':
      return t('m13cFaces.stutter.lanes.shuffle');
    case 'ring':
      return t('m13cFaces.stutter.lanes.ring');
    case 'crush':
      return t('controlLabels.crush');
    case 'distortion':
      return t('m13cFaces.stutter.lanes.distortion');
    case 'filter':
      return t('controlLabels.filter');
    case 'phaser':
      return t('m13cFaces.stutter.lanes.phaser');
    case 'modulation':
      return t('controlLabels.modulation');
    case 'delay':
      return t('controlLabels.delay');
    case 'reverb':
      return t('controlLabels.reverb');
    case 'tuned':
      return t('m13cFaces.stutter.lanes.tuned');
    case 'spectral':
      return t('m13cFaces.stutter.lanes.spectral');
    case 'level':
      return t('controlLabels.level');
    default:
      return key;
  }
}

/** The families the grid shows a slice of the lanes by. */
export type LaneFamily = 'time' | 'tone' | 'space' | 'all';

/** A family's name. */
export function familyName(t: TFunction, family: LaneFamily): string {
  switch (family) {
    case 'time':
      return t('controlLabels.time');
    case 'tone':
      return t('controlLabels.tone');
    case 'space':
      return t('m13cFaces.stutter.families.space');
    case 'all':
      return t('kit.all');
    default:
      return family;
  }
}

/** A fill's spacing: every step, every second, fourth or eighth. */
export function fillName(t: TFunction, every: 1 | 2 | 4 | 8): string {
  switch (every) {
    case 1:
      return t('m13cFaces.stutter.fill1');
    case 2:
      return t('m13cFaces.stutter.fill2');
    case 4:
      return t('m13cFaces.stutter.fill4');
    case 8:
      return t('m13cFaces.stutter.fill8');
    default:
      return String(every);
  }
}

/** Randomise's strength: one, two or three lanes. */
export function strengthName(t: TFunction, lanes: 1 | 2 | 3): string {
  switch (lanes) {
    case 1:
      return t('m13cFaces.stutter.randomise1');
    case 2:
      return t('m13cFaces.stutter.randomise2');
    case 3:
      return t('m13cFaces.stutter.randomise3');
    default:
      return String(lanes);
  }
}
