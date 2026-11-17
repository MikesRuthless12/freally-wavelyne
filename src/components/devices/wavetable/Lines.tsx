/**
 * ⛔⛔ **THE SYNTH'S SHAPES** — TASK-674: an envelope as the engine's envelope runs it, an LFO's
 * cycle as the engine reads it, a filter's curve from its model's own response
 * (`wavetable_curves`, `wavelyne_wavetable::face`) — and on each, where the newest voice is now
 * (`wavetable_live`), while one sounds.
 *
 * ⛔ Nothing is drawn until its line has arrived; a filter type whose response is no fixed line
 * says so in words. The live mark is a level (an envelope's, an LFO's) or a cutoff — measured,
 * never a moving stand-in: with no voice sounding it is not drawn.
 */

import { useTranslation } from 'react-i18next';

import type { EnvelopeLine } from '../../../bindings/EnvelopeLine';
import type { FilterLine } from '../../../bindings/FilterLine';
import { usePlotInks } from '../look/parts';
import { PlotInks } from '../look/Pictures';
import { SwingInk } from '../look/ShapePictures';

/** The pictures' own units. */
export const LINE_WIDTH = 240;
export const LINE_HEIGHT = 72;
/** A filter curve's floor and ceiling, dB. */
const FLOOR_DB = -48;
const CEILING_DB = 24;

/** A line through `values` (each `0 ..= 1` of the height, from the top) across the width. */
function pathOf(values: readonly number[], width = LINE_WIDTH): string {
  if (values.length < 2) return '';
  return `M${values
    .map((value, index) => {
      const x = (index / (values.length - 1)) * width;
      return `${x.toFixed(1)},${(Math.max(0, Math.min(1, value)) * LINE_HEIGHT).toFixed(1)}`;
    })
    .join(' L')}`;
}

/** ⛔ An envelope's line, the key's release marked, and the voice's level now. */
export function EnvelopeView({
  line,
  level,
  label,
  testId,
}: {
  readonly line: EnvelopeLine | undefined;
  /** ⛔ The newest voice's level of it, or `undefined`. */
  readonly level: number | null | undefined;
  readonly label: string;
  readonly testId: string;
}) {
  // ⛔ TASK-679I: the display's inks (named before anything returns: a hook runs every time).
  const inks = usePlotInks();
  if (line === undefined || line.points.length < 2) return null;
  const release = line.release * LINE_WIDTH;
  const drawn = pathOf(line.points.map((v) => 1 - v));
  return (
    <svg
      className="wavelyne-wt-line"
      viewBox={`0 0 ${String(LINE_WIDTH)} ${String(LINE_HEIGHT)}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
      data-testid={testId}
    >
      <PlotInks inks={inks} top={0} foot={LINE_HEIGHT} />
      <line
        className="wavelyne-wt-line-mark"
        data-kind="release"
        x1={release}
        x2={release}
        y1={0}
        y2={LINE_HEIGHT}
      />
      <path
        className="wavelyne-look-band-fill"
        fill={`url(#${inks}-body)`}
        d={`${drawn} L${String(LINE_WIDTH)},${String(LINE_HEIGHT)} L0,${String(LINE_HEIGHT)} Z`}
        data-testid={`${testId}-fill`}
      />
      <path className="wavelyne-wt-line-path" d={drawn} />
      {level !== null && level !== undefined && (
        <line
          className="wavelyne-wt-line-level"
          data-testid={`${testId}-level`}
          x1={0}
          x2={LINE_WIDTH}
          y1={(1 - Math.max(0, Math.min(1, level))) * LINE_HEIGHT}
          y2={(1 - Math.max(0, Math.min(1, level))) * LINE_HEIGHT}
        />
      )}
    </svg>
  );
}

/** ⛔ An LFO's cycle, its zero line, and its value now. */
export function LfoView({
  cycle,
  value,
  label,
  testId,
}: {
  readonly cycle: readonly number[] | undefined;
  /** ⛔ The newest voice's reading of it, or `undefined` (nothing reads it, or no voice). */
  readonly value: number | null | undefined;
  readonly label: string;
  readonly testId: string;
}) {
  const inks = usePlotInks();
  if (cycle === undefined || cycle.length < 2) return null;
  const toY = (v: number) => (1 - (Math.max(-1, Math.min(1, v)) + 1) / 2) * LINE_HEIGHT;
  const drawn = pathOf(cycle.map((v) => toY(v) / LINE_HEIGHT));
  const zero = LINE_HEIGHT / 2;
  return (
    <svg
      className="wavelyne-wt-line"
      viewBox={`0 0 ${String(LINE_WIDTH)} ${String(LINE_HEIGHT)}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
      data-testid={testId}
    >
      <SwingInk inks={inks} top={0} zero={zero} foot={LINE_HEIGHT} />
      <line
        className="wavelyne-wt-line-zero"
        x1={0}
        x2={LINE_WIDTH}
        y1={LINE_HEIGHT / 2}
        y2={LINE_HEIGHT / 2}
      />
      <path
        className="wavelyne-look-band-fill"
        fill={`url(#${inks}-swing)`}
        d={`${drawn} L${String(LINE_WIDTH)},${String(zero)} L0,${String(zero)} Z`}
        data-testid={`${testId}-fill`}
      />
      <path className="wavelyne-wt-line-path" d={drawn} />
      {value !== null && value !== undefined && (
        <line
          className="wavelyne-wt-line-level"
          data-testid={`${testId}-level`}
          x1={0}
          x2={LINE_WIDTH}
          y1={toY(value)}
          y2={toY(value)}
        />
      )}
    </svg>
  );
}

/** Where `hz` falls across the curve's log axis, 20 Hz–20 kHz. */
function xOfFreq(hz: number): number {
  const clamped = Math.max(20, Math.min(20_000, hz));
  return (Math.log(clamped / 20) / Math.log(1000)) * LINE_WIDTH;
}

/** A dB as its height from the top. */
function yOfDb(db: number): number {
  const share =
    (Math.max(FLOOR_DB, Math.min(CEILING_DB, db)) - CEILING_DB) / (FLOOR_DB - CEILING_DB);
  return share * LINE_HEIGHT;
}

/** ⛔ A filter's curve (its morph type's dashed beside it), and the voice's cutoff now. */
export function FilterView({
  curve,
  freqs,
  cutoff,
  label,
  testId,
}: {
  readonly curve: FilterLine | undefined;
  readonly freqs: readonly number[];
  /** ⛔ The newest voice's cutoff, Hz, or `undefined`. */
  readonly cutoff: number | null | undefined;
  readonly label: string;
  readonly testId: string;
}) {
  const { t } = useTranslation();
  const inks = usePlotInks();
  if (curve === undefined) return null;
  const line = (values: readonly number[]) =>
    `M${values
      .map((db, index) => `${xOfFreq(freqs[index] ?? 20).toFixed(1)},${yOfDb(db).toFixed(1)}`)
      .join(' L')}`;
  if (curve.main === null) {
    return (
      <p className="wavelyne-wt-note" data-testid={`${testId}-nominal`}>
        {t('wavetable.filters.nominal')}
      </p>
    );
  }
  return (
    <svg
      className="wavelyne-wt-line"
      viewBox={`0 0 ${String(LINE_WIDTH)} ${String(LINE_HEIGHT)}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
      data-testid={testId}
    >
      <PlotInks inks={inks} top={0} foot={LINE_HEIGHT} />
      <line className="wavelyne-wt-line-zero" x1={0} x2={LINE_WIDTH} y1={yOfDb(0)} y2={yOfDb(0)} />
      <path
        className="wavelyne-look-band-fill"
        fill={`url(#${inks}-soft)`}
        d={`${line(curve.main)} L${xOfFreq(freqs[curve.main.length - 1] ?? 20_000).toFixed(1)},${String(LINE_HEIGHT)} L${xOfFreq(freqs[0] ?? 20).toFixed(1)},${String(LINE_HEIGHT)} Z`}
        data-testid={`${testId}-fill`}
      />
      {curve.morph !== null && (
        <path className="wavelyne-wt-line-path" data-kind="morph" d={line(curve.morph)} />
      )}
      <path className="wavelyne-wt-line-path" d={line(curve.main)} />
      {cutoff !== null && cutoff !== undefined && (
        <line
          className="wavelyne-wt-line-mark"
          data-kind="cutoff"
          data-testid={`${testId}-cutoff`}
          x1={xOfFreq(cutoff)}
          x2={xOfFreq(cutoff)}
          y1={0}
          y2={LINE_HEIGHT}
        />
      )}
    </svg>
  );
}
