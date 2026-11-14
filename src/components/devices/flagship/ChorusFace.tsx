/**
 * ⛔⛔ **WAVELYNE CHORUS'S FACE** — TASK-654 (the doubler and the ensemble of TASK-644). An original
 * layout in THE LAYOUT PASS's look: its five modes at the head; rate, depth, feedback, width and
 * mix large; then one rail whose tab follows the Mode — the chorus's voices, the doubler's two
 * voices and their delays, or the ensemble's four buttons, drawn as the hardware set's toggle keys
 * because that is what they are: four keys, pressed together or alone.
 *
 * ⛔ **Measured, live**: the panel above draws the stereo field the device makes — its scope and
 * the correlation it measured. The chorus hands no readings of its own, so this face draws none.
 */

import type { PanelParam } from '../../../bindings/PanelParam';
import { HardToggle } from '../../hardware/HardButton';

import { ControlFace, type FaceLayout } from './ControlFace';
import { useControlLabel, type ControlOptions, type Found } from './FaceControl';

/** The Mode selector's positions. */
const CHORUS = 0;
const DOUBLER = 1;
const ENSEMBLE = 2;
const DIFFUSE = 3;
const LUSH = 4;

/** Whether the Mode is one of the chorus's own (Chorus, Diffuse, Lush). */
const chorusing = (mode: number) => mode === CHORUS || mode === DIFFUSE || mode === LUSH;

/** ⛔ Every control of Wavelyne Chorus, once. */
export const CHORUS_LAYOUT: FaceLayout = {
  head: ['mode'],
  main: ['rate', 'depth', 'feedback', 'width', 'mix'],
  rails: [
    {
      key: 'chorusDetail',
      follow: (value) => {
        const mode = value('mode');
        if (mode === DOUBLER) return 'doubler';
        if (mode === ENSEMBLE) return 'ensemble';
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
          sections: [
            {
              key: 'doubler',
              ids: ['doubler_style', 'detune', 'drift', 'voice_balance', 'tone', 'low_keep'],
              inUse: (value) => value('mode') === DOUBLER,
            },
            {
              key: 'voiceDelays',
              ids: ['up_delay', 'up_sync', 'down_delay', 'down_sync'],
              inUse: (value) => value('mode') === DOUBLER,
            },
          ],
        },
        {
          key: 'ensemble',
          sections: [
            {
              key: 'ensemble',
              ids: ['ensemble_1', 'ensemble_2', 'ensemble_3', 'ensemble_4'],
              inUse: (value) => value('mode') === ENSEMBLE,
            },
          ],
        },
      ],
    },
  ],
};

/** ⛔ One of the ensemble's four buttons: the hardware set's toggle key, its number its legend. */
function EnsembleKey({
  found,
  n,
  onParam,
}: {
  readonly found: Found;
  readonly n: number;
  readonly onParam: (index: number, value: number) => void;
}) {
  const label = useControlLabel(found.param);
  const on = found.param.value >= 0.5;
  return (
    <HardToggle
      on={on}
      label={label}
      data-tip={label}
      data-testid={`chorus-param-${found.param.id}`}
      onClick={() => onParam(found.index, on ? 0 : 1)}
    >
      {String(n)}
    </HardToggle>
  );
}

interface Props {
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
}

export function ChorusFace({ params, onParam }: Props) {
  const key = (n: number) => (found: Found) => (
    <EnsembleKey key={found.param.id} found={found} n={n} onParam={onParam} />
  );
  const options: ControlOptions = {
    glyphs: { companding: 'loudness' },
    custom: {
      ensemble_1: key(1),
      ensemble_2: key(2),
      ensemble_3: key(3),
      ensemble_4: key(4),
    },
  };
  return (
    <ControlFace
      type="chorus"
      params={params}
      onParam={onParam}
      layout={CHORUS_LAYOUT}
      options={options}
    />
  );
}
