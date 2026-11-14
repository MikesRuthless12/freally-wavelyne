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

import { ControlFace } from './ControlFace';
import { useControls } from './controls';
import { FILTER_LAYOUT } from './layouts';
import { MotionLive } from './MotionLive';
import { useMotionSlots } from './useMotionSlots';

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
