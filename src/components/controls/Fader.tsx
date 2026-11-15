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
 * # ⛔⛔ What it is drawn with
 *
 * **The Freally playbook's Blender render** (owner, 2026-10-06: *"all my apps
 * will have the same exact blender based controls"*) — Freally Flipcopy's
 * fader: the track with its printed scale, the cap and the cap's shadow
 * (`hardware/art.ts`), lit from above and the same in every Freally app.
 *
 * ⛔ **The printed scale is the mixer's law, and the cap travels the render's
 * own slot.** `fader.py` prints +6, 0, −10 … −60 and −∞ exactly where
 * Wavelyne's mixer law (−96 … +6 dB, linear in decibels) puts them, so the cap
 * sits on the number it means — `controls.test.tsx` holds every printed mark
 * to the law. ⚠ A fader with a different law would need a track printed for
 * it; the mixer's is the only fader there is.
 *
 * ⚠ **A picture of a physical object**: not mirrored in a right-to-left
 * language.
 */

import { art, FADER } from '../hardware/art';

import { useValueControl, type TypedUnits } from './gesture';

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
   * ⛔ What a typed number means, when the value is not what the readout shows
   * — the same prop, and the same rule, as the knob's. See `TypedUnits`.
   */
  readonly typed?: TypedUnits | undefined;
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
  typed,
}: FaderProps) {
  const { dragging, handlers, id, fraction, editor } = useValueControl({
    label,
    value,
    min,
    max,
    defaultValue,
    step,
    onChange,
    typed,
  });

  const { track, cap, capShadow, travel, slotX } = FADER;
  /** Where the cap's centre sits on the track render, in its own pixels. */
  const y = travel.bottom - fraction * (travel.bottom - travel.top);
  /** A layer of the cap (its body or its shadow), centred on the slot at the value. */
  const layer = (part: { file: string; w: number; h: number }) => ({
    backgroundImage: art(part.file),
    insetBlockStart: `${((y - part.h / 2) / track.h) * 100}%`,
    insetInlineStart: `${((slotX - part.w / 2) / track.w) * 100}%`,
    inlineSize: `${(part.w / track.w) * 100}%`,
    blockSize: `${(part.h / track.h) * 100}%`,
  });

  return (
    <div className="wavelyne-fader-wrap">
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
        className="wavelyne-fader"
        style={{ aspectRatio: `${FADER.track.w} / ${FADER.track.h}` }}
      >
        {/* ⚠ The body is `direction: ltr` (`controls.css`): the render's
            scale stays on its left in every language, as a real console's
            does. */}
        <span
          className="wavelyne-fader-track"
          aria-hidden="true"
          style={{ backgroundImage: art(track.file) }}
        />
        <span className="wavelyne-fader-cap-shadow" aria-hidden="true" style={layer(capShadow)} />
        <span className="wavelyne-fader-cap" aria-hidden="true" style={layer(cap)} />
      </div>

      {/* ⛔ The figure reads left to right in every language (`figure.ts`). */}
      <span id={id} className="wavelyne-fader-readout" dir="ltr" data-dragging={dragging}>
        {format(value)}
      </span>

      {editor}
    </div>
  );
}
