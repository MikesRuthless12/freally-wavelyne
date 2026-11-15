/**
 * ⛔ **A detail section's name, in the producer's language** — TASK-654. ⚠ Each key written out
 * whole, so the catalogues' gate sees every one (`locales.test.ts`, *resolves every literal key*).
 */

import type { TFunction } from 'i18next';

import type { SectionKey } from './layouts';

export function sectionLabel(t: TFunction, key: SectionKey): string {
  switch (key) {
    case 'scale':
      return t('m13bFaces.sections.scale');
    case 'output':
      return t('m13bFaces.sections.output');
    case 'space':
      return t('m13bFaces.sections.space');
    case 'early':
      return t('m13bFaces.sections.early');
    case 'colour':
      return t('m13bFaces.sections.colour');
    case 'dynamics':
      return t('m13bFaces.sections.dynamics');
    case 'echoes':
      return t('m13bFaces.sections.echoes');
    case 'sweep':
      return t('m13bFaces.sections.sweep');
    case 'decayEq':
      return t('m13bFaces.sections.decayEq');
    case 'postEq':
      return t('m13bFaces.sections.postEq');
    case 'match':
      return t('m13bFaces.sections.match');
    case 'plate':
      return t('m13bFaces.sections.plate');
    case 'drive':
      return t('m13bFaces.sections.drive');
    case 'tone':
      return t('m13bFaces.sections.tone');
    case 'autoDecay':
      return t('m13bFaces.sections.autoDecay');
    case 'chorus':
      return t('m13bFaces.sections.chorus');
    case 'room':
      return t('m13bFaces.sections.room');
    case 'chamber':
      return t('m13bFaces.sections.chamber');
    case 'tape':
      return t('m13bFaces.sections.tape');
    case 'roomEq':
      return t('m13bFaces.sections.roomEq');
    case 'trim':
      return t('m13bFaces.sections.trim');
    default:
      return key;
  }
}
