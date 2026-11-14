/**
 * ⛔⛔ **THE PARTS A DEVICE'S OWN FACE IS BUILT FROM** — TASK-635 (Phase M12's faces), in THE
 * LAYOUT PASS's look (`design-system/freally-wavelyne/MASTER.md`, direction C, Hardware Modern).
 * Generic: no device is named here, so any face can draw with them.
 *
 * - [[FaceControl]]: one of a device's controls drawn as what it is (rule 2) — the fleet knob for
 *   a continuous one (its name engraved over it, its size the face's to choose), an icon toggle
 *   for on and off, a segmented switch for two to five short choices, a dropdown for more, a
 *   number field where a typed value matters. Every one turns its control through the one door
 *   the panel's knobs use (`onParam`).
 * - [[LevelMeter]]: a detector's level against its threshold (and the level it closes at).
 * - [[BandMap]]: a band-split device's bands on the one frequency axis, the live spectrum under
 *   them and each band's live gain change drawn from a 0 dB line — down for a cut, up for a lift.
 *
 * ⛔ **Every picture is a measurement** (§ 3.5): a reading the engine has not sent is drawn as
 * nothing, never as a resting value. A band's edges and a threshold are CONTROLS, drawn as
 * controls — dashed, in the warning ink — never mistaken for a reading.
 */

import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../bindings/PanelParam';
import type { GlyphName } from '../glyphs/geometry';
import { Dropdown } from '../kit/Dropdown';
import { IconToggle } from '../kit/IconButton';
import { NumberField } from '../kit/NumberField';
import { Segmented } from '../kit/Segmented';

import { dbText } from './faceReadings';
import { SpectrumUnder } from './LiveFace';
import { xOfHz, type Spectrum } from './liveReadings';
import { ParamKnob } from './ParamKnob';

import './faceParts.css';

/** ⚠ A choice of this many or fewer, each this short, is a segmented switch; more a dropdown. */
const SEGMENTS = 5;
const SHORT = 10;

/** A knob's cap: a face's main controls large, its detail at the knob's own size. */
export type KnobSize = 'lg' | 'md';
const KNOB_PX: Readonly<Record<KnobSize, number>> = { lg: 60, md: 44 };

/** How one control is drawn in one place. */
export interface ControlOptions {
  /** ⚠ A shorter name here than the control's own (a band's *Threshold*, not *Band 1 Threshold*). */
  readonly label?: string | undefined;
  /** A knob's size. */
  readonly size?: KnobSize | undefined;
  /** An on/off toggle's glyph, from the app's one family. */
  readonly glyph?: GlyphName | undefined;
  /**
   * ⚠ Drawn otherwise than its kind says: a short count (*Bands*, 1–6) as a choice of its
   * numbers, or a number to type (`number`).
   */
  readonly as?: 'segmented' | 'dropdown' | 'number' | undefined;
}

/** ⛔ The choices a whole-numbered control offers, `min` to `max` — a count drawn as a choice. */
function wholeSteps(param: PanelParam): { value: string; label: string }[] {
  const low = Math.ceil(param.min);
  const high = Math.floor(param.max);
  return Array.from({ length: Math.max(0, high - low + 1) }, (_, at) => ({
    value: String(low + at),
    label: String(low + at),
  }));
}

/**
 * ⛔⛔ **ONE CONTROL, DRAWN AS WHAT IT IS** (MASTER.md rule 2) and turned through `onParam`, in
 * the control's own units.
 */
export function FaceControl({
  param,
  index,
  onParam,
  testId,
  options = {},
}: {
  readonly param: PanelParam;
  readonly index: number;
  readonly onParam: (index: number, value: number) => void;
  readonly testId: string;
  readonly options?: ControlOptions | undefined;
}) {
  const { t } = useTranslation();
  const label = options.label ?? t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
  const toggle = param.choices.length === 2 && param.choices[0] === 'Off';

  if (toggle && options.as === undefined) {
    return (
      <span className="wavelyne-faceparts-field" data-kind="toggle">
        <span className="wavelyne-kit-eng wavelyne-faceparts-name" aria-hidden="true">
          {label}
        </span>
        <IconToggle
          glyph={options.glyph ?? 'confirm'}
          label={label}
          testId={testId}
          on={param.value >= 1}
          onChange={(on) => onParam(index, on ? 1 : 0)}
        />
      </span>
    );
  }

  if (options.as === 'number') {
    const step = 10 ** -Math.max(0, param.decimals);
    return (
      <span className="wavelyne-faceparts-field" data-kind="number">
        <NumberField
          label={label}
          value={param.value}
          min={param.min}
          max={param.max}
          step={step}
          unit={param.unit === '' ? undefined : param.unit}
          onCommit={(value) => onParam(index, value)}
          width="6em"
          testId={testId}
        />
      </span>
    );
  }

  const choices =
    param.choices.length > 0
      ? param.choices.map((choice, at) => ({ value: String(at), label: choice }))
      : options.as === undefined
        ? null
        : wholeSteps(param);
  if (choices !== null) {
    const value = String(Math.round(param.value));
    const segmented =
      options.as === 'segmented' ||
      (options.as === undefined &&
        choices.length <= SEGMENTS &&
        choices.every((choice) => choice.label.length <= SHORT));
    if (segmented) {
      return (
        <span className="wavelyne-faceparts-field" data-kind="segmented">
          <Segmented
            label={label}
            showLabel
            tip={label}
            testId={testId}
            value={value}
            options={choices}
            onChange={(next) => onParam(index, Number(next))}
          />
        </span>
      );
    }
    return (
      <span className="wavelyne-faceparts-field" data-kind="dropdown">
        <Dropdown
          label={label}
          testId={testId}
          value={value}
          options={choices}
          onChange={(next) => onParam(index, Number(next))}
        />
      </span>
    );
  }

  const size = options.size ?? 'md';
  return (
    <span className="wavelyne-faceparts-knob" data-size={size}>
      <span className="wavelyne-kit-eng wavelyne-faceparts-name" aria-hidden="true">
        {label}
      </span>
      <ParamKnob
        param={param}
        label={label}
        size={KNOB_PX[size]}
        onChange={(value) => onParam(index, value)}
        testId={testId}
      />
    </span>
  );
}

/**
 * ⛔⛔ **A DETECTOR'S LEVEL AGAINST ITS THRESHOLD** — the level the device measured, as a bar in a
 * display window from `floorDb` to 0 dBFS; the threshold it opens at (a CONTROL, dashed) and the
 * one it closes at (dotted), and the level as a number. ⚠ Nothing at all until a level arrives.
 */
export function LevelMeter({
  levelDb,
  thresholdDb,
  closeDb,
  floorDb = -80,
  label,
  testId,
}: {
  readonly levelDb: number | null;
  readonly thresholdDb: number | null;
  /** Where a gate with hysteresis closes again, or nothing. */
  readonly closeDb?: number | null | undefined;
  readonly floorDb?: number;
  /** What the meter shows, said once. */
  readonly label: string;
  readonly testId: string;
}) {
  const text = levelDb === null ? null : dbText(levelDb);
  if (levelDb === null || text === null) return null;
  const at = (db: number) =>
    `${((Math.min(0, Math.max(floorDb, db)) - floorDb) / -floorDb) * 100}%`;
  return (
    <div className="wavelyne-faceparts-meter" data-testid={testId}>
      <div className="wavelyne-faceparts-meter-window" role="img" aria-label={`${label} ${text}`}>
        <span
          className="wavelyne-faceparts-meter-fill"
          data-testid={`${testId}-fill`}
          style={{ inlineSize: at(levelDb) }}
        />
        {thresholdDb !== null && (
          <span
            className="wavelyne-faceparts-meter-mark"
            data-kind="open"
            data-testid={`${testId}-threshold`}
            style={{ insetInlineStart: at(thresholdDb) }}
          />
        )}
        {closeDb !== undefined && closeDb !== null && (
          <span
            className="wavelyne-faceparts-meter-mark"
            data-kind="close"
            data-testid={`${testId}-close`}
            style={{ insetInlineStart: at(closeDb) }}
          />
        )}
      </div>
      <span className="wavelyne-faceparts-readout" data-testid={`${testId}-readout`}>
        {text}
      </span>
    </div>
  );
}

/** One band of a [[BandMap]]. */
export interface MapBand {
  /** Its name, said and shown. */
  readonly label: string;
  /** ⚠ A split band runs from `low` to `high`; a floating one is a bell at `centre`. */
  readonly low: number;
  readonly high: number;
  readonly floating?: boolean;
  /** ⛔ The gain it changed this block, dB (− a cut, + a lift) — `null` until measured. */
  readonly gainDb: number | null;
  /** Heard as it is, muted, soloed, passed untouched, or switched off. */
  readonly state?: 'normal' | 'mute' | 'solo' | 'bypass' | 'off';
}

/** The map's own coordinate space, and how far a band's gain reads either way of 0 dB. */
const MAP_WIDE = 320;
const MAP_TALL = 120;
const MAP_REACH_DB = 24;
/** The map's grid, and its scale's words (units are never translated, § 3.4). */
const MAP_GRID_HZ = [
  { hz: 100, text: '100 Hz' },
  { hz: 1_000, text: '1 kHz' },
  { hz: 10_000, text: '10 kHz' },
] as const;

/**
 * ⛔⛔ **A BAND-SPLIT DEVICE'S BANDS, LIVE** — each split band a column between its crossovers,
 * each floating band a bell over its own width, on the one frequency axis every box draws
 * (`xOfHz`, 20 Hz–20 kHz), with the live spectrum under them. Each band's live gain change rises
 * or falls from the 0 dB line; the chosen band is lit. A column pressed chooses its band — ⚠ the
 * pointer's shortcut: the face's own band tabs are the way the keyboard chooses.
 */
export function BandMap({
  bands,
  spectrum,
  chosen,
  onChoose,
  label,
  testId,
}: {
  readonly bands: readonly MapBand[];
  readonly spectrum: Spectrum | null;
  readonly chosen: number;
  readonly onChoose?: ((band: number) => void) | undefined;
  readonly label: string;
  readonly testId: string;
}) {
  const x = (hz: number) => xOfHz(hz, MAP_WIDE);
  const mid = MAP_TALL / 2;
  const reach = (db: number) => (Math.min(MAP_REACH_DB, Math.abs(db)) / MAP_REACH_DB) * (mid - 4);
  return (
    <figure className="wavelyne-faceparts-mapbox">
      <svg
        className="wavelyne-faceparts-map"
        viewBox={`0 0 ${String(MAP_WIDE)} ${String(MAP_TALL)}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={label}
        data-testid={testId}
      >
        {MAP_GRID_HZ.map(({ hz }) => (
          <line
            key={hz}
            className="wavelyne-faceparts-map-grid"
            x1={x(hz)}
            x2={x(hz)}
            y1={0}
            y2={MAP_TALL}
          />
        ))}
        {spectrum !== null && (
          <SpectrumUnder
            spectrum={spectrum}
            width={MAP_WIDE}
            height={MAP_TALL}
            testId={`${testId}-spectrum`}
          />
        )}
        <line
          className="wavelyne-faceparts-map-zero"
          x1={0}
          x2={MAP_WIDE}
          y1={mid}
          y2={mid}
          data-testid={`${testId}-zero`}
        />
        {bands.map((band, at) => {
          const from = x(band.low);
          const to = Math.max(from + 2, x(band.high));
          const gain = band.gainDb;
          const measured = gain !== null && Number.isFinite(gain);
          const height = measured ? reach(gain) : 0;
          return (
            <g
              key={band.label}
              className="wavelyne-faceparts-map-band"
              data-band={at}
              data-chosen={at === chosen}
              data-state={band.state ?? 'normal'}
              data-floating={band.floating === true}
              data-pressable={onChoose !== undefined}
              data-testid={`${testId}-band-${String(at)}`}
              onClick={onChoose === undefined ? undefined : () => onChoose(at)}
            >
              {band.floating === true ? (
                <path
                  className="wavelyne-faceparts-map-area"
                  d={`M${from.toFixed(1)} ${String(MAP_TALL)} Q${((from + to) / 2).toFixed(1)} 4 ${to.toFixed(1)} ${String(MAP_TALL)} Z`}
                />
              ) : (
                <rect
                  className="wavelyne-faceparts-map-area"
                  x={from}
                  y={0}
                  width={to - from}
                  height={MAP_TALL}
                />
              )}
              {measured && height > 0.25 && (
                <rect
                  className="wavelyne-faceparts-map-gain"
                  data-way={gain < 0 ? 'cut' : 'lift'}
                  data-testid={`${testId}-gain-${String(at)}`}
                  x={from + (to - from) * 0.25}
                  y={gain < 0 ? mid : mid - height}
                  width={(to - from) * 0.5}
                  height={height}
                />
              )}
            </g>
          );
        })}
        {bands
          .filter((band) => band.floating !== true)
          .slice(1)
          .map((band) => (
            <line
              key={`edge-${band.label}`}
              className="wavelyne-faceparts-map-edge"
              data-testid={`${testId}-crossover`}
              x1={x(band.low)}
              x2={x(band.low)}
              y1={0}
              y2={MAP_TALL}
            />
          ))}
      </svg>
      {/* ⚠ The scale is real text, never painted into the drawing: read, and sized with the type. */}
      <div className="wavelyne-faceparts-map-scale" aria-hidden="true">
        {MAP_GRID_HZ.map(({ hz, text }) => (
          <span key={hz} style={{ insetInlineStart: `${((x(hz) / MAP_WIDE) * 100).toFixed(2)}%` }}>
            {text}
          </span>
        ))}
      </div>
    </figure>
  );
}
