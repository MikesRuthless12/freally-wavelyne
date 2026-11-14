/**
 * ⛔⛔ **WAVELYNE CLIPPER'S FACE** — TASK-654 (its curves and the level-raising modes of TASK-641).
 * An original layout in THE LAYOUT PASS's look: its mode, oversampling and delta listen at the
 * head; drive, ceiling, mix and output large; its meters live; then each mode's own controls side
 * by side — the clip's knee, the swell's curve, the slam's crush — the one the Mode plays lit.
 *
 * ⛔ **Measured, live** (`Wavelyne Clipper`'s `readings()`, read while shown): the level into the
 * curve against the ceiling, the level out, the change the curve makes (the wet's loudness against
 * the dry's) and, in Slam, the gain it takes off. The panel above draws its transfer curve,
 * measured through the device.
 */

import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';

import { ControlFace } from './ControlFace';
import { useControls } from './controls';
import { changeText } from './format';
import { CLIPPER_LAYOUT, CLIPPER_MODE, CLIPPER_READING } from './layouts';
import { BipolarMeter, LevelMeter, LiveStrip } from './Meters';
import { readingAt, useDeviceReadings } from './useDeviceReadings';

/** ⛔ The Clipper's live strip, read while shown. */
function ClipperLive({
  device,
  ceiling,
  slam,
}: {
  readonly device: string;
  readonly ceiling: number;
  readonly slam: boolean;
}) {
  const { t } = useTranslation();
  const values = useDeviceReadings(device);
  const reduction = readingAt(values, CLIPPER_READING.reductionDb);
  return (
    <LiveStrip label={t('m13Faces.live')} testId="clipper-live">
      <LevelMeter
        label={t('m13Faces.intoCurve')}
        db={readingAt(values, CLIPPER_READING.driveDb)}
        top={12}
        mark={Number.isFinite(ceiling) ? ceiling : undefined}
        testId="clipper-drive"
      />
      <LevelMeter
        label={t('m13Faces.out')}
        db={readingAt(values, CLIPPER_READING.outputDb)}
        testId="clipper-out"
      />
      <BipolarMeter
        label={t('m13Faces.change')}
        value={readingAt(values, CLIPPER_READING.changeDb)}
        span={12}
        format={changeText}
        testId="clipper-change"
      />
      {slam && (
        <LevelMeter
          label={t('m13Faces.reduction')}
          db={reduction === null ? null : Math.abs(reduction)}
          floor={0}
          top={24}
          testId="clipper-reduction"
        />
      )}
    </LiveStrip>
  );
}

interface Props {
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
}

export function ClipperFace({ device, params, onParam }: Props) {
  const { value } = useControls(params);
  return (
    <ControlFace
      type="clipper"
      params={params}
      onParam={onParam}
      layout={CLIPPER_LAYOUT}
      options={{ glyphs: { delta: 'compare' } }}
      live={
        <ClipperLive
          device={device}
          ceiling={value('ceiling')}
          slam={value('mode') === CLIPPER_MODE.slam}
        />
      }
    />
  );
}
