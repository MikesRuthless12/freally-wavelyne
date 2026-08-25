/**
 * The one gesture every continuous control in Ronin shares.
 *
 * ⛔ **One implementation.** `product-vision.md` § Component philosophy: *"Every
 * knob is the same knob. One `Knob` component, one gesture."* The Fader is the
 * same gesture on a different drawing, so it is the same hook — two hand-rolled
 * drag handlers is how two controls in the same rack start behaving differently
 * under `Shift`.
 *
 * The gesture, in full:
 *
 * | Input | Result |
 * |---|---|
 * | Vertical drag | Change the value. Up increases, always, on both controls |
 * | `Shift`-drag | Fine — a quarter of the travel per pixel |
 * | Double-click | Back to the default |
 * | Right-click | Type a value |
 * | `↑` / `↓` | One step, `Shift` for fine, `PageUp`/`PageDown` for coarse |
 * | `Home` / `End` | Minimum / maximum |
 *
 * ⚠ **Vertical, even for a horizontal fader.** Every DAW does this and the
 * reason is Fitts's law upside down: a fader's travel is 120 px and a screen is
 * 1000, so binding the value to absolute pointer position makes the whole range
 * reachable in one flick and impossible to set precisely. Relative vertical
 * movement gives unlimited travel in a fixed space.
 *
 * ⚠ **`.tsx`, not `.ts`.** Typing a value is the last row of the table above,
 * so the editor element belongs to the gesture rather than to each control —
 * which means this module renders something.
 *
 * ⚠ **`Ctrl`/`Cmd`-drag to assign automation is deliberately absent.** § F-35's
 * knob spec lists it, and there is no automation to assign until Phase 5 — a
 * prop nobody passes is exactly the decorative parameter TRAP 8 is about. It
 * arrives with the lane it writes to.
 */

import { useCallback, useId, useRef, useState } from 'react';

import { holdReflow, releaseReflow } from '../../lib/uiScale';

import { TypedValue } from './TypedValue';

/** How much of the range one pixel of drag is worth. */
const PIXELS_FOR_FULL_RANGE = 200;

/** ⚠ `Shift` is a quarter, not a tenth: a tenth needs 2000 px of travel for a full sweep. */
const FINE_FACTOR = 0.25;

export interface DragValueOptions {
  /** Names the control to a screen reader, and labels the typed editor. */
  readonly label: string;
  readonly value: number;
  readonly min: number;
  readonly max: number;
  /** Where a double-click puts it. */
  readonly defaultValue: number;
  /** One arrow-key press, in value units. */
  readonly step: number;
  readonly onChange: (value: number) => void;
  /** Opens the typed-value editor. */
  readonly onType: () => void;
}

export interface DragValueResult {
  /** Is the pointer down on this control? Drives the readout and the dimming. */
  readonly dragging: boolean;
  readonly handlers: {
    readonly onPointerDown: (event: React.PointerEvent<HTMLElement>) => void;
    readonly onPointerMove: (event: React.PointerEvent<HTMLElement>) => void;
    readonly onPointerUp: (event: React.PointerEvent<HTMLElement>) => void;
    readonly onPointerCancel: (event: React.PointerEvent<HTMLElement>) => void;
    readonly onDoubleClick: (event: React.MouseEvent<HTMLElement>) => void;
    readonly onContextMenu: (event: React.MouseEvent<HTMLElement>) => void;
    readonly onKeyDown: (event: React.KeyboardEvent<HTMLElement>) => void;
  };
}

/**
 * What a human typed, as a number — or `null` if it was not one.
 *
 * ⛔ `Number('')` is 0 and `Number('1e400')` is Infinity. Neither is a value
 * anybody typed on purpose, and a control that accepted them would silently set
 * a gain to zero or to nothing at all.
 *
 * ⚠ A comma is a decimal point. Most of the eighteen languages Ronin ships in
 * write `0,5`, and rejecting it would make the typed editor useless in them.
 */
export function parseTyped(text: string): number | null {
  const parsed = Number(text.trim().replace(',', '.'));
  if (text.trim() === '' || !Number.isFinite(parsed)) return null;
  return parsed;
}

/** Keeps a value inside its range. */
export const clamp = (value: number, min: number, max: number): number =>
  Math.min(max, Math.max(min, value));

/** What a control needs from the gesture, on top of the raw drag. */
export interface ValueControlResult extends DragValueResult {
  /** For `aria-describedby` on the control and `id` on its readout. */
  readonly id: string;
  /** Where the value sits in its range, 0 to 1. Drives every drawing. */
  readonly fraction: number;
  /** The typed-value editor, or `null` when nobody has right-clicked. */
  readonly editor: React.ReactNode;
}

/**
 * The gesture, whole — the drag, the fraction, and the typed-value editor.
 *
 * ⛔ **The editor is here and not at the call site.** `useDragValue` already
 * owns right-click-to-type; leaving the state it opens, the element it opens,
 * and the clamp on the way back out to each control is leaving the last third
 * of one gesture to be written twice. That is the same failure the hook exists
 * to prevent, one row further down its own table.
 *
 * A control that uses this keeps only its drawing.
 */
export function useValueControl(options: Omit<DragValueOptions, 'onType'>): ValueControlResult {
  const { value, min, max, onChange } = options;
  const [typing, setTyping] = useState(false);
  const id = useId();

  const drag = useDragValue({
    ...options,
    onType: () => {
      setTyping(true);
    },
  });

  return {
    ...drag,
    id,
    // ⚠ Guarded: a control with `min === max` is degenerate but real — a
    // single-valued parameter — and dividing by its range is `NaN`, which
    // reaches the DOM as a broken `height` and an empty knob.
    fraction: max === min ? 0 : clamp((value - min) / (max - min), 0, 1),
    editor: typing ? (
      <TypedValue
        label={options.label}
        value={value}
        onCommit={(next) => {
          // ⛔ Clamped here, because `TypedValue` deliberately does not know the
          // range — somebody can type 400 into a −60…0 dB field.
          onChange(clamp(next, min, max));
          setTyping(false);
        }}
        onCancel={() => {
          setTyping(false);
        }}
      />
    ) : null,
  };
}

export function useDragValue({
  value,
  min,
  max,
  defaultValue,
  step,
  onChange,
  onType,
}: DragValueOptions): DragValueResult {
  const [dragging, setDragging] = useState(false);
  const start = useRef<{ y: number; value: number } | null>(null);

  const onPointerDown = useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      // ⛔ Left button only. A right-click must reach `onContextMenu`, which is
      // where typing a value lives.
      if (event.button !== 0) return;
      event.preventDefault();
      start.current = { y: event.clientY, value };
      setDragging(true);
      event.currentTarget.setPointerCapture(event.pointerId);
      // ⛔ § F-35: never reflow mid-drag. `uiScale` holds its recomputation
      // until every drag is up, so a control cannot change size under the hand.
      holdReflow('control');
    },
    [value],
  );

  const onPointerMove = useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      const from = start.current;
      if (from === null) return;
      // ⚠ Up increases. Screen Y grows downward, so the sign is inverted here
      // exactly once — doing it at each call site is how one control ends up
      // backwards.
      const travelled = from.y - event.clientY;
      const scale = event.shiftKey ? FINE_FACTOR : 1;
      const range = max - min;
      onChange(clamp(from.value + (travelled / PIXELS_FOR_FULL_RANGE) * range * scale, min, max));
    },
    [max, min, onChange],
  );

  const release = useCallback((event: React.PointerEvent<HTMLElement>) => {
    start.current = null;
    setDragging(false);
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
    releaseReflow();
  }, []);

  const onDoubleClick = useCallback(
    (event: React.MouseEvent<HTMLElement>) => {
      event.preventDefault();
      onChange(defaultValue);
    },
    [defaultValue, onChange],
  );

  const onContextMenu = useCallback(
    (event: React.MouseEvent<HTMLElement>) => {
      // ⛔ `preventDefault` so the webview's own menu does not open over the
      // editor we are about to show.
      event.preventDefault();
      onType();
    },
    [onType],
  );

  const onKeyDown = useCallback(
    (event: React.KeyboardEvent<HTMLElement>) => {
      const coarse = (max - min) / 10;
      const fine = step * FINE_FACTOR;
      const moves: Record<string, number> = {
        ArrowUp: event.shiftKey ? fine : step,
        ArrowRight: event.shiftKey ? fine : step,
        ArrowDown: -(event.shiftKey ? fine : step),
        ArrowLeft: -(event.shiftKey ? fine : step),
        PageUp: coarse,
        PageDown: -coarse,
      };
      const move = moves[event.key];
      if (move !== undefined) {
        event.preventDefault();
        onChange(clamp(value + move, min, max));
        return;
      }
      if (event.key === 'Home') {
        event.preventDefault();
        onChange(min);
        return;
      }
      if (event.key === 'End') {
        event.preventDefault();
        onChange(max);
      }
    },
    [max, min, onChange, step, value],
  );

  return {
    dragging,
    handlers: {
      onPointerDown,
      onPointerMove,
      onPointerUp: release,
      onPointerCancel: release,
      onDoubleClick,
      onContextMenu,
      onKeyDown,
    },
  };
}
