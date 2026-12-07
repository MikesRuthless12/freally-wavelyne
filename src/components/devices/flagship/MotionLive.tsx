/**
 * ⛔⛔ **THE SWEEP, LIVE — WAVELYNE PHASER'S AND WAVELYNE FILTER'S STRIP** — TASK-654: they share
 * one modulation engine (`wavelyne_dsp::devices::motion`), so they share its live strip: where
 * the sweep is now, the source's value, the level the follower hears against its threshold, and
 * the level out.
 *
 * ⛔ **Measured, live**: each figure is the device's own reading (`readings()`, read while shown),
 * and with none the strip draws empty bars and dashes.
 */

import { useTranslation } from 'react-i18next';

import { MOTION_READING } from './layouts';
import { BipolarMeter, LevelMeter, LiveStrip, SweepMeter } from './Meters';
import { readingAt, useDeviceReadings } from './useDeviceReadings';

/** The follower's linear level as dBFS, or `null`. */
function followerDb(level: number | null): number | null {
  return level === null ? null : 20 * Math.log10(Math.max(level, 1e-9));
}

export function MotionLive({
  type,
  device,
  threshold,
  sweepLabel,
}: {
  readonly type: string;
  readonly device: string;
  readonly threshold: number;
  /** What the sweep is called on this device: its centre, or its cutoff. */
  readonly sweepLabel: string;
}) {
  const { t } = useTranslation();
  const values = useDeviceReadings(device);
  return (
    <LiveStrip label={t('m13Faces.live')} testId={`${type}-live`}>
      <SweepMeter
        label={sweepLabel}
        hz={readingAt(values, MOTION_READING.sweptHz)}
        testId={`${type}-sweep`}
      />
      <BipolarMeter
        label={t('m13Faces.modulationNow')}
        value={readingAt(values, MOTION_READING.modulation)}
        testId={`${type}-modulation`}
      />
      <LevelMeter
        label={t('m13Faces.followerHears')}
        db={followerDb(readingAt(values, MOTION_READING.follower))}
        mark={Number.isFinite(threshold) ? threshold : undefined}
        testId={`${type}-follower`}
      />
      <LevelMeter
        label={t('m13Faces.out')}
        db={readingAt(values, MOTION_READING.outputDb)}
        testId={`${type}-out`}
      />
    </LiveStrip>
  );
}
