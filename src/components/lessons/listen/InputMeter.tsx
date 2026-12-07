/**
 * The input's level — Phase M5, TASK-405 (Handscore's PRD FR-157): **Wavelyne's own LED meter**
 * (`controls/Meter.tsx`, Freally Flipcopy's, the mixer's) on the bridge's peak since the page last
 * asked — linear, read in dBFS as the mixer's meters are (`mixer/decibels.ts`' `toDecibels`); its
 * ballistics `controls/ballistics.ts`', its clip light held until it is pressed. The floor while
 * the input is closed.
 *
 * ▶ Carried from Freally Handscore's `src/components/Listen/InputMeter.tsx` at `7949472`, its
 * Mixer's meter swapped for Wavelyne's (the same LED strip, from the same kit).
 */

import { useTranslation } from 'react-i18next';

import { clearListenClip, useListen } from '../../../score/state/listen';
import { FLOOR_DB } from '../../controls/ballistics';
import { Meter } from '../../controls/Meter';
import { toDecibels } from '../../mixer/decibels';
import './listen.css';

export function InputMeter() {
  const { t } = useTranslation('score');
  const level = useListen((s) => (s.status.open ? toDecibels(s.status.peak) : FLOOR_DB));
  const clipped = useListen((s) => s.clipped);
  return (
    <div className="wavelyne-listen-meter">
      <Meter
        label={t('listen.meter')}
        level={level}
        clipped={clipped}
        onClearClip={clearListenClip}
        testId="listen-meter"
      />
    </div>
  );
}
