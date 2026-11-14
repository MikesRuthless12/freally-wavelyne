/**
 * ⛔⛔ **WAVELYNE MULTIBAND'S FACE** — TASK-635 (Phase M12; the device TASK-625 raised). An
 * original layout in THE LAYOUT PASS's look (direction C, Hardware Modern), never a reference's
 * panel, colours or display:
 *
 * - **The bands, live** (`BandMap`): every band in use on the one frequency axis — a split band a
 *   column between its crossovers, a floating band a bell over its width — with the live spectrum
 *   under them and each band's gain change this block rising or falling from the 0 dB line (its
 *   own reading, `device_readings`); the chosen band lit, a band muted or passed untouched
 *   dashed. Each band's gain as a figure beside it.
 * - **The mode**: Multiband or Up and Down, how many bands, what is listened to.
 * - **One band at a time** behind its tab — its level, ratio, timing and output first; its
 *   floating bell, its detector and its stereo behind their own tabs.
 * - **The whole device** behind tabs: the split (crossovers, phase, slope), the amount, the
 *   output.
 *
 * ⛔ Every one of its 166 controls is drawn here, so the panel's grid stands aside
 * (`OWN_CONTROLS`).
 */

import { useCallback, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../bindings/PanelParam';
import { NEED_SPECTRUM } from '../../lib/faceBridge';
import { useLiveFace } from '../../state/faces';
import { Display, Group } from '../kit/Panel';
import { Tabs } from '../kit/Tabs';

import { MULTIBAND_MAX, multibandBands } from './bandLayout';
import { useFaceControls } from './faceControls';
import { BandMap } from './faceParts';
import { dbText, readingAt, useDeviceReadings } from './faceReadings';

import './dynfaces.css';

interface Props {
  readonly device: string;
  /** Every control, as the panel holds it. */
  readonly params: readonly PanelParam[];
  /** Turns one of the device's controls, as the panel's knobs do. */
  readonly onParam: (index: number, value: number) => void;
}

type BandTab = 'dynamics' | 'shape' | 'detector' | 'stereo';
type DeviceTab = 'split' | 'amount' | 'output';

/** ⛔ Each tab's name: the catalogue's own word where it has one. */
const BAND_TABS: Readonly<Record<BandTab, string>> = {
  dynamics: 'controlLabels.dynamics',
  shape: 'controlLabels.shape',
  detector: 'multibandFace.tabs.detector',
  stereo: 'controlLabels.stereo',
};
const DEVICE_TABS: Readonly<Record<DeviceTab, string>> = {
  split: 'controlLabels.split',
  amount: 'controlLabels.amount',
  output: 'controlLabels.output',
};

/**
 * ⛔ **The bands now** — the map and each band's figure. ⚠ Its own component, so a read redraws
 * the picture alone, never the knobs under it.
 */
function MultibandNow({
  device,
  value,
  chosen,
  onChoose,
}: {
  readonly device: string;
  readonly value: (id: string, fallback: number) => number;
  readonly chosen: number;
  readonly onChoose: (band: number) => void;
}) {
  const { t } = useTranslation();
  const readings = useDeviceReadings(device);
  const live = useLiveFace(device, NEED_SPECTRUM);
  const spectrum =
    live !== undefined && live.bandsIn !== null && live.bandsOut !== null
      ? { in: live.bandsIn, out: live.bandsOut }
      : null;
  const gains =
    readings === null
      ? null
      : Array.from({ length: MULTIBAND_MAX }, (_, slot) => readingAt(readings, slot));
  const name = (band: number) => t('faceParts.bandN', { n: band + 1 });
  const bands = multibandBands(value, gains, name);
  const figures = bands.flatMap((band, at) => {
    const text = dbText(band.gainDb, true);
    return text === null
      ? []
      : [{ label: band.label, value: text, testId: `multiband-gain-${String(at)}` }];
  });
  const said = bands
    .map((band) => {
      const text = dbText(band.gainDb, true);
      return text === null ? band.label : `${band.label} ${text}`;
    })
    .join(', ');
  return (
    <div className="wavelyne-dynface-now" data-testid="multiband-now">
      <BandMap
        bands={bands}
        spectrum={spectrum}
        chosen={chosen}
        onChoose={onChoose}
        label={t('multibandFace.map', { bands: said })}
        testId="multiband-map"
      />
      {figures.length > 0 && (
        <Display label={t('multibandFace.gains')} testId="multiband-gains" readouts={figures} />
      )}
    </div>
  );
}

/** ⛔⛔ **Wavelyne Multiband's face.** */
export function MultibandFace({ device, params, onParam }: Props) {
  const { t } = useTranslation();
  const [picked, setPicked] = useState(0);
  const [bandTab, setBandTab] = useState<BandTab>('dynamics');
  const [deviceTab, setDeviceTab] = useState<DeviceTab>('split');
  const { value, control } = useFaceControls(params, onParam, 'multiband-param');
  const upAndDown = Math.round(value('mode', 0)) === 1;
  const count = upAndDown ? 3 : Math.min(MULTIBAND_MAX, Math.max(1, Math.round(value('bands', 4))));
  const chosen = Math.min(picked, count - 1);
  const n = chosen + 1;
  /** One of the chosen band's controls, by its own name in the band (*Threshold*). */
  const own = useCallback(
    (field: string, key: string, size?: 'lg') =>
      control(`band${String(n)}_${field}`, {
        label: t(key),
        ...(size === undefined ? {} : { size }),
      }),
    [control, n, t],
  );
  const bandsId = `multiband-band-${device}`;
  const bandDetailId = `multiband-band-detail-${device}`;
  const deviceId = `multiband-device-${device}`;

  return (
    <div className="wavelyne-dynface" data-testid="face-multiband">
      <MultibandNow device={device} value={value} chosen={chosen} onChoose={setPicked} />
      <div className="wavelyne-dynface-row">
        <Group label={t('controlLabels.mode')} testId="multiband-mode">
          <div className="wavelyne-dynface-controls">
            {control('mode')}
            {control('bands', { as: 'dropdown' })}
            {control('listen')}
          </div>
        </Group>
      </div>
      <Tabs
        label={t('multibandFace.choose')}
        value={String(chosen)}
        onChange={(next) => setPicked(Number(next))}
        testId="multiband-bands"
        tabs={Array.from({ length: count }, (_, at) => ({
          value: String(at),
          label: t('faceParts.bandN', { n: at + 1 }),
          panelId: bandsId,
          id: `${bandsId}-${String(at)}`,
        }))}
      />
      <div
        id={bandsId}
        role="tabpanel"
        aria-labelledby={`${bandsId}-${String(chosen)}`}
        className="wavelyne-dynface-stack"
        data-testid="multiband-band"
        data-band={chosen}
      >
        <Tabs
          label={t('multibandFace.bandDetail')}
          value={bandTab}
          onChange={setBandTab}
          testId="multiband-band-tabs"
          tabs={(['dynamics', 'shape', 'detector', 'stereo'] as const).map((tab) => ({
            value: tab,
            label: t(BAND_TABS[tab]),
            panelId: bandDetailId,
            id: `${bandDetailId}-${tab}`,
          }))}
        />
        <div
          id={bandDetailId}
          role="tabpanel"
          aria-labelledby={`${bandDetailId}-${bandTab}`}
          className="wavelyne-dynface-detail"
          data-testid="multiband-band-detail"
        >
          {bandTab === 'dynamics' && (
            <>
              <Group label={t('controlLabels.level')} testId="multiband-level">
                <div className="wavelyne-dynface-controls">
                  {own('threshold', 'controlLabels.threshold', 'lg')}
                  {own('range', 'controlLabels.range')}
                  {own('knee', 'controlLabels.knee')}
                  {own('gap', 'multibandFace.controls.gap')}
                </div>
              </Group>
              <Group label={t('controlLabels.ratio')} testId="multiband-ratio">
                <div className="wavelyne-dynface-controls">
                  {own('mode', 'controlLabels.mode')}
                  {own('ratio_down', 'controlLabels.ratioDown')}
                  {own('ratio_up', 'controlLabels.ratioUp')}
                  {own('down', 'multibandFace.controls.down')}
                  {own('up', 'multibandFace.controls.up')}
                </div>
              </Group>
              <Group label={t('controlLabels.timing')} testId="multiband-timing">
                <div className="wavelyne-dynface-controls">
                  {own('attack', 'controlLabels.attack')}
                  {own('release', 'controlLabels.release')}
                  {own('lookahead', 'controlLabels.lookahead')}
                </div>
              </Group>
              <Group label={t('multibandFace.groups.band')} testId="multiband-output-band">
                <div className="wavelyne-dynface-controls">
                  {own('gain', 'controlLabels.gain', 'lg')}
                  {own('state', 'multibandFace.controls.state')}
                </div>
              </Group>
            </>
          )}
          {bandTab === 'shape' && (
            <div className="wavelyne-dynface-controls">
              {upAndDown && (
                <p className="wavelyne-dynface-note" data-testid="multiband-no-float">
                  {t('multibandFace.noFloat')}
                </p>
              )}
              {control(`band${String(n)}_floating`, {
                label: t('multibandFace.controls.floating'),
                glyph: 'slide',
              })}
              {own('frequency', 'controlLabels.frequency')}
              {own('q', 'multibandFace.controls.q')}
            </div>
          )}
          {bandTab === 'detector' && (
            <div className="wavelyne-dynface-controls">
              {own('trigger', 'controlLabels.trigger')}
              {own('detect', 'controlLabels.detect')}
              {own('detect_low', 'multibandFace.controls.detectLow')}
              {own('detect_high', 'multibandFace.controls.detectHigh')}
            </div>
          )}
          {bandTab === 'stereo' && (
            <div className="wavelyne-dynface-controls">
              {own('channels', 'controlLabels.channels')}
              {own('link', 'controlLabels.link')}
              {own('mid_side', 'multibandFace.controls.midSide')}
            </div>
          )}
        </div>
      </div>
      <Tabs
        label={t('multibandFace.deviceDetail')}
        value={deviceTab}
        onChange={setDeviceTab}
        testId="multiband-device-tabs"
        tabs={(['split', 'amount', 'output'] as const).map((tab) => ({
          value: tab,
          label: t(DEVICE_TABS[tab]),
          panelId: deviceId,
          id: `${deviceId}-${tab}`,
        }))}
      />
      <div
        id={deviceId}
        role="tabpanel"
        aria-labelledby={`${deviceId}-${deviceTab}`}
        className="wavelyne-dynface-detail"
        data-testid="multiband-device"
      >
        {deviceTab === 'split' && (
          <div className="wavelyne-dynface-controls">
            {upAndDown ? (
              <p className="wavelyne-dynface-note" data-testid="multiband-fixed-split">
                {t('multibandFace.fixedSplit')}
              </p>
            ) : (
              Array.from({ length: count - 1 }, (_, at) => control(`crossover_${String(at + 1)}`))
            )}
            {control('crossover_phase')}
            {control('slope', { as: 'dropdown' })}
          </div>
        )}
        {deviceTab === 'amount' && (
          <div className="wavelyne-dynface-controls">
            {control('depth', { size: 'lg' })}
            {control('upward')}
            {control('downward')}
            {control('time')}
            {control('release_mode')}
          </div>
        )}
        {deviceTab === 'output' && (
          <div className="wavelyne-dynface-controls">
            {control('input')}
            {control('threshold_offset')}
            {control('range_offset')}
            {control('lookahead')}
            {control('oversampling')}
            {control('mix')}
            {control('output', { size: 'lg' })}
          </div>
        )}
      </div>
    </div>
  );
}
