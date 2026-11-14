/**
 * ⛔⛔ **A FACE'S LIVE FIGURES, EACH A BAR AND ITS NUMBER** — TASK-654. Three readouts in a display
 * window (MASTER.md's display strip: a recessed window, an engraved label, the figure in tabular
 * mono digits):
 *
 * - [[LevelMeter]]: a level in dBFS (in, out, how hard a stage is hit), from a floor to the top;
 * - [[BipolarMeter]]: a modulation source's value, −1 to 1, from the middle;
 * - [[SweepMeter]]: where a sweep is now, in hertz, on the one log frequency axis (20 Hz–20 kHz).
 *
 * ⛔ **A measurement, or nothing**: each takes the device's own reading, and with none (`null`)
 * draws an empty bar and a dash — never a resting value that looks live. ⚠ A bar is never the only
 * signal: the number is beside it always (colour or length alone is not a reading). Each is a
 * real `role="meter"`, its value said in words.
 *
 * ⚠ Generic: any face with a level, a modulation or a sweep to show can use them.
 */

import type { ReactNode } from 'react';

import { xOfHz } from '../liveReadings';

/** ⚠ A level this low reads as silence. */
const SILENT_DB = -119;

/** A level as a readout shows it. */
export function dbText(db: number | null): string {
  if (db === null) return '—';
  if (db <= SILENT_DB) return '−∞ dB';
  return `${db.toFixed(1)} dB`;
}

/** Hertz as a readout shows it. */
export function hzText(hz: number | null): string {
  if (hz === null) return '—';
  if (hz >= 1000) return `${(hz / 1000).toFixed(2)} kHz`;
  return `${hz.toFixed(0)} Hz`;
}

/** A share of the bar, `0 ..= 1`. */
function share(value: number, low: number, high: number): number {
  return Math.min(1, Math.max(0, (value - low) / (high - low)));
}

/** The window every figure sits in: its label, its bar and its number. */
function Window({
  label,
  text,
  testId,
  children,
  now,
  min,
  max,
  axis,
}: {
  readonly label: string;
  readonly text: string;
  readonly testId: string;
  readonly children: ReactNode;
  /** ⚠ A frequency axis runs low to high left to right in every language, as the roll's time does. */
  readonly axis?: 'frequency';
  readonly now: number | null;
  readonly min: number;
  readonly max: number;
}) {
  return (
    <div
      className="wavelyne-fp-meter"
      role="meter"
      aria-label={label}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={now === null ? undefined : Math.min(max, Math.max(min, now))}
      aria-valuetext={text}
      data-testid={testId}
      data-live={now !== null}
    >
      <span className="wavelyne-fp-meter-label" aria-hidden="true">
        {label}
      </span>
      <span className="wavelyne-fp-meter-track" aria-hidden="true" data-axis={axis}>
        {children}
      </span>
      <span className="wavelyne-fp-meter-value" aria-hidden="true" data-testid={`${testId}-value`}>
        {text}
      </span>
    </div>
  );
}

/** ⛔ A level, dBFS, from `floor` to `top`; an optional mark (a threshold, a knee). */
export function LevelMeter({
  label,
  db,
  testId,
  floor = -60,
  top = 0,
  mark,
}: {
  readonly label: string;
  readonly db: number | null;
  readonly testId: string;
  readonly floor?: number;
  readonly top?: number;
  /** A level drawn as a tick across the bar, dBFS. */
  readonly mark?: number | undefined;
}) {
  return (
    <Window label={label} text={dbText(db)} testId={testId} now={db} min={floor} max={top}>
      {db !== null && (
        <span
          className="wavelyne-fp-meter-fill"
          data-testid={`${testId}-fill`}
          style={{ inlineSize: `${(share(db, floor, top) * 100).toFixed(1)}%` }}
        />
      )}
      {mark !== undefined && (
        <span
          className="wavelyne-fp-meter-mark"
          style={{ insetInlineStart: `${(share(mark, floor, top) * 100).toFixed(1)}%` }}
        />
      )}
    </Window>
  );
}

/** ⛔ A value from −`span` to `span` (−1 to 1 by default), drawn from the middle. */
export function BipolarMeter({
  label,
  value,
  testId,
  span = 1,
  format,
}: {
  readonly label: string;
  readonly value: number | null;
  readonly testId: string;
  readonly span?: number;
  /** How the number reads — a signed figure with two decimals by default. */
  readonly format?: (value: number) => string;
}) {
  const held = value === null ? null : Math.min(span, Math.max(-span, value));
  const text =
    value === null
      ? '—'
      : (format?.(value) ?? `${value >= 0 ? '+' : ''}${value.toFixed(2)}`);
  const part = held === null ? 0 : held / span;
  return (
    <Window label={label} text={text} testId={testId} now={held} min={-span} max={span}>
      <span className="wavelyne-fp-meter-centre" />
      {held !== null && (
        <span
          className="wavelyne-fp-meter-fill"
          data-testid={`${testId}-fill`}
          style={{
            insetInlineStart: `${(50 + Math.min(0, part) * 50).toFixed(1)}%`,
            inlineSize: `${(Math.abs(part) * 50).toFixed(1)}%`,
          }}
        />
      )}
    </Window>
  );
}

/** ⛔ Where a sweep is now, on the shared log axis, 20 Hz–20 kHz. */
export function SweepMeter({
  label,
  hz,
  testId,
}: {
  readonly label: string;
  readonly hz: number | null;
  readonly testId: string;
}) {
  return (
    <Window
      label={label}
      text={hzText(hz)}
      testId={testId}
      now={hz}
      min={20}
      max={20_000}
      axis="frequency"
    >
      {hz !== null && (
        <span
          className="wavelyne-fp-meter-needle"
          data-testid={`${testId}-needle`}
          style={{ left: `${(xOfHz(hz, 1) * 100).toFixed(1)}%` }}
        />
      )}
    </Window>
  );
}

/** ⛔ A face's live strip: its figures side by side in one group, said once for all of them. */
export function LiveStrip({
  label,
  testId,
  children,
}: {
  readonly label: string;
  readonly testId: string;
  readonly children: ReactNode;
}) {
  return (
    <div className="wavelyne-fp-live" role="group" aria-label={label} data-testid={testId}>
      {children}
    </div>
  );
}
