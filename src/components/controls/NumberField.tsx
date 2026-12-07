/**
 * A number with a unit, typed rather than dragged.
 *
 * ⚠ **Commits on blur and on `Enter`, never on every keystroke.** Committing as
 * the user types means `4` is a valid value on the way to `440`, and on a
 * frequency control that is an audible jump to the bottom of the range for as
 * long as it takes to type the next digit.
 *
 * ⚠ **The text and the value are separate state.** While the field is being
 * edited it holds a *string* — including the empty string, and `-` on the way
 * to a negative number — neither of which is a number. Storing them as one is
 * how a field refuses to let you delete the last digit.
 */

import { useEffect, useId, useState } from 'react';

import { clamp, parseTyped } from './gesture';

/** How many decimals a number is written with — `0.1` → 1, `5` → 0, `1e-7` → 7. */
function decimalsOf(value: number): number {
  const [mantissa = '', exponent] = String(value).toLowerCase().split('e');
  const decimals = mantissa.split('.')[1]?.length ?? 0;
  return Math.max(0, decimals - Number(exponent ?? 0));
}

/**
 * ⛔ **A typed number, on the field's step grid** — counted from `min`, the way
 * the HTML attribute counts it.
 *
 * ▶ `step` reached only the `<input>` attribute, which the browser uses for its
 * arrows and never for what was TYPED — so the audio editor's slip field, a
 * whole number of frames, committed `7.6` to a Rust `u64`. ⚠ Written back at
 * the step's own precision: −24 + 208 × 0.1 is −3.1999999999999993 in binary,
 * and a gain that reads back like that is not one anybody typed.
 */
function onStep(value: number, min: number, step: number): number {
  if (!(step > 0) || !Number.isFinite(step)) return value;
  const snapped = min + Math.round((value - min) / step) * step;
  return Number(snapped.toFixed(Math.min(20, Math.max(decimalsOf(step), decimalsOf(min)))));
}

export function NumberField({
  label,
  description,
  value,
  min,
  max,
  step = 1,
  unit,
  onChange,
  disabled = false,
  testId,
}: {
  label: string;
  description?: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  /** Shown after the field — "ms", "dB", "%". */
  unit?: string;
  /**
   * ⚠ **Return the commit's promise** where there is one. When it settles the
   * field shows the value again, so a refused commit does not leave the typed
   * number on screen looking accepted.
   */
  onChange: (value: number) => unknown;
  disabled?: boolean;
  testId?: string;
}) {
  const id = useId();
  const [text, setText] = useState(() => String(value));
  /** ⚠ Bumped when a returned commit settles, to put the value back on screen. */
  const [settled, setSettled] = useState(0);

  // ⚠ Follows the value when it changes from outside — a reset, a preset, a
  // peer's edit. Without this the field shows a stale number after any change
  // it did not make itself.
  // ⛔ **And after a commit settles** (`settled`). A REFUSED commit changes no
  // value, so this used to never run: the field kept showing the number the
  // backend had just said no to, as if it had been taken.
  useEffect(() => {
    setText(String(value));
  }, [value, settled]);

  const commit = () => {
    // ⛔ `parseTyped` refuses an empty field and a non-finite number. 0 is a
    // real value on most of these ranges, so an empty one committing `Number('')`
    // would silently set the parameter to zero rather than doing nothing.
    const parsed = parseTyped(text);
    if (parsed === null) {
      setText(String(value));
      return;
    }
    // ⛔ Stepped, then clamped: a grid point just past `max` is still past it.
    const next = clamp(onStep(parsed, min, step), min, max);
    setText(String(next));
    const pending = onChange(next);
    if (pending instanceof Promise) {
      const resync = () => {
        setSettled((count) => count + 1);
      };
      pending.then(resync, resync);
    }
  };

  return (
    <div className="wavelyne-field-row">
      <span className="wavelyne-field-text">
        <label className="wavelyne-field-label" htmlFor={id}>
          {label}
        </label>
        {description !== undefined && (
          <span className="wavelyne-field-description">{description}</span>
        )}
      </span>

      <span className="wavelyne-number-wrap">
        <input
          id={id}
          type="number"
          inputMode="decimal"
          value={text}
          min={min}
          max={max}
          step={step}
          disabled={disabled}
          data-testid={testId}
          // ⛔ A typed figure reads left to right in every language (`figure.ts`).
          dir="ltr"
          className="wavelyne-number"
          onChange={(event) => {
            setText(event.target.value);
          }}
          onKeyDown={(event) => {
            event.stopPropagation();
            if (event.key === 'Enter') commit();
            if (event.key === 'Escape') setText(String(value));
          }}
          onBlur={commit}
        />
        {unit !== undefined && (
          <span className="wavelyne-number-unit" aria-hidden="true">
            {unit}
          </span>
        )}
      </span>
    </div>
  );
}
