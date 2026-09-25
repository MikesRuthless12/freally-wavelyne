/**
 * The knob. ⛔ **There is one, and this is it.**
 *
 * *"Two knob components is how two knobs start behaving differently."* Every
 * rotary control in Wavelyne — a filter cutoff, a send amount, a device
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

import { useValueControl, type TypedUnits } from './gesture';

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
  /**
   * ⛔ **What a typed number means**, for a knob whose value is not the number
   * its readout shows — a device knob's TRAVEL, the pan's −1…+1 read as
   * `L50`/`R50`. Left out, the typed number IS the value. See `TypedUnits`.
   */
  readonly typed?: TypedUnits | undefined;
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
  typed,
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
    typed,
  });

  const [tipX, tipY] = pointAt(fraction, 13);
  const [baseX, baseY] = pointAt(fraction, 5);

  /** A tick's inner end, just outside the cap. */
  const tickInner = (at: number): readonly [number, number] => pointAt(at, 16.5);
  /** Its outer end, just inside the track. */
  const tickOuter = (at: number): readonly [number, number] => pointAt(at, 18.5);

  /**
   * ⚠ **Where the detent tick goes**, or `null` for a control that has none.
   *
   * ⛔ **From the `detent` PROP, not re-derived from `defaultValue`.** The panel
   * already decides where a detent is — `wavelyne_app::panel::panel_param`, which
   * answers `None` for a selector and for a control whose default sits at an
   * end — and the gesture layer already snaps to it. Working it out again here
   * would be a second answer to one question, and the tick would be the one
   * drawn while the snap went somewhere else.
   */
  const detentFraction = detent === undefined || max <= min ? null : (detent - min) / (max - min);

  return (
    <div className="wavelyne-knob-wrap">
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
        className="wavelyne-knob"
        style={{ width: size, height: size }}
      >
        <svg viewBox="0 0 48 48" aria-hidden="true" focusable="false">
          <defs>
            {/* ⛔ **The cap's cylinder.** Light from above: the top face is
                lifted and the lower edge falls away, which is what makes a
                circle read as something a hand could grip. */}
            <linearGradient id={`${id}-cap`} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="var(--knob-cap-top)" />
              <stop offset="55%" stopColor="var(--knob-cap-mid)" />
              <stop offset="100%" stopColor="var(--knob-cap-bottom)" />
            </linearGradient>
            {/* The rim the cap sits in — darker at the TOP, the opposite of the
                cap's own ramp, so the cap appears to stand proud of it. */}
            <linearGradient id={`${id}-rim`} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="var(--knob-rim-top)" />
              <stop offset="100%" stopColor="var(--knob-rim-bottom)" />
            </linearGradient>
          </defs>

          {/* The track, and the filled part of it. */}
          <path d={arc(0, 1, 21)} className="wavelyne-knob-track" />
          {fraction > 0 && <path d={arc(0, fraction, 21)} className="wavelyne-knob-fill" />}

          {/* ⚠ **Ticks at the ends of travel, and at the detent.** The two
              settings a producer actually aims for, findable without reading
              the number. */}
          <line
            x1={tickInner(0)[0]}
            y1={tickInner(0)[1]}
            x2={tickOuter(0)[0]}
            y2={tickOuter(0)[1]}
            className="wavelyne-knob-tick"
          />
          <line
            x1={tickInner(1)[0]}
            y1={tickInner(1)[1]}
            x2={tickOuter(1)[0]}
            y2={tickOuter(1)[1]}
            className="wavelyne-knob-tick"
          />
          {detentFraction !== null && (
            <line
              x1={tickInner(detentFraction)[0]}
              y1={tickInner(detentFraction)[1]}
              x2={tickOuter(detentFraction)[0]}
              y2={tickOuter(detentFraction)[1]}
              className="wavelyne-knob-tick wavelyne-knob-tick-centre"
            />
          )}

          {/* ⛔ **The body, drawn bottom-up: shadow, rim, cap, gloss.** One
              light direction for the whole product, and it is from above — two
              light sources on one panel is what makes a UI look assembled from
              parts rather than built. */}
          <ellipse cx="24" cy="25.5" rx="15" ry="14.4" className="wavelyne-knob-shadow" />
          <circle cx="24" cy="24" r="15" fill={`url(#${id}-rim)`} className="wavelyne-knob-rim" />
          <circle
            cx="24"
            cy="24"
            r="13.2"
            fill={`url(#${id}-cap)`}
            className="wavelyne-knob-cap"
          />
          {/* A specular sliver on the upper edge. Subtle: it says "there is a
              light" without turning the cap into glass. */}
          <ellipse cx="24" cy="17.7" rx="7.8" ry="3.6" className="wavelyne-knob-gloss" />

          {/* ⛔ The indicator is a stroke to the rim. A dot near the centre is
              two pixels at 28 px and its angle is a guess. */}
          <line
            x1={baseX}
            y1={baseY}
            x2={tipX}
            y2={tipY}
            className="wavelyne-knob-pointer"
            data-angle={(fraction * SWEEP).toFixed(2)}
          />
        </svg>
      </div>

      {/* ⚠ The readout appears on grab and is always in the accessibility tree.
          `product-vision.md` § Component philosophy: "a value readout that
          appears on grab". */}
      <span id={id} className="wavelyne-knob-readout" data-dragging={dragging} data-fine={fine}>
        {format(value, fine)}
      </span>

      {editor}
    </div>
  );
}
