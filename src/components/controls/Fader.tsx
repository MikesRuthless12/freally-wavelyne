/**
 * The fader. The same gesture as the knob, drawn as a track and a cap.
 *
 * ⛔ **`useDragValue`, not its own drag handler.** The gesture is the product's,
 * not the control's: `Shift` is fine on both, double-click is default on both,
 * right-click types on both. Two hand-rolled handlers is how they stop agreeing.
 *
 * ⚠ **A fader's travel is fixed and its gesture is relative.** The cap moves
 * over ~120 px of track, but the drag is unlimited vertical movement — so a
 * precise setting does not depend on having 1000 px of screen, and the same
 * flick means the same change wherever the window is. § F-35: below 120 px of
 * travel a fader cannot be set, so it reflows rather than shrinking further.
 */

import { useValueControl } from './gesture';

export interface FaderProps {
  readonly label: string;
  readonly value: number;
  readonly min: number;
  readonly max: number;
  readonly defaultValue: number;
  readonly step: number;
  readonly format: (value: number) => string;
  readonly onChange: (value: number) => void;
  readonly testId?: string;
}

export function Fader({
  label,
  value,
  min,
  max,
  defaultValue,
  step,
  format,
  onChange,
  testId,
}: FaderProps) {
  const { dragging, handlers, id, fraction, editor } = useValueControl({
    label,
    value,
    min,
    max,
    defaultValue,
    step,
    onChange,
  });

  return (
    <div className="ronin-fader-wrap">
      <div
        {...handlers}
        role="slider"
        tabIndex={0}
        aria-label={label}
        aria-orientation="vertical"
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={value}
        aria-valuetext={format(value)}
        aria-describedby={id}
        data-testid={testId}
        data-dragging={dragging}
        className="ronin-fader"
      >
        <span className="ronin-fader-track" aria-hidden="true" />
        <span
          className="ronin-fader-fill"
          aria-hidden="true"
          style={{ height: `${fraction * 100}%` }}
        />
        {/* ⚠ The cap is positioned from the bottom, so `0 %` is the bottom of
            the track in both writing directions — a fader is not mirrored in
            RTL, because it is a picture of a physical object. */}
        <span
          className="ronin-fader-cap"
          aria-hidden="true"
          style={{ bottom: `calc(${fraction * 100}% - ${fraction * 18}px)` }}
        />
      </div>

      <span id={id} className="ronin-fader-readout" data-dragging={dragging}>
        {format(value)}
      </span>

      {editor}
    </div>
  );
}
