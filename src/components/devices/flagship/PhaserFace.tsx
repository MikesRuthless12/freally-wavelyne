/**
 * ⛔⛔ **WAVELYNE PHASER'S FACE** — TASK-654 (the styles, the drive and the shared modulation of
 * TASK-644). An original layout in THE LAYOUT PASS's look: its style and its modulation source at
 * the head; stages, centre, spread, depth, feedback, rate, mix and output large; the sweep live;
 * then two rails — the circuit's character (the style editor, the drive) and the modulation,
 * following the source (the LFO and its drawn cycle, the rhythm and the steps, the follower,
 * MIDI).
 *
 * ⛔ **Measured, live** (`Wavelyne Phaser`'s `readings()`, read while shown): where the sweep is
 * now, the source's value, the follower's level against its threshold, the level out. The panel
 * above draws the level it puts out, block by block.
 */

import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';

import { ControlFace, type FaceLayout, useControls } from './ControlFace';
import { MotionLive, modulationRail, useMotionSlots } from './MotionParts';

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
      [
        'mod_depth',
        'mod_phase',
        'resonance_mod',
        'offset_mod',
        'envelope',
        'smoothing',
        'seed',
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

export function PhaserFace({ track, device, params, onParam }: Props) {
  const { t } = useTranslation();
  const { value } = useControls(params);
  const slots = useMotionSlots('phaser', track, device, value);
  return (
    <ControlFace
      type="phaser"
      params={params}
      onParam={onParam}
      layout={PHASER_LAYOUT}
      options={{ typed: new Set(['seed', 'cc_number']) }}
      slots={slots}
      live={
        <MotionLive
          type="phaser"
          device={device}
          threshold={value('threshold')}
          sweepLabel={t('m13Faces.sweepNow')}
        />
      }
    />
  );
}
