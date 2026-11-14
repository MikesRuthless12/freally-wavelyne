/**
 * ⛔⛔ **WAVELYNE TRANSIENT SHAPER'S FACE** — TASK-635 (Phase M12; the device TASK-630 raised).
 * An original layout in THE LAYOUT PASS's look (direction C, Hardware Modern). The panel above
 * draws its gain scrolling and its needle; this face draws the device now and every control:
 *
 * - **Now** (its own readings, `device_readings`): the gain it is shaping by, the guard's hold
 *   on the peaks (or, the guard off, how far over full scale it went — a warning word beside its
 *   LED), the highest peak out, the automatic pad, and in the spectral mode its onset.
 * - **The shape** (the mode; attack and sustain large; output and mix) and **the guard**.
 * - Behind tabs: the **envelope** (the shapes, times and sensitivities, the detector), the
 *   **bands** (their split over the live spectrum and each band's attack, sensitivity and
 *   switch), the **spectral** mode (its detector's band over the live spectrum, precision,
 *   recovery, window and rate) and the **stereo**.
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

import { shaperBands } from './bandLayout';
import { useFaceControls } from './faceControls';
import { BandMap } from './faceParts';
import { dbText, readingAt, useDeviceReadings } from './faceReadings';
import { BandSpectrum } from './LiveFace';

import './dynfaces.css';

/** ⛔ `Wavelyne Transient Shaper`'s readings, by slot (`transient_shaper::reading`). */
const GAIN_DB = 0;
const GUARD_DB = 1;
const OVER_DB = 2;
const HELD_PEAK_DB = 3;
const PAD_DB = 5;
const ONSET_DB = 6;

interface Props {
  readonly device: string;
  /** Every control, as the panel holds it. */
  readonly params: readonly PanelParam[];
  /** Turns one of the device's controls, as the panel's knobs do. */
  readonly onParam: (index: number, value: number) => void;
}

type ShaperTab = 'envelope' | 'bands' | 'spectral' | 'stereo';

/** ⛔ Each tab's name: the catalogue's own word where it has one. */
const TABS: Readonly<Record<ShaperTab, string>> = {
  envelope: 'transientFace.tabs.envelope',
  bands: 'controlLabels.bands',
  spectral: 'transientFace.tabs.spectral',
  stereo: 'controlLabels.stereo',
};

/**
 * ⛔ **The shaper now.** ⚠ Its own component, so a read redraws these alone, never the knobs.
 */
function ShaperNow({
  device,
  guard,
  pad,
  spectral,
}: {
  readonly device: string;
  /** Whether the clip guard is on. */
  readonly guard: boolean;
  /** Whether the automatic pad is on. */
  readonly pad: boolean;
  /** Whether it works spectrally. */
  readonly spectral: boolean;
}) {
  const { t } = useTranslation();
  const readings = useDeviceReadings(device);
  if (readings === null) return null;
  const over = readingAt(readings, OVER_DB);
  const shown: { label: string; slot: number; signed: boolean; id: string; when: boolean }[] = [
    { label: t('transientFace.shaping'), slot: GAIN_DB, signed: true, id: 'gain', when: true },
    { label: t('transientFace.guard'), slot: GUARD_DB, signed: true, id: 'guard', when: guard },
    { label: t('transientFace.peak'), slot: HELD_PEAK_DB, signed: false, id: 'peak', when: true },
    { label: t('transientFace.pad'), slot: PAD_DB, signed: true, id: 'pad', when: pad },
    { label: t('transientFace.onset'), slot: ONSET_DB, signed: true, id: 'onset', when: spectral },
  ];
  const figures = shown.flatMap(({ label, slot, signed, id, when }) => {
    const value = when ? dbText(readingAt(readings, slot), signed) : null;
    return value === null ? [] : [{ label, value, testId: `transient-now-${id}` }];
  });
  const overText = !guard && over !== null && over > 0 ? dbText(over, true) : null;
  return (
    <div className="wavelyne-dynface-now" data-testid="transient-now">
      {figures.length > 0 && (
        <Display
          label={t('transientFace.readouts')}
          testId="transient-readouts"
          readouts={figures}
        />
      )}
      {overText !== null && (
        <LedWord state="warn" testId="transient-over">
          {t('transientFace.over', { amount: overText })}
        </LedWord>
      )}
    </div>
  );
}

/**
 * ⛔ **The live spectrum under a picture of bands** — the split bands, or the spectral detector's
 * band. ⚠ The bands are the CONTROLS; nothing is drawn of the sound until it is measured.
 */
function ShaperPicture({
  device,
  value,
  spectral,
}: {
  readonly device: string;
  readonly value: (id: string, fallback: number) => number;
  readonly spectral: boolean;
}) {
  const { t } = useTranslation();
  const live = useLiveFace(device, NEED_SPECTRUM);
  const spectrum =
    live !== undefined && live.bandsIn !== null && live.bandsOut !== null
      ? { in: live.bandsIn, out: live.bandsOut }
      : null;
  if (spectral) {
    if (spectrum === null) return null;
    return (
      <div className="wavelyne-dynface-key" data-testid="transient-detector-band">
        <BandSpectrum
          spectrum={spectrum}
          band={{ low: value('detect_low_cut', 20), high: value('detect_high_cut', 20_000) }}
          label={t('transientFace.detectorBand')}
        />
      </div>
    );
  }
  const bands = shaperBands(value, (band) => t('faceParts.bandN', { n: band + 1 }));
  return (
    <BandMap
      bands={bands}
      spectrum={spectrum}
      chosen={-1}
      label={t('transientFace.map', { bands: bands.map((band) => band.label).join(', ') })}
      testId="transient-map"
    />
  );
}

/** ⛔⛔ **Wavelyne Transient Shaper's face.** */
export function TransientShaperFace({ device, params, onParam }: Props) {
  const { t } = useTranslation();
  const { value, control } = useFaceControls(params, onParam, 'transient-param');
  const spectral = Math.round(value('mode', 0)) === 1;
  const [tab, setTab] = useState<ShaperTab>(spectral ? 'spectral' : 'envelope');
  const count = Math.min(4, Math.max(1, Math.round(value('bands', 1))));
  const panelId = `transient-detail-${device}`;
  return (
    <div className="wavelyne-dynface" data-testid="face-transient_shaper">
      <ShaperNow
        device={device}
        guard={value('clip_guard', 1) >= 1}
        pad={value('auto_pad', 0) >= 1}
        spectral={spectral}
      />
      <div className="wavelyne-dynface-row">
        <Group label={t('controlLabels.shape')} testId="transient-shape">
          <div className="wavelyne-dynface-controls">
            {control('mode')}
            {control('attack', { size: 'lg' })}
            {control('sustain', { size: 'lg' })}
            {control('output')}
            {control('mix')}
          </div>
        </Group>
        <Group label={t('transientFace.groups.guard')} testId="transient-guard">
          <div className="wavelyne-dynface-controls">
            {control('clip_guard', { glyph: 'loudness' })}
            {control('guard_mode')}
            {control('auto_pad', { glyph: 'stepLess' })}
            {control('delta', { glyph: 'compare' })}
          </div>
        </Group>
      </div>
      <Tabs
        label={t('transientFace.detail')}
        value={tab}
        onChange={setTab}
        testId="transient-tabs"
        tabs={(['envelope', 'bands', 'spectral', 'stereo'] as const).map((each) => ({
          value: each,
          label: t(TABS[each]),
          panelId,
          id: `${panelId}-${each}`,
        }))}
      />
      <div
        id={panelId}
        role="tabpanel"
        aria-labelledby={`${panelId}-${tab}`}
        className="wavelyne-dynface-detail"
        data-testid="transient-detail"
      >
        {tab === 'envelope' && (
          <>
            <Group label={t('controlLabels.attack')} testId="transient-attack">
              <div className="wavelyne-dynface-controls">
                {control('attack_shape')}
                {control('attack_time')}
                {control('attack_sensitivity')}
              </div>
            </Group>
            <Group label={t('controlLabels.sustain')} testId="transient-sustain">
              <div className="wavelyne-dynface-controls">
                {control('sustain_shape')}
                {control('sustain_time')}
                {control('sustain_sensitivity')}
              </div>
            </Group>
            <Group label={t('transientFace.groups.detector')} testId="transient-detector">
              <div className="wavelyne-dynface-controls">
                {control('detect')}
                {control('fast_time')}
                {control('slow_time')}
                {control('sidechain_hpf')}
              </div>
            </Group>
          </>
        )}
        {tab === 'bands' && (
          <div className="wavelyne-dynface-stack">
            {!spectral && <ShaperPicture device={device} value={value} spectral={false} />}
            <div className="wavelyne-dynface-controls">
              {control('bands', { as: 'segmented' })}
              {Array.from({ length: count - 1 }, (_, at) => control(`crossover_${String(at + 1)}`))}
            </div>
            <div className="wavelyne-dynface-bands" data-testid="transient-bands">
              {Array.from({ length: count }, (_, at) => {
                const n = String(at + 1);
                return (
                  <Group
                    key={n}
                    label={t('faceParts.bandN', { n: at + 1 })}
                    testId={`transient-band-${n}`}
                  >
                    {control(`band${n}_active`, {
                      label: t('controlLabels.active'),
                      glyph: 'confirm',
                    })}
                    {control(`band${n}_attack`, { label: t('controlLabels.attack') })}
                    {control(`band${n}_sensitivity`, { label: t('controlLabels.sensitivity') })}
                  </Group>
                );
              })}
            </div>
          </div>
        )}
        {tab === 'spectral' && (
          <div className="wavelyne-dynface-stack">
            {spectral && <ShaperPicture device={device} value={value} spectral />}
            <div className="wavelyne-dynface-controls">
              {control('precision')}
              {control('recovery_tilt')}
              {control('window_size')}
              {control('update_rate')}
              {control('detect_low_cut')}
              {control('detect_high_cut')}
              {control('detector_tilt')}
            </div>
          </div>
        )}
        {tab === 'stereo' && (
          <div className="wavelyne-dynface-controls">
            {control('channel_mode')}
            {control('stereo_link')}
            {control('stereo_lean')}
          </div>
        )}
      </div>
    </div>
  );
}
