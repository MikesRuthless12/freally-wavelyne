/**
 * The selector — one choice from a list.
 *
 * ⛔ **A native `<select>`.** Every custom dropdown in existence reimplements
 * type-ahead, `Home`/`End`, screen-reader announcement, touch behaviour and
 * "does it open upward when it is near the bottom of the screen", and every one
 * of them gets at least one wrong. The native control is the one the operating
 * system already knows how to render — including on a 4K display, in RTL, and
 * with a screen reader running.
 *
 * ⚠ It is also the control the **language picker** uses, and getting that one
 * wrong would be eighteen languages of broken.
 */

import { useId } from 'react';

export interface SelectorOption<T extends string> {
  readonly value: T;
  readonly label: string;
  /** ⚠ For the language picker: tells a screen reader which voice to use. */
  readonly lang?: string;
}

export function Selector<T extends string>({
  label,
  description,
  value,
  options,
  onChange,
  disabled = false,
  hint,
  testId,
}: {
  label: string;
  description?: string;
  value: T;
  options: readonly SelectorOption<T>[];
  onChange: (value: T) => void;
  disabled?: boolean;
  /**
   * ⛔ **The *why*, for a list with no room to draw it** — as the Toggle's: said to a screen
   * reader as the list's description, and shown to the pointer as the row's tooltip.
   */
  hint?: string | undefined;
  testId?: string;
}) {
  const id = useId();
  // ⛔ The description is the select's own, read with it — the same defect class
  // the Toggle fixed (CRF-4): a description beside a control and linked to
  // nothing is said to nobody (fix review, 2026-10-09).
  const descriptionId = description === undefined ? undefined : `${id}-description`;
  const hintId = hint === undefined ? undefined : `${id}-hint`;
  const describedBy =
    [descriptionId, hintId].filter((part) => part !== undefined).join(' ') || undefined;

  return (
    <div className="wavelyne-field-row" title={hint}>
      <span className="wavelyne-field-text">
        <label className="wavelyne-field-label" htmlFor={id}>
          {label}
        </label>
        {description !== undefined && (
          <span id={descriptionId} className="wavelyne-field-description">
            {description}
          </span>
        )}
        {hint !== undefined && (
          <span id={hintId} className="wavelyne-visually-hidden">
            {hint}
          </span>
        )}
      </span>

      <select
        id={id}
        aria-describedby={describedBy}
        value={value}
        disabled={disabled}
        data-testid={testId}
        className="wavelyne-select"
        onChange={(event) => {
          // ⚠ The cast is safe because the options are the only source of
          // values a `<select>` can produce, and they are typed `T`.
          onChange(event.target.value as T);
        }}
      >
        {options.map((option) => (
          <option key={option.value} value={option.value} lang={option.lang}>
            {option.label}
          </option>
        ))}
      </select>
    </div>
  );
}
