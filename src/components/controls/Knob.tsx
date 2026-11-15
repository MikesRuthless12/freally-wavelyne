/**
 * The knob. ⛔ **There is one, and this is it.**
 *
 * *"Two knob components is how two knobs start behaving differently."* Every
 * rotary control in Wavelyne — a filter cutoff, a send amount, a device
 * parameter — is this component with a different range and label.
 *
 * ⛔⛔ **The cap is the Freally playbook's Blender render** (owner, 2026-10-06:
 * *"all my apps will have the same exact blender based controls"*) — Freally
 * Flipcopy's knob, layer for layer: the shadow, the body at the atlas frame
 * for this turn, and the pointer turned to the value (`hardware/art.ts`). Each
 * frame is 256 px, so the cap stays sharp at any `--ui-scale` and DPR a knob
 * is drawn at. ⚠ The travel, its fill and its ticks stay SVG, in tokens: the
 * fill is the glance, the pointer is the reading.
 *
 * ⚠ **Not a canvas.** A canvas knob is invisible to the accessibility tree;
 * this one's value lives on a real element.
 */

import { art, capFrame, framePosition, KNOB } from '../hardware/art';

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
  /**
   * ▶ Freally Flipcopy's caption (the mixer's knob grid): the knob's name under
   * the cap at rest, its value while it turns — so a grid of knobs reads at a
   * glance and is exact in the hand. Without it, the value is always shown.
   */
  readonly caption?: string | undefined;
  /**
   * ⚠ **The readout is words, not a figure** — a knob over a selector, reading its choice. A
   * figure is isolated left to right in every language (`figure.ts`); words keep the page's own
   * direction, as the caption does.
   */
  readonly words?: boolean;
  /**
   * ⛔⛔ **Drawn disabled: nothing it would do is reached** — a device control its device says
   * does nothing as it stands (`StockDevice::idle`, the owner's rule that no control may be
   * dead). No drag, no wheel, no keys, no typed value; its value still reads.
   */
  readonly disabled?: boolean | undefined;
  /**
   * ⛔ **The *why*, for a knob with no room to draw it** — as the Toggle's: said to a screen
   * reader as the knob's description, and shown to the pointer as its tooltip.
   */
  readonly hint?: string | undefined;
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
  caption,
  words = false,
  disabled = false,
  hint,
}: KnobProps) {
  const { dragging, turned, fine, handlers, id, fraction, editor } = useValueControl({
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

  /** The pointer's turn, 0 straight up: −135° at the bottom of travel, +135° at the top. */
  const angle = fraction * SWEEP - SWEEP / 2;
  const frame = capFrame(angle);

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

  /**
   * ⛔ **The caption gives way to the value whenever a hand is on the knob** —
   * a drag, or a turn from the keyboard or the wheel (`turned`). ▶ Only a drag
   * did, so a producer on the arrows read "Pan" and never L25 / C / R50.
   */
  const named = caption !== undefined && !dragging && !turned;
  const hintId = `${id}-hint`;

  return (
    <div className="wavelyne-knob-wrap" title={hint}>
      <div
        // ⛔ Disabled: no handler at all, so no gesture of any kind reaches `onChange`.
        {...(disabled ? {} : handlers)}
        role="slider"
        tabIndex={disabled ? -1 : 0}
        aria-label={label}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={value}
        // ⛔ The value a person would read, not the raw number. A screen-reader
        // user hearing "minus six" needs to know it is decibels.
        aria-valuetext={format(value, fine)}
        aria-describedby={hint === undefined ? id : `${id} ${hintId}`}
        aria-disabled={disabled ? true : undefined}
        data-testid={testId}
        data-dragging={dragging}
        data-disabled={disabled ? true : undefined}
        className="wavelyne-knob"
        style={{ width: size, height: size }}
      >
        {/* ⛔⛔ **The cap is the Freally playbook's Blender render** — the same
            knob in every Freally app (owner, 2026-10-06; `hardware/art.ts`),
            dark graphite with a green pointer since TASK-387D (2026-10-31).
            Its shadow, its body at this turn's atlas frame (the light baked
            into the render never turns; the smooth body's frames are one
            render), and its pointer turned to the value. */}
        <span
          className="wavelyne-knob-shadow"
          aria-hidden="true"
          style={{ backgroundImage: art(KNOB.shadow) }}
        />
        <span
          className="wavelyne-knob-cap"
          aria-hidden="true"
          data-frame={frame}
          style={{
            backgroundImage: art(KNOB.atlas),
            backgroundSize: `${KNOB.cols * 100}% ${KNOB.rows * 100}%`,
            backgroundPosition: framePosition(frame),
          }}
        />
        <span
          className="wavelyne-knob-pointer"
          aria-hidden="true"
          data-angle={(fraction * SWEEP).toFixed(2)}
          style={{
            backgroundImage: art(KNOB.pointer),
            transform: `rotate(${angle.toFixed(2)}deg)`,
          }}
        />
        <svg viewBox="0 0 48 48" aria-hidden="true" focusable="false">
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
        </svg>
      </div>

      {/* ⚠ The readout appears on grab and is always in the accessibility tree.
          `product-vision.md` § Component philosophy: "a value readout that
          appears on grab". */}
      {/* ⛔ The figure reads left to right in every language (`figure.ts`): Arabic read −18 as
          "18−". The caption is a word, and runs the language's own way. */}
      <span
        id={id}
        className="wavelyne-knob-readout"
        dir={named || words ? undefined : 'ltr'}
        data-words={words ? true : undefined}
        data-dragging={dragging}
        data-fine={fine}
        data-caption={named ? true : undefined}
      >
        {named ? caption : format(value, fine)}
      </span>
      {hint !== undefined && (
        <span id={hintId} className="wavelyne-visually-hidden">
          {hint}
        </span>
      )}

      {disabled ? null : editor}
    </div>
  );
}
