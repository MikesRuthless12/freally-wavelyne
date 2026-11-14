/**
 * ⛔ **Each group's name, in the producer's language** — one literal key a group, so the
 * locales' gate reads every one (`wavetable.groups.<key>`).
 */

import { useTranslation } from 'react-i18next';

/** The groups' keys the layout uses (`layout.ts`). */
export const GROUP_KEYS = [
  'main',
  'pitch',
  'warp1',
  'warp2',
  'unison',
  'phase',
  'output',
  'region',
  'loop',
  'speed',
  'slices',
  'zones',
  'grains',
  'timing',
  'sprays',
  'window',
  'chord',
  'resynthesis',
  'time',
  'band',
  'spectralWarps',
  'playing',
  'type',
  'morph',
  'routing',
  'filter1Out',
  'filter2Out',
  'buses',
  'curves',
  'behaviour',
  'start',
  'scales',
  'variation',
  'switches',
  'notes',
  'velocity',
  'range',
  'keyboard',
  'swing',
  'tuning',
  'layers',
  'layer1',
  'layer2',
  'belong',
  'voices',
  'glide',
  'quality',
] as const;

/** ⛔ A block's group name. */
export function useBlockLabel(): (key: string) => string {
  const { t } = useTranslation();
  return (key) => {
    switch (key) {
      case 'main':
        return t('wavetable.groups.main');
      case 'pitch':
        return t('wavetable.groups.pitch');
      case 'warp1':
        return t('wavetable.groups.warp1');
      case 'warp2':
        return t('wavetable.groups.warp2');
      case 'unison':
        return t('wavetable.groups.unison');
      case 'phase':
        return t('wavetable.groups.phase');
      case 'output':
        return t('wavetable.groups.output');
      case 'region':
        return t('wavetable.groups.region');
      case 'loop':
        return t('wavetable.groups.loop');
      case 'speed':
        return t('wavetable.groups.speed');
      case 'slices':
        return t('wavetable.groups.slices');
      case 'zones':
        return t('wavetable.groups.zones');
      case 'grains':
        return t('wavetable.groups.grains');
      case 'timing':
        return t('wavetable.groups.timing');
      case 'sprays':
        return t('wavetable.groups.sprays');
      case 'window':
        return t('wavetable.groups.window');
      case 'chord':
        return t('wavetable.groups.chord');
      case 'resynthesis':
        return t('wavetable.groups.resynthesis');
      case 'time':
        return t('wavetable.groups.time');
      case 'band':
        return t('wavetable.groups.band');
      case 'spectralWarps':
        return t('wavetable.groups.spectralWarps');
      case 'playing':
        return t('wavetable.groups.playing');
      case 'type':
        return t('wavetable.groups.type');
      case 'morph':
        return t('wavetable.groups.morph');
      case 'routing':
        return t('wavetable.groups.routing');
      case 'filter1Out':
        return t('wavetable.groups.filter1Out');
      case 'filter2Out':
        return t('wavetable.groups.filter2Out');
      case 'buses':
        return t('wavetable.groups.buses');
      case 'curves':
        return t('wavetable.groups.curves');
      case 'behaviour':
        return t('wavetable.groups.behaviour');
      case 'start':
        return t('wavetable.groups.start');
      case 'scales':
        return t('wavetable.groups.scales');
      case 'variation':
        return t('wavetable.groups.variation');
      case 'switches':
        return t('wavetable.groups.switches');
      case 'notes':
        return t('wavetable.groups.notes');
      case 'velocity':
        return t('wavetable.groups.velocity');
      case 'range':
        return t('wavetable.groups.range');
      case 'keyboard':
        return t('wavetable.groups.keyboard');
      case 'swing':
        return t('wavetable.groups.swing');
      case 'tuning':
        return t('wavetable.groups.tuning');
      case 'layers':
        return t('wavetable.groups.layers');
      case 'layer1':
        return t('wavetable.groups.layer1');
      case 'layer2':
        return t('wavetable.groups.layer2');
      case 'belong':
        return t('wavetable.groups.belong');
      case 'voices':
        return t('wavetable.groups.voices');
      case 'glide':
        return t('wavetable.groups.glide');
      case 'quality':
        return t('wavetable.groups.quality');
      default:
        return t('wavetable.groups.more');
    }
  };
}
