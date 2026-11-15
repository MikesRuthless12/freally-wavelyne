/**
 * ⛔⛔ **WAVELYNE DE-ESSER'S FACE** — TASK-635 (Phase M12; the device TASK-626 raised). An
 * original layout in THE LAYOUT PASS's look (direction C, Hardware Modern). The panel above draws
 * the detection band over the live spectrum, what it takes scrolling and its needle; this face
 * draws the device now and every control:
 *
 * - **Now** (its own readings, `device_readings`): the detection band's level against the
 *   threshold, how much it is taking, and — finding each s by the voice around it — whether the
 *   moment it is working on is an s (a word beside its LED).
 * - **How it finds an s** (Level or Voice, the threshold and the range large, the voice's
 *   sense), **where it listens and what it takes** (the band, its shape, the region taken, the
 *   full-band blend, what is heard), **how fast**, then the stereo and the quality.
 *
 * ⛔ Every control is drawn here, so the panel's grid stands aside (`OWN_CONTROLS`).
 */

import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../bindings/PanelParam';
import { Display, Group, LedWord } from '../kit/Panel';

import { useFaceControls } from './faceControls';
import { LevelMeter } from './faceParts';
import { dbText, readingAt, useDeviceReadings } from './faceReadings';

import './dynfaces.css';

/** ⛔ `Wavelyne De-Esser`'s readings, by slot: its detection band's level, what it took, an s. */
const LEVEL_DB = 0;
const TAKEN_DB = 1;
const SIBILANT = 2;

interface Props {
  readonly device: string;
  /** Every control, as the panel holds it. */
  readonly params: readonly PanelParam[];
  /** Turns one of the device's controls, as the panel's knobs do. */
  readonly onParam: (index: number, value: number) => void;
}

/**
 * ⛔ **The De-Esser now.** ⚠ Its own component, so a read redraws these alone, never the knobs.
 */
function DeEsserNow({
  device,
  threshold,
  voice,
}: {
  readonly device: string;
  readonly threshold: number;
  /** Finding each s by the voice around it (Detection: Voice). */
  readonly voice: boolean;
}) {
  const { t } = useTranslation();
  const readings = useDeviceReadings(device);
  if (readings === null) return null;
  const taken = readingAt(readings, TAKEN_DB);
  const sibilant = readingAt(readings, SIBILANT);
  const level = dbText(readingAt(readings, LEVEL_DB));
  const taking = taken === null ? null : dbText(-Math.abs(taken));
  const figures = [
    ...(level === null
      ? []
      : [{ label: t('deEsserFace.band'), value: level, testId: 'de-esser-now-level' }]),
    ...(taking === null
      ? []
      : [{ label: t('deEsserFace.taking'), value: taking, testId: 'de-esser-now-taking' }]),
  ];
  return (
    <div className="wavelyne-dynface-now" data-testid="de-esser-now">
      {voice && sibilant !== null && (
        <LedWord state={sibilant >= 0.5 ? 'on' : 'off'} testId="de-esser-sibilant">
          {sibilant >= 0.5 ? t('deEsserFace.anS') : t('deEsserFace.noS')}
        </LedWord>
      )}
      <LevelMeter
        levelDb={readingAt(readings, LEVEL_DB)}
        thresholdDb={threshold}
        floorDb={-60}
        label={t('deEsserFace.detector')}
        testId="de-esser-detector"
      />
      {figures.length > 0 && (
        <Display label={t('deEsserFace.readouts')} testId="de-esser-readouts" readouts={figures} />
      )}
    </div>
  );
}

/** ⛔⛔ **Wavelyne De-Esser's face.** */
export function DeEsserFace({ device, params, onParam }: Props) {
  const { t } = useTranslation();
  const { value, control } = useFaceControls(params, onParam, 'de-esser-param');
  return (
    <div className="wavelyne-dynface" data-testid="face-de_esser">
      <DeEsserNow
        device={device}
        threshold={value('threshold', -24)}
        voice={Math.round(value('detection', 0)) === 1}
      />
      <div className="wavelyne-dynface-row">
        <Group label={t('deEsserFace.groups.finding')} testId="de-esser-finding">
          <div className="wavelyne-dynface-controls">
            {control('detection')}
            {control('threshold', { size: 'lg' })}
            {control('range', { size: 'lg' })}
            {control('shape_sense')}
          </div>
        </Group>
        <Group label={t('deEsserFace.groups.band')} testId="de-esser-band">
          <div className="wavelyne-dynface-controls">
            {control('frequency')}
            {control('width')}
            {control('detect_shape')}
            {control('mode')}
            {control('full_band')}
            {control('listen')}
          </div>
        </Group>
      </div>
      <div className="wavelyne-dynface-row">
        <Group label={t('controlLabels.timing')} testId="de-esser-timing">
          <div className="wavelyne-dynface-controls">
            {control('attack')}
            {control('release')}
            {control('lookahead')}
          </div>
        </Group>
        <Group label={t('controlLabels.stereo')} testId="de-esser-stereo">
          <div className="wavelyne-dynface-controls">
            {control('channels')}
            {control('stereo_link')}
            {control('trigger')}
          </div>
        </Group>
        <Group label={t('controlLabels.quality')} testId="de-esser-quality">
          <div className="wavelyne-dynface-controls">
            {control('split_phase')}
            {control('oversampling')}
            {control('mix')}
          </div>
        </Group>
      </div>
    </div>
  );
}
