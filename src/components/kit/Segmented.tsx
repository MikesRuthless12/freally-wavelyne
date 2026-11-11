/**
 * ⛔ **THE SEGMENTED SWITCH** — TASK-437B: one of two to five short choices
 * that are each worth seeing at once (Select · Draw · Erase; Bars · Beats).
 * Caps side by side inside a well; the chosen one raised and green.
 *
 * ⚠ A radio group, as the platform has always said one: `role="radiogroup"`,
 * each choice `role="radio"` with `aria-checked`, one tab stop (the chosen
 * one), and the arrow keys move AND choose (the radio rule); Home and End go
 * to the ends. ⛔ A disabled choice is skipped and takes no press (TASK-430A).
 */

import { useRef, type KeyboardEvent, type ReactNode } from 'react';

import { Glyph } from '../glyphs/Glyph';
import type { GlyphName } from '../glyphs/geometry';
import { pageIsRtl } from './layer';

export interface Segment<T extends string> {
  readonly value: T;
  readonly label: string;
  /** When given, the segment is the glyph alone, the label its name and tooltip. */
  readonly glyph?: GlyphName;
  readonly icon?: ReactNode;
  readonly shortcut?: string;
  readonly disabled?: boolean;
}

export function Segmented<T extends string>({
  label,
  value,
  options,
  onChange,
  onReselect,
  disabled = false,
  testId,
  hint,
  showLabel = false,
  tip,
}: {
  /** The group's accessible name. */
  label: string;
  value: T;
  options: readonly Segment<T>[];
  onChange: (value: T) => void;
  /** ⚠ The chosen one pressed again — the pencil turning drawing off (owner, 2026-08-29). */
  onReselect?: (value: T) => void;
  disabled?: boolean;
  testId?: string;
  /** ⚠ The status bar's line for it, under the pointer (`status/hints.ts`). */
  hint?: string;
  /** ⚠ Its name engraved over it, as the kit's dropdown wears its own (TASK-437I's headers). */
  showLabel?: boolean;
  /** ⚠ A tooltip for the whole group (a choice drawn as a glyph keeps its own). */
  tip?: string;
}) {
  const buttons = useRef<(HTMLButtonElement | null)[]>([]);
  const usable = options.map((option) => !disabled && option.disabled !== true);

  const move = (from: number, step: 1 | -1 | 'home' | 'end') => {
    const count = options.length;
    let at = from;
    for (let i = 0; i < count; i += 1) {
      if (step === 'home') at = i;
      else if (step === 'end') at = count - 1 - i;
      else at = (((at + step) % count) + count) % count;
      if (usable[at] === true) break;
    }
    const option = options[at];
    if (option === undefined || usable[at] !== true) return;
    buttons.current[at]?.focus();
    if (option.value !== value) onChange(option.value);
  };

  const onKeyDown = (event: KeyboardEvent, index: number) => {
    const rtl = pageIsRtl();
    const forward = rtl ? 'ArrowLeft' : 'ArrowRight';
    const back = rtl ? 'ArrowRight' : 'ArrowLeft';
    let step: 1 | -1 | 'home' | 'end' | null = null;
    if (event.key === forward || event.key === 'ArrowDown') step = 1;
    else if (event.key === back || event.key === 'ArrowUp') step = -1;
    else if (event.key === 'Home') step = 'home';
    else if (event.key === 'End') step = 'end';
    if (step === null) return;
    event.preventDefault();
    move(index, step);
  };

  const group = (
    <div
      role="radiogroup"
      aria-label={label}
      aria-disabled={disabled ? true : undefined}
      className="wavelyne-kit-segmented wavelyne-kit-well"
      data-testid={testId}
      data-hint={hint}
      data-tip={tip}
    >
      {options.map((option, index) => {
        const chosen = option.value === value;
        const iconOnly = option.glyph !== undefined || option.icon !== undefined;
        return (
          <button
            key={option.value}
            ref={(element) => {
              buttons.current[index] = element;
            }}
            type="button"
            role="radio"
            className="wavelyne-kit-segment"
            aria-checked={chosen}
            data-value={option.value}
            aria-label={iconOnly ? option.label : undefined}
            data-icon={iconOnly}
            data-tip={iconOnly ? option.label : undefined}
            data-tip-key={option.shortcut}
            aria-keyshortcuts={option.shortcut}
            data-testid={testId === undefined ? undefined : `${testId}-${option.value}`}
            disabled={usable[index] !== true}
            tabIndex={chosen ? 0 : -1}
            onClick={() => {
              if (usable[index] !== true) return;
              if (chosen) onReselect?.(option.value);
              else onChange(option.value);
            }}
            onKeyDown={(event) => {
              onKeyDown(event, index);
            }}
          >
            {option.icon ??
              (option.glyph !== undefined ? <Glyph name={option.glyph} size={16} /> : option.label)}
          </button>
        );
      })}
    </div>
  );
  if (!showLabel) return group;
  return (
    <span className="wavelyne-kit-field">
      <span className="wavelyne-kit-eng" aria-hidden="true">
        {label}
      </span>
      {group}
    </span>
  );
}
