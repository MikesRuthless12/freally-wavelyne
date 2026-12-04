/**
 * ⛔⛔ **WAVELYNE LIMITER'S FACE** — TASK-635 (Phase M12; TASK-624's device). An original layout in
 * THE LAYOUT PASS's look (direction C, Hardware Modern), on the fleet knob, both themes.
 *
 * - **Its head**: the algorithm (eight, by their names of ours), the true-peak factor, and the
 *   multiband switch;
 * - **the display**: **the waveform** — what went in mirrored about the centre, what came out
 *   inside it, the reduction hanging from the top, block by block from the engine's own instance
 *   — and **the loudness column**: momentary and short-term against the target, on the scale the
 *   producer chose;
 * - **the strip**: integrated, short-term, momentary, range, true peak and PLR, absolute or
 *   relative to the target (its View), and the loudest moments since the reset;
 * - **the main knobs** large: gain, ceiling, release, look-ahead, attack;
 * - **the detail behind tabs**: the links and listening, the multiband mode — **its bands across
 *   the frequency axis, each showing the reduction it takes now** (the device's per-band
 *   reading) — the loudness meter's controls, and the requantising.
 *
 * ⛔ Every picture is a measurement (`flagview.rs`'s `limiter_view`, the face bank's history); a
 * face whose engine has not answered draws none.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { LimiterView } from '../../../bindings/LimiterView';
import { useLiveFace } from '../../../state/faces';
import { useReducedMotion } from '../../../state/motion';
import type { GlyphName } from '../../glyphs/geometry';
import { Display } from '../../kit/Panel';
import { Tabs } from '../../kit/Tabs';
import { xOfHz } from '../liveReadings';
import { usePlotInks } from '../look/parts';
import { PlotInks } from '../look/Pictures';

import type { FlagshipFaceProps } from './CompressorFaces';
import { MAIN_KNOB, useControls } from './controls';
import { FaceFull } from './FaceFull';
import { HistoryTrace } from './HistoryTrace';
import { dbText, reductionText, usePolled, yAt } from './live';

import './flagship.css';

/** The glyph of each of the Limiter's switches. */
const LIMITER_GLYPHS: Readonly<Record<string, GlyphName>> = {
  delta: 'compare',
  unity_gain: 'loudness',
  dc_filter: 'mirror',
  auto_reset: 'refresh',
  multiband: 'group',
  priority_link: 'link',
};

/** The multiband mode's bands. */
const BANDS = 5;
/** How far a band's reduction reaches down its column, dB. */
const BAND_REACH = 12;
/** ⚠ The meters' floor: nothing measured yet. */
const FLOOR = -119;

/** A loudness as the strip shows it: absolute in LUFS, or relative to the target in LU. */
function loudnessText(value: number | undefined, target: number, relative: boolean): string {
  if (value === undefined || !Number.isFinite(value) || value <= FLOOR) return '—';
  if (!relative) return `${value.toFixed(1)} LUFS`;
  const lu = value - target;
  return `${lu >= 0 ? '+' : ''}${lu.toFixed(1)} LU`;
}

/**
 * ⛔ **The loudness column**: momentary and short-term against the target, ±`scale` LU about it.
 * ⚠ Nothing measured yet, nothing drawn.
 */
function LoudnessColumn({
  view,
  target,
  scale,
  label,
}: {
  readonly view: LimiterView;
  readonly target: number;
  readonly scale: number;
  readonly label: string;
}) {
  const W = 80;
  const H = 140;
  const inks = usePlotInks();
  const y = (lufs: number) => yAt(lufs, target + scale, target - scale * 2, H);
  const bar = (value: number, x: number, kind: string, testId: string) =>
    value > FLOOR ? (
      <rect
        className="wavelyne-flag-bar"
        data-kind={kind}
        x={x}
        width={22}
        y={y(value)}
        height={Math.max(0, H - y(value))}
        fill={`url(#${inks}-body)`}
        data-testid={testId}
      />
    ) : null;
  return (
    <svg
      className="wavelyne-flag-plot"
      viewBox={`0 0 ${String(W)} ${String(H)}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
      data-testid="limiter-loudness"
    >
      <PlotInks inks={inks} top={0} foot={H} />
      <rect className="wavelyne-flag-bar-track" x={10} width={22} y={0} height={H} />
      <rect className="wavelyne-flag-bar-track" x={46} width={22} y={0} height={H} />
      {bar(view.momentary, 10, 'momentary', 'limiter-loudness-momentary')}
      {bar(view.shortTerm, 46, 'short', 'limiter-loudness-short')}
      <line
        className="wavelyne-flag-target"
        x1={4}
        x2={W - 4}
        y1={y(target)}
        y2={y(target)}
        data-testid="limiter-loudness-target"
      />
    </svg>
  );
}

/**
 * ⛔ **The multiband mode's bands across the frequency axis**: the crossovers as rules, each
 * band's column holding the reduction it takes now (hanging from the top), its gain as a tick.
 */
function BandsPlot({
  crossovers,
  gains,
  reductions,
  solo,
  label,
}: {
  readonly crossovers: readonly number[];
  readonly gains: readonly number[];
  readonly reductions: readonly number[] | null;
  readonly solo: number;
  readonly label: string;
}) {
  const W = 480;
  const H = 96;
  const edges = [0, ...crossovers.map((hz) => xOfHz(hz, W)), W];
  const down = (db: number) => yAt(-Math.abs(db), 0, -BAND_REACH, H);
  const gainY = (db: number) => yAt(db, BAND_REACH, -BAND_REACH, H);
  return (
    <svg
      className="wavelyne-flag-plot"
      data-size="short"
      viewBox={`0 0 ${String(W)} ${String(H)}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
      data-testid="limiter-bands"
    >
      {Array.from({ length: BANDS }, (_, band) => {
        const from = edges[band] ?? 0;
        const to = edges[band + 1] ?? W;
        const width = Math.max(1, to - from - 2);
        const taken = reductions?.[band];
        return (
          <g key={band} data-band={band + 1} data-solo={solo === band + 1 ? 'true' : undefined}>
            <rect
              className="wavelyne-flag-bar-track"
              x={from + 1}
              width={width}
              y={0}
              height={H}
            />
            {taken !== undefined && (
              <rect
                className="wavelyne-flag-taken"
                x={from + 1}
                width={width}
                y={0}
                height={down(taken)}
                data-testid={`limiter-band-reduction-${String(band + 1)}`}
              />
            )}
            <line
              className="wavelyne-flag-target"
              x1={from + 4}
              x2={to - 4}
              y1={gainY(gains[band] ?? 0)}
              y2={gainY(gains[band] ?? 0)}
            />
          </g>
        );
      })}
      {crossovers.map((hz, at) => (
        <line
          key={at}
          className="wavelyne-flag-threshold"
          x1={xOfHz(hz, W)}
          x2={xOfHz(hz, W)}
          y1={0}
          y2={H}
        />
      ))}
    </svg>
  );
}

type LimiterTab = 'links' | 'multiband' | 'loudness' | 'output';

/** ⛔⛔ **Wavelyne Limiter's face.** */
export function LimiterFace({ device, params, onParam }: FlagshipFaceProps) {
  const { t } = useTranslation();
  const controls = useControls(params, onParam, 'limiter', LIMITER_GLYPHS);
  const live = useLiveFace(device, 0);
  const reduced = useReducedMotion();
  const view = usePolled<LimiterView>('limiter_view', { device });
  const [tab, setTab] = useState<LimiterTab>('links');
  const reduction = live?.latest?.reductionDb ?? null;
  const target = controls.value('loudness_target', -14);
  const scale = controls.value('loudness_scale') >= 0.5 ? 18 : 9;
  const relative = controls.value('loudness_view') >= 0.5;
  const multiband = controls.value('multiband') >= 0.5;
  const panelId = `limiter-detail-${device}`;
  const crossovers = [1, 2, 3, 4].map((n) => controls.value(`crossover${String(n)}`));
  const gains = [1, 2, 3, 4, 5].map((n) => controls.value(`band${String(n)}_gain`));

  return (
    <div className="wavelyne-flag-face" data-testid="face-limiter">
      <FaceFull live={live} />
      <div className="wavelyne-flag-head">
        {controls.draw('character', { dropdown: true })}
        {controls.draw('oversample', { dropdown: true })}
        {controls.draw('multiband')}
      </div>
      {((live !== undefined && !reduced && live.history.length > 0) || view !== null) && (
        <div className="wavelyne-flag-screen">
          {live !== undefined && !reduced && live.history.length > 0 && (
            <div className="wavelyne-flag-window">
              <HistoryTrace
                live={live}
                look="wave"
                label={t('flagship.limiter.waveform')}
                testId="limiter-waveform"
              />
            </div>
          )}
          {view !== null && (
            <div className="wavelyne-flag-window" data-size="narrow">
              <LoudnessColumn
                view={view}
                target={target}
                scale={scale}
                label={t('flagship.limiter.loudness', {
                  momentary: loudnessText(view.momentary, target, relative),
                  short: loudnessText(view.shortTerm, target, relative),
                })}
              />
            </div>
          )}
        </div>
      )}
      <Display
        label={t('flagship.limiter.readouts')}
        testId="limiter-readouts"
        readouts={[
          {
            label: t('flagship.reduction'),
            value: reductionText(reduction),
            testId: 'limiter-reduction',
          },
          {
            label: t('flagship.limiter.integrated'),
            value: loudnessText(view?.integrated, target, relative),
            testId: 'limiter-integrated',
          },
          {
            label: t('flagship.limiter.shortTerm'),
            value: loudnessText(view?.shortTerm, target, relative),
            testId: 'limiter-short-term',
          },
          {
            label: t('flagship.limiter.momentary'),
            value: loudnessText(view?.momentary, target, relative),
            testId: 'limiter-momentary',
          },
          {
            label: t('flagship.limiter.range'),
            value: view === null || view.range <= FLOOR ? '—' : `${view.range.toFixed(1)} LU`,
            testId: 'limiter-range',
          },
          {
            label: t('flagship.limiter.truePeak'),
            value: view === null ? '—' : dbText(view.truePeak, 'dBTP'),
            testId: 'limiter-true-peak',
          },
          {
            label: t('flagship.limiter.plr'),
            value: view === null || view.plr === 0 ? '—' : `${view.plr.toFixed(1)} LU`,
            testId: 'limiter-plr',
          },
          {
            label: t('flagship.limiter.loudest'),
            value: loudnessText(view?.loudestShortTerm, target, relative),
            testId: 'limiter-loudest',
          },
        ]}
      />
      <div
        className="wavelyne-flag-row wavelyne-flag-main"
        role="group"
        aria-label={t('flagship.main')}
        data-testid="limiter-main"
      >
        {controls.drawAll(['gain', 'ceiling', 'release', 'lookahead', 'attack'], {
          size: MAIN_KNOB,
        })}
      </div>
      <Tabs
        label={t('flagship.detail')}
        value={tab}
        onChange={setTab}
        testId="limiter-tabs"
        tabs={[
          { value: 'links', label: t('flagship.limiter.links'), panelId },
          { value: 'multiband', label: t('flagship.limiter.multiband'), panelId },
          { value: 'loudness', label: t('flagship.limiter.meter'), panelId },
          { value: 'output', label: t('flagship.limiter.requantise'), panelId },
        ]}
      />
      <div
        id={panelId}
        role="tabpanel"
        className="wavelyne-flag-panel"
        data-testid="limiter-detail"
      >
        {tab === 'links' && (
          <div className="wavelyne-flag-row">
            {controls.drawAll([
              'transient_link',
              'release_link',
              'unity_gain',
              'dc_filter',
              'delta',
            ])}
          </div>
        )}
        {tab === 'multiband' && (
          <>
            {!multiband && (
              <p className="wavelyne-flag-note" data-testid="limiter-multiband-off">
                {t('flagship.limiter.multibandOff')}
              </p>
            )}
            <div className="wavelyne-flag-window" data-size="wide">
              <BandsPlot
                crossovers={crossovers}
                gains={gains}
                reductions={multiband ? (view?.bandReductionDb ?? null) : null}
                solo={Math.round(controls.value('band_solo'))}
                label={t('flagship.limiter.bands', {
                  taken: (view?.bandReductionDb ?? [])
                    .map((db, at) => `${String(at + 1)}: ${reductionText(db)}`)
                    .join(', '),
                })}
              />
            </div>
            <div className="wavelyne-flag-row">
              {controls.drawAll([
                'crossover1',
                'crossover2',
                'crossover3',
                'crossover4',
                'crossover_phase',
              ])}
            </div>
            <div className="wavelyne-flag-row">
              {controls.drawAll([
                'band1_gain',
                'band2_gain',
                'band3_gain',
                'band4_gain',
                'band5_gain',
              ])}
            </div>
            <div className="wavelyne-flag-row">
              {controls.drawAll([
                'band1_priority',
                'band2_priority',
                'band3_priority',
                'band4_priority',
                'band5_priority',
              ])}
            </div>
            <div className="wavelyne-flag-row">
              {controls.drawAll(['separation', 'band_solo', 'priority_link'])}
            </div>
          </>
        )}
        {tab === 'loudness' && (
          <div className="wavelyne-flag-row">
            {controls.drawAll([
              'meter',
              'auto_reset',
              'loudness_target',
              'loudness_scale',
              'loudness_view',
            ])}
          </div>
        )}
        {tab === 'output' && (
          <div className="wavelyne-flag-row">
            {controls.drawAll(['bit_depth', 'dither', 'noise_shaping'])}
          </div>
        )}
      </div>
    </div>
  );
}
