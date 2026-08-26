/**
 * The fader. The same gesture as the knob, drawn as a real object.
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
 *
 * # ⛔ Why it is drawn the way it is
 *
 * **Owner's report, 2026-08-26:** *"the slider needs to be different colours
 * than the background, not the same colour as the background, they blend in too
 * much."* The cap used to be a `--color-surface-2` → `--color-surface` gradient
 * — and `--color-surface` **is** the strip behind it, so the control had no
 * edge at all across its lower half and read as a square rather than as a cap.
 *
 * Three things fix it, and none of them is a nudged hex:
 *
 * 1. ⛔ **The cap has its own token**, `--fader-cap`, which
 *    `tokens.contrast.test.ts` checks against all three grounds in both themes.
 *    "Blends in" is a contrast ratio, so the fix is measured.
 * 2. **A groove, not a line.** A recess with a bright lower lip, which is how a
 *    real fader reads on a dark console — the slot is legible by its edges
 *    rather than by its area.
 * 3. **A grip across the cap**, and a scale beside the groove with unity marked.
 *    Both are what make the eye read "this slides" without being told.
 *
 * ⚠ `product-vision.md` § Component philosophy already licensed this: *controls
 * are physical; surfaces are not.* This file and the knob are the only places in
 * Ronin with a gradient, and that is deliberate.
 */

import { useValueControl } from './gesture';

/**
 * Where the scale marks sit, as a fraction of the travel from the bottom.
 *
 * ⚠ **Positions, not decibel values.** The fader's law is the caller's — the
 * mixer's travel is −96…+6 dB and a clip's is not — so a scale that named
 * numbers here would be wrong on the second control that used it. What every
 * fader shares is *where the eye expects marks*: dense near the top, sparse at
 * the bottom, one of them emphasised.
 */
const SCALE = [
  { at: 1, strong: false },
  { at: 0.94, strong: true },
  { at: 0.85, strong: false },
  { at: 0.72, strong: false },
  { at: 0.56, strong: false },
  { at: 0.38, strong: false },
  { at: 0.18, strong: false },
  { at: 0, strong: false },
] as const;

/** How tall the cap is, in CSS pixels. ⚠ Mirrored in `controls.css`. */
const CAP_HEIGHT = 22;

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
  /**
   * Which fraction of the travel is marked as the emphasised one.
   *
   * ⚠ Unity, for a mixer fader. It is a *drawn* mark rather than a computed
   * one so a control with a different law can put it where its own unity is.
   */
  readonly unity?: number;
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
  unity,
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

  const marks = unity === undefined ? SCALE : SCALE.map((m) => ({ ...m, strong: m.at === unity }));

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
        {/* ⚠ The scale sits behind the groove and outside it, so the cap can
            travel over the slot without covering the marks a producer is
            aiming at. */}
        <span className="ronin-fader-scale" aria-hidden="true">
          {marks.map((mark) => (
            <span
              key={mark.at}
              className="ronin-fader-tick"
              data-strong={mark.strong}
              style={{ bottom: `calc(${mark.at * 100}% - ${mark.at * CAP_HEIGHT}px)` }}
            />
          ))}
        </span>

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
          style={{ bottom: `calc(${fraction * 100}% - ${fraction * CAP_HEIGHT}px)` }}
        >
          <span className="ronin-fader-grip" />
        </span>
      </div>

      <span id={id} className="ronin-fader-readout" data-dragging={dragging}>
        {format(value)}
      </span>

      {editor}
    </div>
  );
}
