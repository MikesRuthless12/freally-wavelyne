/**
 * The knob. ⛔ **There is one, and this is it.**
 *
 * *"Two knob components is how two knobs start behaving differently."* Every
 * rotary control in Ronin — a filter cutoff, a send amount, a device
 * parameter — is this component with a different range and label.
 *
 * ⚠ **SVG, not canvas.** A canvas knob has to be redrawn at the right device
 * pixel ratio on every scale change (§ F-35) and it is invisible to the
 * accessibility tree; an SVG one is sharp at every DPR for free and its value
 * lives on a real element. The canvas argument applies to surfaces with
 * thousands of items — waveforms, the arrangement — not to a circle.
 *
 * ⚠ **The pointer has to read at 28 px**, which is the smallest a knob is ever
 * drawn (`product-vision.md` § Component philosophy: below that it cannot be
 * gripped). That is why the indicator is a stroke to the rim rather than a dot
 * near the centre: a dot at 28 px is two pixels and its angle is a guess.
 */

import { useValueControl } from './gesture';

/** The sweep, in degrees. ⚠ 270°, with the gap at the bottom where the label is. */
const SWEEP = 270;
const START_ANGLE = 135;

export interface KnobProps {
  readonly label: string;
  readonly value: number;
  readonly min: number;
  readonly max: number;
  readonly defaultValue: number;
  readonly step: number;
  /**
   * How the value reads to a person — "‑6.0 dB", "440 Hz".
   *
   * ⛔ **`fine` is not decoration.** § 3.3: *"the readout gains a decimal place
   * so the producer can see the precision they just bought."* A fine mode
   * nothing on screen reflects is a fine mode nobody discovers.
   */
  readonly format: (value: number, fine: boolean) => string;
  readonly onChange: (value: number) => void;
  /**
   * ⛔ **Where this control resists**, or nothing for one that does not.
   *
   * ⚠ A bipolar control detents at its centre; a gain from −60 to 0 has no
   * centre worth finding. See `gesture.tsx` for why it resists rather than
   * snapping.
   */
  readonly detent?: number | undefined;
  readonly size?: number;
  readonly testId?: string;
}

/** The point on the arc for a fraction of the way round. */
function pointAt(fraction: number, radius: number): [number, number] {
  const angle = ((START_ANGLE + fraction * SWEEP) * Math.PI) / 180;
  return [24 + radius * Math.cos(angle), 24 + radius * Math.sin(angle)];
}

/** An SVG arc path from `from` to `to` along the knob's circle. */
function arc(from: number, to: number, radius: number): string {
  const [x1, y1] = pointAt(from, radius);
  const [x2, y2] = pointAt(to, radius);
  const large = (to - from) * SWEEP > 180 ? 1 : 0;
  return `M ${x1} ${y1} A ${radius} ${radius} 0 ${large} 1 ${x2} ${y2}`;
}

export function Knob({
  label,
  value,
  min,
  max,
  defaultValue,
  step,
  format,
  onChange,
  detent,
  size = 44,
  testId,
}: KnobProps) {
  const { dragging, fine, handlers, id, fraction, editor } = useValueControl({
    label,
    value,
    min,
    max,
    defaultValue,
    step,
    onChange,
    detent,
  });

  const [tipX, tipY] = pointAt(fraction, 15);
  const [baseX, baseY] = pointAt(fraction, 7);

  return (
    <div className="ronin-knob-wrap">
      <div
        {...handlers}
        role="slider"
        tabIndex={0}
        aria-label={label}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={value}
        // ⛔ The value a person would read, not the raw number. A screen-reader
        // user hearing "minus six" needs to know it is decibels.
        aria-valuetext={format(value, fine)}
        aria-describedby={id}
        data-testid={testId}
        data-dragging={dragging}
        className="ronin-knob"
        style={{ width: size, height: size }}
      >
        <svg viewBox="0 0 48 48" aria-hidden="true" focusable="false">
          {/* The bearing: a filled body with a rim, so it reads as a physical
              object rather than as a circle. Controls are the one place the
              design is allowed to be physical. */}
          <circle cx="24" cy="24" r="17" className="ronin-knob-body" />
          <circle cx="24" cy="24" r="17" className="ronin-knob-rim" />

          {/* The track, and the filled part of it. */}
          <path d={arc(0, 1, 21)} className="ronin-knob-track" />
          {fraction > 0 && <path d={arc(0, fraction, 21)} className="ronin-knob-fill" />}

          {/* ⛔ The indicator is a stroke to the rim. A dot near the centre is
              two pixels at 28 px and its angle is a guess. */}
          <line x1={baseX} y1={baseY} x2={tipX} y2={tipY} className="ronin-knob-pointer" />
        </svg>
      </div>

      {/* ⚠ The readout appears on grab and is always in the accessibility tree.
          `product-vision.md` § Component philosophy: "a value readout that
          appears on grab". */}
      <span id={id} className="ronin-knob-readout" data-dragging={dragging} data-fine={fine}>
        {format(value, fine)}
      </span>

      {editor}
    </div>
  );
}
