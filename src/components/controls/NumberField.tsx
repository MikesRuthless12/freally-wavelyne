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
  onChange: (value: number) => void;
  disabled?: boolean;
  testId?: string;
}) {
  const id = useId();
  const [text, setText] = useState(() => String(value));

  // ⚠ Follows the value when it changes from outside — a reset, a preset, a
  // peer's edit. Without this the field shows a stale number after any change
  // it did not make itself.
  useEffect(() => {
    setText(String(value));
  }, [value]);

  const commit = () => {
    // ⛔ `parseTyped` refuses an empty field and a non-finite number. 0 is a
    // real value on most of these ranges, so an empty one committing `Number('')`
    // would silently set the parameter to zero rather than doing nothing.
    const parsed = parseTyped(text);
    if (parsed === null) {
      setText(String(value));
      return;
    }
    const clamped = clamp(parsed, min, max);
    setText(String(clamped));
    onChange(clamped);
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
