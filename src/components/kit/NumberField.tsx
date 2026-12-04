/**
 * ⛔⛔ **THE KIT'S NUMBER FIELD** — TASK-437T (the piano roll's note properties: FL Studio's
 * piano roll types every number of a note into one dialog, and the kit had no field to type a
 * number into).
 *
 * Direction C's well (the dropdown's `selwin`), a real `spinbutton`:
 * - **its keys**: ↑ / ↓ step (with Shift, ten steps), Page Up / Page Down ten, Home / End the
 *   ends — each commits at once, as a knob's do; a typed number commits on Enter or on leaving
 *   the field, stepped and clamped, and Escape puts the value back;
 * - **mixed**: `value: null` is the notes that differ — the field is empty with the caller's
 *   word for it (`mixed`), said to a screen reader too, and leaving it untouched changes
 *   nothing;
 * - ⛔ **its keys are its own**: they never reach the page's shortcuts (an arrow in the field
 *   never nudges a note, Delete never deletes one);
 * - ⛔ **disabled means disabled** (TASK-430A).
 *
 * ⚠ The text and the value are separate state, for `controls/NumberField`'s reason: `-` on the
 * way to a negative number is not a number.
 */

import { useEffect, useId, useState, type KeyboardEvent } from 'react';

export interface NumberFieldProps {
  /** Its name, said and shown above it (unless `hideLabel`). */
  label: string;
  hideLabel?: boolean;
  /** The number, or `null` for several that differ. */
  value: number | null;
  min: number;
  max: number;
  /** ⚠ One by default: every number of a note is whole. */
  step?: number;
  /** Shown after the number — *ticks*, *%*, *ct*. */
  unit?: string | undefined;
  /** The word for notes that differ, shown in the empty field. */
  mixed?: string;
  /** A typed or stepped number, already stepped and clamped. */
  onCommit: (value: number) => void;
  disabled?: boolean;
  /** The status bar's sentence. */
  hint?: string;
  /** The well's width. */
  width?: string;
  testId?: string;
}

/** A number on the field's step grid from `min`, inside its range. */
function settle(value: number, min: number, max: number, step: number): number {
  const stepped = step > 0 ? min + Math.round((value - min) / step) * step : value;
  const decimals = String(step).split('.')[1]?.length ?? 0;
  return Math.min(max, Math.max(min, Number(stepped.toFixed(decimals))));
}

export function NumberField({
  label,
  hideLabel,
  value,
  min,
  max,
  step = 1,
  unit,
  mixed,
  onCommit,
  disabled,
  hint,
  width,
  testId,
}: NumberFieldProps) {
  const id = useId();
  const shown = value === null ? '' : String(value);
  const [text, setText] = useState(shown);

  // ⚠ Follows the value when it changes from outside — an undo, a peer, another note chosen.
  useEffect(() => {
    setText(shown);
  }, [shown]);

  const commit = (next: number): void => {
    if (disabled === true) return;
    const settled = settle(next, min, max, step);
    setText(String(settled));
    if (settled !== value) onCommit(settled);
  };

  const commitTyped = (): void => {
    if (text.trim() === '' || text === shown) {
      setText(shown);
      return;
    }
    const typed = Number(text);
    if (!Number.isFinite(typed)) {
      setText(shown);
      return;
    }
    commit(typed);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>): void => {
    // ⛔ 488.2: **an Escape with nothing to put back is not the field's** — it goes on to the
    // dialog (the note properties close on it), as this field's contract has always said.
    if (event.key === 'Escape' && text === shown) return;
    // ⛔ The field's keys are the field's: never the page's shortcuts.
    event.stopPropagation();
    event.nativeEvent.stopImmediatePropagation();
    if (disabled === true) return;
    const from = value ?? settle(0, min, max, step);
    const by = (steps: number): void => {
      event.preventDefault();
      commit(from + steps * step);
    };
    switch (event.key) {
      case 'ArrowUp':
        by(event.shiftKey ? 10 : 1);
        return;
      case 'ArrowDown':
        by(event.shiftKey ? -10 : -1);
        return;
      case 'PageUp':
        by(10);
        return;
      case 'PageDown':
        by(-10);
        return;
      case 'Home':
        event.preventDefault();
        commit(min);
        return;
      case 'End':
        event.preventDefault();
        commit(max);
        return;
      case 'Enter':
        event.preventDefault();
        commitTyped();
        return;
      case 'Escape':
        // ⚠ The value back — and the Escape kept from the dialog, because it changed one (an
        // Escape with nothing to put back left above).
        event.preventDefault();
        setText(shown);
        return;
      default:
    }
  };

  return (
    <span className="wavelyne-kit-field" data-hint={hint}>
      <label htmlFor={id} className="wavelyne-kit-eng" hidden={hideLabel === true}>
        {label}
      </label>
      <span
        className="wavelyne-kit-numwin"
        data-disabled={disabled === true}
        style={width === undefined ? undefined : { inlineSize: width }}
      >
        <input
          id={id}
          type="text"
          inputMode="decimal"
          role="spinbutton"
          // ⛔ A typed figure reads left to right in every language (`controls/figure.ts`).
          dir="ltr"
          className="wavelyne-kit-number"
          aria-label={hideLabel === true ? label : undefined}
          aria-valuemin={min}
          aria-valuemax={max}
          aria-valuenow={value ?? undefined}
          aria-valuetext={
            value === null ? mixed : unit === undefined ? String(value) : `${value} ${unit}`
          }
          placeholder={value === null ? mixed : undefined}
          value={text}
          disabled={disabled}
          data-testid={testId}
          data-mixed={value === null}
          onChange={(event) => {
            setText(event.target.value);
          }}
          onKeyDown={onKeyDown}
          onBlur={commitTyped}
        />
        {unit !== undefined && (
          <span className="wavelyne-kit-number-unit" aria-hidden="true">
            {unit}
          </span>
        )}
      </span>
    </span>
  );
}
