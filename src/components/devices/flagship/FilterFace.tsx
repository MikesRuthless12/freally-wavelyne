/**
 * ⛔⛔ **WAVELYNE FILTER'S FACE** — TASK-654 (the four filters, their styles and the shared
 * modulation of TASK-645). An original layout in THE LAYOUT PASS's look: how many filters, how
 * they are routed and split, and the modulation source at the head; filter 1's cutoff, resonance
 * and drive with the input, output and mix large; the sweep live; then two rails — the four
 * filters, one at a time, each lit while the count puts it in the chain — and the modulation,
 * following the source (the LFO and its drawn cycle, the rhythm and the steps with their
 * editors, the follower and its key, MIDI).
 *
 * ⛔ **Measured, live** (`Wavelyne Filter`'s `readings()`, read while shown): where filter 1's
 * cutoff is now, the source's value, the follower's level against its threshold, the level out.
 * The panel above draws its response (`curve_db_at`) with the live spectrum in it.
 */

import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';

import { ControlFace, type FaceLayout, type FaceTab, useControls } from './ControlFace';
import { MotionLive, modulationRail, useMotionSlots } from './MotionParts';

/** ⛔ Filters 2 to 4: each its own twelve controls, lit while Filter Count reaches it. */
function laterFilter(n: 2 | 3 | 4): FaceTab {
  const id = (field: string) => `filter${String(n)}_${field}`;
  const inChain = (value: (id: string) => number) => value('filter_count') >= n - 1;
  return {
    key: `filter${String(n)}`,
    sections: [
      {
        key: 'filterTone',
        ids: [id('frequency'), id('resonance'), id('drive')],
        inUse: inChain,
      },
      {
        key: 'filterCircuit',
        ids: [id('style'), id('shape'), id('slope'), id('character')],
      },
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

interface Props {
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
}

export function FilterFace({ track, device, params, onParam }: Props) {
  const { t } = useTranslation();
  const { value } = useControls(params);
  const slots = useMotionSlots('filter', track, device, value);
  return (
    <ControlFace
      type="filter"
      params={params}
      onParam={onParam}
      layout={FILTER_LAYOUT}
      options={{ typed: new Set(['seed', 'cc_number']) }}
      slots={slots}
      live={
        <MotionLive
          type="filter"
          device={device}
          threshold={value('threshold')}
          sweepLabel={t('m13Faces.cutoffNow')}
        />
      }
    />
  );
}
