/**
 * ⛔ **A detail section's name, in the producer's language** — TASK-654. ⚠ Each key written out
 * whole, so the catalogues' gate sees every one (`locales.test.ts`, *resolves every literal key*).
 * Shimmer and Pre-Delay are the controls' own words (`controlLabels`), never a second copy.
 */

import type { TFunction } from 'i18next';

import type { SectionKey } from './layout';

export function sectionLabel(t: TFunction, key: SectionKey): string {
  switch (key) {
    case 'space':
      return t('echoReverbFace.sections.space');
    case 'modulation':
      return t('echoReverbFace.sections.modulation');
    case 'shimmer':
      return t('controlLabels.shimmer');
    case 'swellFreeze':
      return t('echoReverbFace.sections.swellFreeze');
    case 'preDelay':
      return t('controlLabels.preDelay');
    case 'cuts':
      return t('echoReverbFace.sections.cuts');
    case 'output':
      return t('echoReverbFace.sections.output');
    default:
      return key;
  }
}
