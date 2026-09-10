/**
 * The one gesture every continuous control in Wavelyne shares.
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
 * | **Grip zone** | Grabbing near the centre is fine; the outer ring is coarse |
 * | Double-click | Back to the default |
 * | **`Alt`/`Option`-click** | Back to the default |
 * | **Wheel** | One step, `Shift` for fine |
 * | Right-click | Type a value |
 * | `↑` / `↓` | One step, `Shift` for fine, `PageUp`/`PageDown` for coarse |
 * | `Home` / `End` | Minimum / maximum |
 *
 * ## ⛔ The three from § 3.3 that are here, and the one that is not
 *
 * `build-stock-plugins-prompts.md` § 3.3 is the control standard, and this is
 * where the parts of it that are *feel* rather than drawing live.
 *
 * - **Grip zones.** Grabbing the outer ring is coarse and grabbing near the
 *   centre is fine, exactly like a real hand on a real shaft. ⚠ Discoverable
 *   through the cursor changing, or it is a secret — see `.wavelyne-knob` in
 *   `controls.css`.
 * - **Detents with resistance, not snapping.** A bipolar control resists
 *   leaving its centre: the value sticks through a few pixels of travel and
 *   then releases. ⛔ **Overridable by continuing to drag, never a hard snap** —
 *   *"a control that cannot be set to +0.3 dB because it wants 0 is broken."*
 * - **`Alt`-click as well as double-click**, because producers arrive from
 *   different tools.
 *
 * ⛔ **Inertia is deliberately NOT here, and the spec's own argument is why.**
 * § 3.3 asks for "a settle of one or two frames, so the control feels like it
 * has mass". On a *value* control that means the number keeps moving after the
 * hand has stopped — which is the same complaint the detent rule makes two
 * lines earlier: a control that will not stay where it was put cannot be set to
 * +0.3 dB. It belongs to the drawing, not to the value, and it arrives when a
 * knob's cap is drawn separately from its value.
 *
 * ⚠ **Pointer capture is on the grab** (`setPointerCapture`), so a drag that
 * leaves the panel keeps tracking — § 3.3 calls that the single most-reported
 * control bug in every DAW.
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

/**
 * ⛔ **The grip zone**: inside this fraction of the control's radius, a grab is
 * fine rather than coarse.
 *
 * ⚠ 0.45 is a little under half, which is the part of a real knob cap your
 * fingertip covers when you pinch the middle rather than the rim.
 */
const GRIP_INNER = 0.45;

/**
 * ⛔ **How far a detent resists**, in pixels of travel.
 *
 * ⚠ Twelve is about a fifth of a knob's height: enough that centre is easy to
 * find by feel, small enough that a producer who means +0.3 dB gets there
 * without noticing they pushed through anything.
 */
const DETENT_PIXELS = 12;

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
  /**
   * ⛔ **Where this control resists**, or `undefined` for one that does not.
   *
   * ⚠ A bipolar control detents at its centre; a gain from −60 to 0 has no
   * centre worth finding and passes nothing.
   */
  readonly detent?: number | undefined;
}

export interface DragValueResult {
  /** Is the pointer down on this control? Drives the readout and the dimming. */
  readonly dragging: boolean;
  /**
   * ⛔ **Is the drag in fine mode?** — `Shift`, or a grab inside the grip zone.
   *
   * ⚠ § 3.3: *"the readout gains a decimal place so the producer can see the
   * precision they just bought."* A fine mode nothing on screen reflects is a
   * fine mode nobody discovers.
   */
  readonly fine: boolean;
  readonly handlers: {
    readonly onPointerDown: (event: React.PointerEvent<HTMLElement>) => void;
    readonly onPointerMove: (event: React.PointerEvent<HTMLElement>) => void;
    readonly onPointerUp: (event: React.PointerEvent<HTMLElement>) => void;
    readonly onPointerCancel: (event: React.PointerEvent<HTMLElement>) => void;
    readonly onDoubleClick: (event: React.MouseEvent<HTMLElement>) => void;
    readonly onContextMenu: (event: React.MouseEvent<HTMLElement>) => void;
    readonly onKeyDown: (event: React.KeyboardEvent<HTMLElement>) => void;
    readonly onWheel: (event: React.WheelEvent<HTMLElement>) => void;
  };
}

/**
 * What a human typed, as a number — or `null` if it was not one.
 *
 * ⛔ `Number('')` is 0 and `Number('1e400')` is Infinity. Neither is a value
 * anybody typed on purpose, and a control that accepted them would silently set
 * a gain to zero or to nothing at all.
 *
 * ⚠ A comma is a decimal point. Most of the eighteen languages Wavelyne ships in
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

/**
 * ⛔ **Where a grab landed, as a fraction of the control's radius.**
 *
 * ⚠ Guarded at every step: a control with no layout yet — one being measured in
 * a test environment, or one mid-mount — has a zero-sized rect, and dividing by
 * it would make every grab read as fine.
 */
function gripFraction(element: HTMLElement, clientX: number, clientY: number): number {
  const box = element.getBoundingClientRect();
  const radius = Math.min(box.width, box.height) / 2;
  if (radius <= 0) return 1;
  const dx = clientX - (box.left + box.width / 2);
  const dy = clientY - (box.top + box.height / 2);
  return Math.min(1, Math.hypot(dx, dy) / radius);
}

export function useDragValue({
  value,
  min,
  max,
  defaultValue,
  step,
  onChange,
  onType,
  detent,
}: DragValueOptions): DragValueResult {
  const [dragging, setDragging] = useState(false);
  const [fine, setFine] = useState(false);
  const start = useRef<{
    y: number;
    value: number;
    /** ⛔ Set on the grab: inside the grip zone the whole drag is fine. */
    grip: boolean;
    /** Where the value stuck, and the pointer Y it stuck at. */
    held: { at: number; y: number } | null;
  } | null>(null);

  const onPointerDown = useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      // ⛔ Left button only. A right-click must reach `onContextMenu`, which is
      // where typing a value lives.
      if (event.button !== 0) return;
      event.preventDefault();
      // ⛔ § 3.3: Alt/Option-click resets, as well as double-click, "because
      // producers arrive from different tools". ⚠ Before the drag starts, or a
      // reset would be followed by a one-pixel drag away from the default.
      if (event.altKey) {
        onChange(defaultValue);
        return;
      }
      const grip = gripFraction(event.currentTarget, event.clientX, event.clientY) < GRIP_INNER;
      start.current = { y: event.clientY, value, grip, held: null };
      setDragging(true);
      setFine(grip || event.shiftKey);
      event.currentTarget.setPointerCapture(event.pointerId);
      // ⛔ § F-35: never reflow mid-drag. `uiScale` holds its recomputation
      // until every drag is up, so a control cannot change size under the hand.
      holdReflow('control');
    },
    [defaultValue, onChange, value],
  );

  const onPointerMove = useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      const from = start.current;
      if (from === null) return;
      // ⚠ Up increases. Screen Y grows downward, so the sign is inverted here
      // exactly once — doing it at each call site is how one control ends up
      // backwards.
      const travelled = from.y - event.clientY;
      const isFine = from.grip || event.shiftKey;
      setFine(isFine);
      const scale = isFine ? FINE_FACTOR : 1;
      const range = max - min;
      const raw = clamp(from.value + (travelled / PIXELS_FOR_FULL_RANGE) * range * scale, min, max);

      // ⛔ **The detent: resistance, not a snap.** Crossing it holds the value
      // there; continuing to drag past `DETENT_PIXELS` releases it and the
      // control carries on from where it stuck. A hard snap is the thing § 3.3
      // forbids by name.
      if (detent !== undefined) {
        if (from.held !== null) {
          if (Math.abs(event.clientY - from.held.y) < DETENT_PIXELS) {
            onChange(from.held.at);
            return;
          }
          from.held = null;
        } else if (Math.sign(raw - detent) !== Math.sign(value - detent) && raw !== value) {
          from.held = { at: detent, y: event.clientY };
          onChange(detent);
          return;
        }
      }
      onChange(raw);
    },
    [detent, max, min, onChange, value],
  );

  const release = useCallback((event: React.PointerEvent<HTMLElement>) => {
    start.current = null;
    setDragging(false);
    setFine(false);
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

  /**
   * ⛔ **The wheel** — § 3.3 lists it, and a trackpad user has no third hand.
   *
   * ⚠ `deltaY` is negative upward, and up increases, so the sign is inverted
   * here exactly once — the same rule the drag follows.
   */
  const onWheel = useCallback(
    (event: React.WheelEvent<HTMLElement>) => {
      if (event.deltaY === 0) return;
      const scale = event.shiftKey ? FINE_FACTOR : 1;
      const direction = event.deltaY < 0 ? 1 : -1;
      onChange(clamp(value + direction * step * scale, min, max));
    },
    [max, min, onChange, step, value],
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
    fine,
    handlers: {
      onPointerDown,
      onPointerMove,
      onPointerUp: release,
      onPointerCancel: release,
      onDoubleClick,
      onContextMenu,
      onKeyDown,
      onWheel,
    },
  };
}
