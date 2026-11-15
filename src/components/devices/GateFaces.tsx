/**
 * ⛔⛔ **WAVELYNE GATE'S AND WAVELYNE SMART GATE'S FACES** — TASK-635 (Phase M12; the devices
 * TASK-627 raised). An original layout in THE LAYOUT PASS's look (direction C, Hardware Modern):
 * the gate's state and its detector against its threshold first, then how it opens (the style,
 * the threshold and the floor large), how fast, and what it listens to. The panel above draws
 * the level curve, the reduction scrolling and its needle.
 *
 * - **Wavelyne Gate**: its own readings, live (`device_readings`) — whether it is open (a word
 *   beside its LED), the detector's level against the threshold it opens at and the one it
 *   closes at (the hysteresis), the gain it applied, the peaks in and out; the key filter's band
 *   over the live spectrum. The key, the stereo and the output behind tabs.
 * - **Wavelyne Smart Gate**: no readings of its own, so the level that went in (the faces'
 *   own measurement) against its threshold, and what it is taking; the key's range over the
 *   live spectrum.
 *
 * ⛔ Every control is drawn here, so the panel's grid stands aside (`OWN_CONTROLS`).
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../bindings/PanelParam';
import { NEED_SPECTRUM } from '../../lib/faceBridge';
import { useLiveFace } from '../../state/faces';
import { Display, Group, LedWord } from '../kit/Panel';
import { Tabs } from '../kit/Tabs';

import { useFaceControls } from './faceControls';
import { LevelMeter } from './faceParts';
import { dbText, readingAt, useDeviceReadings } from './faceReadings';
import { BandSpectrum } from './LiveFace';
import { dbfs } from './liveReadings';

import './dynfaces.css';

/** ⛔ `Wavelyne Gate`'s readings, by slot (`gate::reading`). */
const GATE_READING = {
  GAIN_DB: 0,
  LEVEL_DB: 1,
  OPEN: 2,
  IN_PEAK_DB: 3,
  OUT_PEAK_DB: 4,
} as const;

interface Props {
  readonly device: string;
  /** Every control, as the panel holds it. */
  readonly params: readonly PanelParam[];
  /** Turns one of the device's controls, as the panel's knobs do. */
  readonly onParam: (index: number, value: number) => void;
}

/** A control's value by its id, or `fallback`. */
function valueOf(params: readonly PanelParam[], id: string, fallback: number): number {
  return params.find((param) => param.id === id)?.value ?? fallback;
}

/**
 * ⛔ **The key's band over the live spectrum** — the band is the CONTROL (its two filters), the
 * spectrum the measurement. ⚠ Nothing until the engine has measured a spectrum.
 */
function KeyBand({
  device,
  low,
  high,
  testId,
}: {
  readonly device: string;
  readonly low: number;
  readonly high: number;
  readonly testId: string;
}) {
  const { t } = useTranslation();
  const live = useLiveFace(device, NEED_SPECTRUM);
  if (live === undefined || live.bandsIn === null || live.bandsOut === null) return null;
  return (
    <div className="wavelyne-dynface-key" data-testid={testId}>
      <BandSpectrum
        spectrum={{ in: live.bandsIn, out: live.bandsOut }}
        band={{ low, high }}
        label={t('gateFace.keyBand')}
      />
    </div>
  );
}

/**
 * ⛔ **Wavelyne Gate now**: open or closed, its detector against its two thresholds, and its
 * figures. ⚠ Its own component, so a read redraws these alone, never the knobs beside them.
 */
function GateNow({
  device,
  threshold,
  hysteresis,
}: {
  readonly device: string;
  readonly threshold: number;
  readonly hysteresis: number;
}) {
  const { t } = useTranslation();
  const readings = useDeviceReadings(device);
  if (readings === null) return null;
  const open = readingAt(readings, GATE_READING.OPEN);
  const figures = [
    { label: t('gateFace.detector'), at: GATE_READING.LEVEL_DB, signed: false, id: 'level' },
    { label: t('controlLabels.gain'), at: GATE_READING.GAIN_DB, signed: true, id: 'gain' },
    { label: t('gateFace.in'), at: GATE_READING.IN_PEAK_DB, signed: false, id: 'in' },
    { label: t('gateFace.out'), at: GATE_READING.OUT_PEAK_DB, signed: false, id: 'out' },
  ].flatMap(({ label, at, signed, id }) => {
    const value = dbText(readingAt(readings, at), signed);
    return value === null ? [] : [{ label, value, testId: `gate-now-${id}` }];
  });
  return (
    <div className="wavelyne-dynface-now" data-testid="gate-now">
      {open !== null && (
        <LedWord state={open >= 0.5 ? 'on' : 'off'} testId="gate-open">
          {open >= 0.5 ? t('gateFace.open') : t('gateFace.closed')}
        </LedWord>
      )}
      <LevelMeter
        levelDb={readingAt(readings, GATE_READING.LEVEL_DB)}
        thresholdDb={threshold}
        closeDb={hysteresis > 0 ? threshold - hysteresis : null}
        label={t('gateFace.detector')}
        testId="gate-detector"
      />
      {figures.length > 0 && (
        <Display label={t('gateFace.readouts')} testId="gate-readouts" readouts={figures} />
      )}
    </div>
  );
}

type GateTab = 'key' | 'stereo' | 'output';

/** ⛔⛔ **Wavelyne Gate's face.** */
export function GateFace({ device, params, onParam }: Props) {
  const { t } = useTranslation();
  const [tab, setTab] = useState<GateTab>('key');
  const { control } = useFaceControls(params, onParam, 'gate-param');
  const panelId = `gate-detail-${device}`;
  return (
    <div className="wavelyne-dynface" data-testid="face-gate">
      <GateNow
        device={device}
        threshold={valueOf(params, 'threshold', -40)}
        hysteresis={valueOf(params, 'hysteresis', 0)}
      />
      <div className="wavelyne-dynface-row">
        <Group label={t('gateFace.groups.opening')} testId="gate-opening">
          <div className="wavelyne-dynface-controls">
            {control('style')}
            {control('threshold', { size: 'lg' })}
            {control('floor', { size: 'lg' })}
            {control('hysteresis')}
            {control('knee')}
            {control('ratio_down')}
            {control('ratio_up')}
          </div>
        </Group>
        <Group label={t('controlLabels.timing')} testId="gate-timing">
          <div className="wavelyne-dynface-controls">
            {control('attack')}
            {control('hold')}
            {control('release')}
            {control('lookahead')}
          </div>
        </Group>
      </div>
      <Tabs
        label={t('gateFace.detail')}
        value={tab}
        onChange={setTab}
        testId="gate-tabs"
        tabs={[
          { value: 'key', label: t('controlLabels.sidechain'), panelId, id: `${panelId}-key` },
          {
            value: 'stereo',
            label: t('controlLabels.stereo'),
            panelId,
            id: `${panelId}-stereo`,
          },
          {
            value: 'output',
            label: t('controlLabels.output'),
            panelId,
            id: `${panelId}-output`,
          },
        ]}
      />
      <div
        id={panelId}
        role="tabpanel"
        aria-labelledby={`${panelId}-${tab}`}
        className="wavelyne-dynface-detail"
        data-testid="gate-detail"
      >
        {tab === 'key' && (
          <div className="wavelyne-dynface-stack">
            <KeyBand
              device={device}
              low={valueOf(params, 'sidechain_hpf', 20)}
              high={valueOf(params, 'sidechain_lpf', 20_000)}
              testId="gate-key-band"
            />
            <div className="wavelyne-dynface-controls">
              {control('trigger')}
              {control('sidechain_hpf')}
              {control('sidechain_lpf')}
              {control('sidechain_slope')}
              {control('listen', { glyph: 'radar' })}
              {control('note_trigger', { as: 'number' })}
            </div>
          </div>
        )}
        {tab === 'stereo' && (
          <div className="wavelyne-dynface-controls">
            {control('stereo_link')}
            {control('channel_mode')}
          </div>
        )}
        {tab === 'output' && (
          <div className="wavelyne-dynface-controls">
            {control('wet_level')}
            {control('dry_level')}
            {control('mix')}
            {control('oversampling')}
          </div>
        )}
      </div>
    </div>
  );
}

/**
 * ⛔ **Wavelyne Smart Gate now**: the level that went in (the faces' own measurement, this
 * block's loudest sample) against its threshold, and what it is taking. ⚠ Nothing until the
 * engine has measured a block.
 */
function SmartGateNow({
  device,
  threshold,
  hysteresis,
}: {
  readonly device: string;
  readonly threshold: number;
  readonly hysteresis: number;
}) {
  const { t } = useTranslation();
  const live = useLiveFace(device, 0);
  const latest = live?.latest ?? null;
  if (latest === null) return null;
  const taking = dbText(-Math.abs(latest.reductionDb));
  return (
    <div className="wavelyne-dynface-now" data-testid="smart-gate-now">
      <LevelMeter
        levelDb={dbfs(latest.levelIn)}
        thresholdDb={threshold}
        closeDb={hysteresis > 0 ? threshold - hysteresis : null}
        label={t('gateFace.input')}
        testId="smart-gate-input"
      />
      {taking !== null && (
        <Display
          label={t('gateFace.readouts')}
          testId="smart-gate-readouts"
          readouts={[{ label: t('gateFace.taking'), value: taking, testId: 'smart-gate-taking' }]}
        />
      )}
    </div>
  );
}

/** ⛔⛔ **Wavelyne Smart Gate's face.** */
export function SmartGateFace({ device, params, onParam }: Props) {
  const { t } = useTranslation();
  const { control } = useFaceControls(params, onParam, 'smart-gate-param');
  return (
    <div className="wavelyne-dynface" data-testid="face-smart_gate">
      <SmartGateNow
        device={device}
        threshold={valueOf(params, 'threshold', -40)}
        hysteresis={valueOf(params, 'hysteresis', 0)}
      />
      <div className="wavelyne-dynface-row">
        <Group label={t('gateFace.groups.opening')} testId="smart-gate-opening">
          <div className="wavelyne-dynface-controls">
            {control('style')}
            {control('threshold', { size: 'lg' })}
            {control('floor', { size: 'lg' })}
            {control('ratio')}
            {control('knee')}
            {control('hysteresis')}
          </div>
        </Group>
        <Group label={t('controlLabels.timing')} testId="smart-gate-timing">
          <div className="wavelyne-dynface-controls">
            {control('attack')}
            {control('hold')}
            {control('release')}
            {control('look_ahead')}
            {control('grid_bias')}
          </div>
        </Group>
      </div>
      <div className="wavelyne-dynface-row">
        <Group label={t('controlLabels.sidechain')} testId="smart-gate-key">
          <KeyBand
            device={device}
            low={valueOf(params, 'range_low', 20)}
            high={valueOf(params, 'range_high', 20_000)}
            testId="smart-gate-key-band"
          />
          <div className="wavelyne-dynface-controls">
            {control('trigger')}
            {control('range_low')}
            {control('range_high')}
            {control('sidechain_slope')}
          </div>
        </Group>
        <Group label={t('controlLabels.output')} testId="smart-gate-output">
          <div className="wavelyne-dynface-controls">{control('mix')}</div>
        </Group>
      </div>
    </div>
  );
}
