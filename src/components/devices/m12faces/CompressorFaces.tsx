/**
 * ⛔⛔ **WAVELYNE COMPRESSOR'S AND WAVELYNE BUS COMPRESSOR'S FACES** — TASK-635 (Phase M12;
 * TASK-622, TASK-623's devices). Each an original layout in THE LAYOUT PASS's look (direction C,
 * Hardware Modern), on the fleet knob, both themes.
 *
 * **Wavelyne Compressor**:
 * - its head: the Style, the Circuit and its Voicing — the character of the thing first;
 * - the display: **the transfer curve** at the threshold in force (the device's own
 *   `transfer_db`, the Auto Threshold's offset read live), the knee shaded, the sound now riding
 *   it as a dot; and **the scrolling history** of what went in, what came out and the reduction,
 *   against the threshold;
 * - a display strip of its readings: the reduction now, what the detector hears, the threshold,
 *   ratio, knee and make-up in force, the key's level, and the Clip Guard's light;
 * - the main knobs large (threshold, ratio, attack, release, knee, make-up, mix) and its autos;
 * - the detail behind tabs: the curve's shape, the side chain (its trigger, its six-band EQ drawn
 *   over the key it hears), stereo, and colour.
 *
 * **Wavelyne Bus Compressor**: its meter (the reduction now on an arc of its own), the history,
 * the readings (release and ratio in force, how dense the programme reads, the peak and RMS paths
 * in the mastering mode, the fade), the main knobs, and the mastering, side-chain and output
 * detail behind tabs.
 *
 * ⛔ Every picture is a measurement (`flagview.rs`); a face whose engine has not answered draws
 * none. ⚠ The rack's generic grid and picture stand aside (`OWN_CONTROLS`, `OWN_PICTURE`).
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { BusCompressorReadings } from '../../../bindings/BusCompressorReadings';
import type { CompressorView } from '../../../bindings/CompressorView';
import type { PanelParam } from '../../../bindings/PanelParam';
import { useLiveFace } from '../../../state/faces';
import { useReducedMotion } from '../../../state/motion';
import type { GlyphName } from '../../glyphs/geometry';
import { Display, LedWord } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';
import { Tabs } from '../../kit/Tabs';

import { usePlotInks } from '../look/parts';
import { PlotInks } from '../look/Pictures';
import { SwingInk } from '../look/ShapePictures';

import { MAIN_KNOB, useControls } from './controls';
import { FaceFull } from './FaceFull';
import { HistoryTrace } from './HistoryTrace';
import { dbText, linePath, reductionText, smoothArea, smoothLine, usePolled, yAt } from './live';

import './flagship.css';

export interface FlagshipFaceProps {
  readonly track: string;
  readonly device: string;
  /** Every control, as the panel holds it. */
  readonly params: readonly PanelParam[];
  /** Moves one control, as the panel's knobs do. */
  readonly onParam: (index: number, value: number) => void;
}

/** The glyph of each of the Compressor's switches. */
const COMPRESSOR_GLYPHS: Readonly<Record<string, GlyphName>> = {
  limit: 'stop',
  auto_release: 'refresh',
  auto_makeup: 'loudness',
  auto_threshold: 'follow',
  clip_guard: 'bolt',
};

/** ⚠ The ratio the device reads out for ∞ (`RATIO_INFINITE_READING`) and anything past it. */
const INFINITE_RATIO = 1_000;

/** The transfer curve's box. */
const BOX = 200;
const FLOOR = -60;

/** ⛔ **The transfer curve**: in across, out up; unity dotted, the knee shaded, the sound a dot. */
function TransferPlot({ view, label }: { readonly view: CompressorView; readonly label: string }) {
  const inks = usePlotInks();
  const top = Math.max(0, ...view.transfer.map((point) => point.outputDb));
  const x = (db: number) => ((Math.min(0, Math.max(FLOOR, db)) - FLOOR) / -FLOOR) * BOX;
  const y = (db: number) => yAt(db, top, FLOOR, BOX);
  const readings = view.readings;
  const path = view.transfer
    .map(
      (point, at) =>
        `${at === 0 ? 'M' : 'L'}${x(point.inputDb).toFixed(1)} ${y(point.outputDb).toFixed(1)}`,
    )
    .join(' ');
  // ⛔ TASK-679I: the light under the curve, to the plot's foot.
  const first = view.transfer[0];
  const last = view.transfer[view.transfer.length - 1];
  const area =
    first === undefined || last === undefined || view.transfer.length < 2
      ? ''
      : `${path} L${x(last.inputDb).toFixed(1)} ${String(BOX)} L${x(first.inputDb).toFixed(1)} ${String(BOX)} Z`;
  // ⚠ The sound now: the level the detector heard, on the curve the audio is on.
  const near =
    readings === null
      ? null
      : view.transfer.reduce<{ inputDb: number; outputDb: number } | null>(
          (best, point) =>
            best === null ||
            Math.abs(point.inputDb - readings.detectorDb) <
              Math.abs(best.inputDb - readings.detectorDb)
              ? point
              : best,
          null,
        );
  return (
    <svg
      className="wavelyne-flag-plot"
      viewBox={`0 0 ${String(BOX)} ${String(BOX)}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
      data-testid="compressor-transfer"
    >
      <PlotInks inks={inks} top={0} foot={BOX} />
      {[-12, -24, -36, -48].map((db) => (
        <g key={db}>
          <line className="wavelyne-flag-grid" x1={x(db)} x2={x(db)} y1={0} y2={BOX} />
          <line className="wavelyne-flag-grid" x1={0} x2={BOX} y1={y(db)} y2={y(db)} />
        </g>
      ))}
      <line className="wavelyne-flag-unity" x1={x(FLOOR)} y1={y(FLOOR)} x2={x(0)} y2={y(0)} />
      {readings !== null && (
        <>
          <rect
            className="wavelyne-flag-knee"
            data-testid="compressor-transfer-knee"
            x={x(readings.thresholdDb - readings.kneeDb / 2)}
            width={Math.max(
              1,
              x(readings.thresholdDb + readings.kneeDb / 2) -
                x(readings.thresholdDb - readings.kneeDb / 2),
            )}
            y={0}
            height={BOX}
          />
          <line
            className="wavelyne-flag-threshold"
            data-testid="compressor-transfer-threshold"
            x1={x(readings.thresholdDb)}
            x2={x(readings.thresholdDb)}
            y1={0}
            y2={BOX}
          />
        </>
      )}
      <path
        className="wavelyne-look-band-fill"
        fill={`url(#${inks}-body)`}
        d={area}
        data-testid="compressor-transfer-fill"
      />
      <path className="wavelyne-flag-curve" d={path} data-testid="compressor-transfer-curve" />
      {near !== null && readings !== null && readings.detectorDb > FLOOR && (
        <circle
          className="wavelyne-flag-dot"
          cx={x(readings.detectorDb)}
          cy={y(near.outputDb)}
          r={5}
          data-testid="compressor-dot"
        />
      )}
    </svg>
  );
}

/** The ratio as the strip shows it: `4.0:1`, or `∞:1`. */
function ratioText(ratio: number | undefined): string {
  if (ratio === undefined || !Number.isFinite(ratio)) return '—';
  if (ratio >= INFINITE_RATIO) return '∞:1';
  return `${ratio.toFixed(ratio < 10 ? 1 : 0)}:1`;
}

/** ⛔ The side-chain EQ's curve over the key it hears — on the drawn axis. */
function KeyPlot({ view, label }: { readonly view: CompressorView; readonly label: string }) {
  const WIDTH = 480;
  const HEIGHT = 72;
  const curve = (db: number) => yAt(db, 24, -24, HEIGHT);
  const level = (db: number) => yAt(db, 0, -96, HEIGHT);
  const key = view.spectra?.keyDb ?? null;
  const inks = usePlotInks();
  const zero = curve(0);
  return (
    <svg
      className="wavelyne-flag-plot"
      data-size="short"
      viewBox={`0 0 ${String(WIDTH)} ${String(HEIGHT)}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
      data-testid="compressor-key-plot"
    >
      <SwingInk inks={inks} top={0} zero={zero} foot={HEIGHT} />
      <line
        className="wavelyne-flag-grid"
        data-zero="true"
        x1={0}
        x2={WIDTH}
        y1={curve(0)}
        y2={curve(0)}
      />
      {key !== null && (
        <>
          <path
            className="wavelyne-flag-spectrum-in"
            d={smoothArea(key, WIDTH, level, HEIGHT)}
            data-testid="compressor-key-field"
          />
          <path
            className="wavelyne-flag-spectrum-key"
            d={smoothLine(key, WIDTH, level)}
            data-testid="compressor-key-spectrum"
          />
        </>
      )}
      {/* ⛔ What the side chain's EQ changes, lit from the line of no change. */}
      <path
        className="wavelyne-look-band-fill"
        fill={`url(#${inks}-swing)`}
        d={`${linePath(view.keyCurveDb, WIDTH, curve)} L${String(WIDTH)} ${zero.toFixed(1)} L0 ${zero.toFixed(1)} Z`}
        data-testid="compressor-key-fill"
      />
      <path
        className="wavelyne-flag-curve"
        d={linePath(view.keyCurveDb, WIDTH, curve)}
        data-testid="compressor-key-curve"
      />
    </svg>
  );
}

type CompressorTab = 'shape' | 'sidechain' | 'stereo' | 'colour';

/** ⛔⛔ **Wavelyne Compressor's face.** */
export function CompressorFace({ device, params, onParam }: FlagshipFaceProps) {
  const { t } = useTranslation();
  const controls = useControls(params, onParam, 'compressor', COMPRESSOR_GLYPHS);
  const live = useLiveFace(device, 0);
  const reduced = useReducedMotion();
  const values = params.map((param) => param.value);
  const view = usePolled<CompressorView>('compressor_view', { device, values });
  const [tab, setTab] = useState<CompressorTab>('shape');
  const [keyBand, setKeyBand] = useState('1');
  const readings = view?.readings ?? null;
  const reduction = live?.latest?.reductionDb ?? null;
  const panelId = `compressor-detail-${device}`;
  const band = Number(keyBand);

  return (
    <div className="wavelyne-flag-face" data-testid="face-compressor">
      <FaceFull live={live} />
      <div className="wavelyne-flag-head">{controls.drawAll(['style', 'cell', 'voicing'])}</div>
      {(view !== null || live !== undefined) && (
        <div className="wavelyne-flag-screen">
          {view !== null && view.transfer.length > 0 && (
            <div className="wavelyne-flag-window" data-size="narrow">
              <TransferPlot view={view} label={t('flagship.compressor.transfer')} />
            </div>
          )}
          {live !== undefined && !reduced && live.history.length > 0 && (
            <div className="wavelyne-flag-window">
              <HistoryTrace
                live={live}
                look="levels"
                threshold={readings?.thresholdDb ?? null}
                label={t('flagship.compressor.history')}
                testId="compressor-history"
              />
            </div>
          )}
        </div>
      )}
      <div className="wavelyne-flag-row">
        <Display
          label={t('flagship.compressor.readouts')}
          testId="compressor-readouts"
          readouts={[
            {
              label: t('flagship.reduction'),
              value: reductionText(reduction),
              testId: 'compressor-reduction',
            },
            {
              label: t('flagship.detector'),
              value: readings === null ? '—' : dbText(readings.detectorDb),
              testId: 'compressor-detector',
            },
            {
              label: t('flagship.thresholdNow'),
              value: readings === null ? '—' : dbText(readings.thresholdDb),
              testId: 'compressor-threshold-now',
            },
            {
              label: t('flagship.ratioNow'),
              value: ratioText(readings?.ratio),
              testId: 'compressor-ratio-now',
            },
            {
              label: t('flagship.makeupNow'),
              value: readings === null ? '—' : dbText(readings.makeupDb),
              testId: 'compressor-makeup-now',
            },
            {
              label: t('flagship.keyLevel'),
              value: readings === null ? '—' : dbText(readings.keyDb),
              testId: 'compressor-key-level',
            },
          ]}
        />
        {readings !== null && (
          <LedWord state={readings.clipping ? 'warn' : 'off'} testId="compressor-clip">
            {t('flagship.compressor.guarding')}
          </LedWord>
        )}
      </div>
      <div
        className="wavelyne-flag-row wavelyne-flag-main"
        role="group"
        aria-label={t('flagship.main')}
        data-testid="compressor-main"
      >
        {controls.drawAll(['threshold', 'ratio', 'attack', 'release', 'knee', 'makeup', 'mix'], {
          size: MAIN_KNOB,
        })}
      </div>
      <div className="wavelyne-flag-row">
        {controls.drawAll(['auto_threshold', 'auto_release', 'auto_makeup', 'limit', 'clip_guard'])}
      </div>
      <Tabs
        label={t('flagship.detail')}
        value={tab}
        onChange={setTab}
        testId="compressor-tabs"
        tabs={[
          { value: 'shape', label: t('flagship.compressor.shape'), panelId },
          { value: 'sidechain', label: t('flagship.sidechain'), panelId },
          { value: 'stereo', label: t('flagship.stereo'), panelId },
          { value: 'colour', label: t('flagship.colour'), panelId },
        ]}
      />
      <div
        id={panelId}
        role="tabpanel"
        className="wavelyne-flag-panel"
        data-testid="compressor-detail"
      >
        {tab === 'shape' && (
          <div className="wavelyne-flag-row">
            {controls.drawAll([
              'range',
              'hold',
              'lookahead',
              'lookahead_max',
              'topology',
              'sense',
              'input',
              'output',
              'dry',
              'exaggerate',
              'expander_threshold',
              'upward_expansion',
            ])}
          </div>
        )}
        {tab === 'sidechain' && (
          <>
            <div className="wavelyne-flag-row">
              {controls.drawAll([
                'trigger',
                'sidechain_hpf',
                'sidechain_gain',
                'audition',
                'pulse_rate',
                'pulse_feel',
                'pulse_length',
              ])}
            </div>
            {view !== null && (
              <div className="wavelyne-flag-window" data-size="wide">
                <KeyPlot view={view} label={t('flagship.compressor.keyEq')} />
              </div>
            )}
            <div className="wavelyne-flag-row">
              <Segmented
                label={t('flagship.compressor.keyBand')}
                showLabel
                testId="compressor-key-band"
                value={keyBand}
                options={['1', '2', '3', '4', '5', '6'].map((n) => ({ value: n, label: n }))}
                onChange={setKeyBand}
              />
              {controls.drawAll(
                ['key_shape', 'key_freq', 'key_gain', 'key_q', 'key_place'].map(
                  (field) => `${field}${String(band)}`,
                ),
              )}
            </div>
          </>
        )}
        {tab === 'stereo' && (
          <div className="wavelyne-flag-row">
            {controls.drawAll(['channel_mode', 'stereo_link', 'link_filter', 'makeup_balance'])}
          </div>
        )}
        {tab === 'colour' && (
          <div className="wavelyne-flag-row">
            {controls.drawAll([
              'character',
              'drive',
              'character_position',
              'circuit_noise',
              'oversampling',
            ])}
          </div>
        )}
      </div>
    </div>
  );
}

/** The glyph of each of the Bus Compressor's switches. */
const BUS_GLYPHS: Readonly<Record<string, GlyphName>> = {
  analogue: 'contrast',
  low_colour: 'colour',
  high_colour: 'colour',
  delta: 'compare',
};

/** The meter's reach, dB. */
const METER_REACH = 20;

/**
 * ⛔ **The Bus Compressor's meter**: the reduction now on an arc of its own, 0 to −20 dB, its
 * scale marked — a reading drawn flat, nothing turning in 3D. ⚠ Nothing until the engine answers.
 */
function ReductionMeter({ db, label }: { readonly db: number; readonly label: string }) {
  const W = 200;
  const H = 120;
  const cx = W / 2;
  const cy = H - 12;
  const r = 88;
  // ⚠ 0 dB at the arc's start (its left), the reach at its end, through the top.
  const point = (amount: number, radius: number) => {
    const share = Math.min(1, Math.max(0, amount / METER_REACH));
    const angle = Math.PI - share * Math.PI;
    return [cx + radius * Math.cos(angle), cy - radius * Math.sin(angle)] as const;
  };
  const [ex, ey] = point(Math.abs(db), r - 6);
  const [sx, sy] = point(0, r);
  const [tx, ty] = point(METER_REACH, r);
  return (
    <svg
      className="wavelyne-flag-plot"
      viewBox={`0 0 ${String(W)} ${String(H)}`}
      role="img"
      aria-label={label}
      data-testid="bus-compressor-meter"
    >
      <path
        className="wavelyne-flag-scale"
        d={`M${sx.toFixed(1)} ${sy.toFixed(1)} A${String(r)} ${String(r)} 0 0 1 ${tx.toFixed(1)} ${ty.toFixed(1)}`}
      />
      {[0, 2, 4, 6, 10, 14, 20].map((mark) => {
        const [ax, ay] = point(mark, r);
        const [bx, by] = point(mark, r + 8);
        const [lx, ly] = point(mark, r - 16);
        return (
          <g key={mark}>
            <line className="wavelyne-flag-scale" x1={ax} y1={ay} x2={bx} y2={by} />
            <text className="wavelyne-flag-scale-text" x={lx} y={ly} textAnchor="middle">
              {mark}
            </text>
          </g>
        );
      })}
      <line
        className="wavelyne-flag-needle"
        x1={cx}
        y1={cy}
        x2={ex}
        y2={ey}
        data-testid="bus-compressor-needle"
      />
    </svg>
  );
}

type BusTab = 'mastering' | 'sidechain' | 'output';

/** ⛔⛔ **Wavelyne Bus Compressor's face.** */
export function BusCompressorFace({ device, params, onParam }: FlagshipFaceProps) {
  const { t } = useTranslation();
  const controls = useControls(params, onParam, 'bus-compressor', BUS_GLYPHS);
  const live = useLiveFace(device, 0);
  const reduced = useReducedMotion();
  const readings = usePolled<BusCompressorReadings>('bus_compressor_view', { device });
  const [tab, setTab] = useState<BusTab>('mastering');
  const reduction = live?.latest?.reductionDb ?? null;
  const mastering = controls.value('mode') >= 0.5;
  const panelId = `bus-compressor-detail-${device}`;
  const threshold = controls.get('threshold')?.param.value ?? null;

  return (
    <div className="wavelyne-flag-face" data-testid="face-bus_compressor">
      <FaceFull live={live} />
      <div className="wavelyne-flag-head">{controls.drawAll(['mode', 'topology'])}</div>
      {(reduction !== null || live !== undefined) && (
        <div className="wavelyne-flag-screen">
          {reduction !== null && (
            <div className="wavelyne-flag-window" data-size="narrow">
              <ReductionMeter db={reduction} label={t('flagship.reductionMeter')} />
            </div>
          )}
          {live !== undefined && !reduced && live.history.length > 0 && (
            <div className="wavelyne-flag-window">
              <HistoryTrace
                live={live}
                look="levels"
                threshold={threshold}
                label={t('flagship.compressor.history')}
                testId="bus-compressor-history"
              />
            </div>
          )}
        </div>
      )}
      <Display
        label={t('flagship.compressor.readouts')}
        testId="bus-compressor-readouts"
        readouts={[
          {
            label: t('flagship.reduction'),
            value: reductionText(reduction),
            testId: 'bus-compressor-reduction',
          },
          {
            label: t('flagship.releaseNow'),
            value: readings === null ? '—' : `${(readings.releaseS * 1_000).toFixed(0)} ms`,
            testId: 'bus-compressor-release-now',
          },
          {
            label: t('flagship.ratioNow'),
            value: ratioText(readings?.ratio),
            testId: 'bus-compressor-ratio-now',
          },
          {
            label: t('flagship.bus.programme'),
            value:
              readings === null
                ? '—'
                : readings.programme >= 0.5
                  ? t('flagship.bus.dense', { percent: Math.round(readings.programme * 100) })
                  : t('flagship.bus.transient', {
                      percent: Math.round((1 - readings.programme) * 100),
                    }),
            testId: 'bus-compressor-programme',
          },
          ...(mastering
            ? [
                {
                  label: t('flagship.bus.peakPath'),
                  value: readings === null ? '—' : dbText(readings.peakGainDb),
                  testId: 'bus-compressor-peak',
                },
                {
                  label: t('flagship.bus.rmsPath'),
                  value: readings === null ? '—' : dbText(readings.rmsGainDb),
                  testId: 'bus-compressor-rms',
                },
              ]
            : []),
          ...(controls.value('fade') >= 0.5
            ? [
                {
                  label: t('flagship.bus.fade'),
                  value: readings === null ? '—' : dbText(readings.fadeDb),
                  testId: 'bus-compressor-fade-now',
                },
              ]
            : []),
        ]}
      />
      <div
        className="wavelyne-flag-row wavelyne-flag-main"
        role="group"
        aria-label={t('flagship.main')}
        data-testid="bus-compressor-main"
      >
        {controls.drawAll(['threshold', 'ratio', 'attack', 'release', 'makeup', 'mix'], {
          size: MAIN_KNOB,
        })}
      </div>
      <Tabs
        label={t('flagship.detail')}
        value={tab}
        onChange={setTab}
        testId="bus-compressor-tabs"
        tabs={[
          { value: 'mastering', label: t('flagship.bus.mastering'), panelId },
          { value: 'sidechain', label: t('flagship.sidechain'), panelId },
          { value: 'output', label: t('flagship.output'), panelId },
        ]}
      />
      <div
        id={panelId}
        role="tabpanel"
        className="wavelyne-flag-panel"
        data-testid="bus-compressor-detail"
      >
        {tab === 'mastering' && (
          <>
            {!mastering && (
              <p className="wavelyne-flag-note" data-testid="bus-compressor-mastering-off">
                {t('flagship.bus.masteringOff')}
              </p>
            )}
            <div className="wavelyne-flag-row">
              {controls.drawAll([
                'mastering_ratio',
                'peak_offset',
                'peak_release',
                'rms_release',
                'depth_timing',
                'ratio_shape',
                'ratio_shape_amount',
              ])}
            </div>
          </>
        )}
        {tab === 'sidechain' && (
          <div className="wavelyne-flag-row">
            {controls.drawAll([
              'trigger',
              'sidechain_hpf',
              'sidechain_slope',
              'knee',
              'range',
              'stereo_sensitivity',
              'target',
            ])}
          </div>
        )}
        {tab === 'output' && (
          <div className="wavelyne-flag-row">
            {controls.drawAll([
              'output',
              'analogue',
              'low_colour',
              'high_colour',
              'delta',
              'fade',
              'fade_time',
            ])}
          </div>
        )}
      </div>
    </div>
  );
}
