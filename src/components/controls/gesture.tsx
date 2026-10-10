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

import { useCallback, useEffect, useId, useRef, useState } from 'react';

import { holdReflow, releaseReflow } from '../../lib/uiScale';

import { TypedValue, type ClosedBy } from './TypedValue';

/** How much of the range one pixel of drag is worth. */
const PIXELS_FOR_FULL_RANGE = 200;

/** ⚠ `Shift` is a quarter, not a tenth: a tenth needs 2000 px of travel for a full sweep. */
const FINE_FACTOR = 0.25;

/** How long a turn from the keyboard or the wheel counts as turning — see `turned`. */
const TURNED_MS = 1000;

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
   * ⛔ **Did the keyboard or the wheel just turn it?** True for about a second
   * after each such turn, renewed by the next.
   *
   * ▶ A captioned knob shows its name at rest and its value "while it turns",
   * and turning meant only a drag: a producer on the arrows or the wheel read
   * "Pan" and never the value (DoD review, 2026-10-09). ⚠ A time rather than
   * focus, because the wheel turns a knob nobody has focused, and a knob that
   * merely has focus is not being turned.
   */
  readonly turned: boolean;
  /**
   * ⛔ **Is the drag in fine mode?** — `Shift`, or a grab inside the grip zone.
   *
   * ⚠ § 3.3: *"the readout gains a decimal place so the producer can see the
   * precision they just bought."* A fine mode nothing on screen reflects is a
   * fine mode nobody discovers.
   */
  readonly fine: boolean;
  /** Puts the keyboard back on the control — see `useValueControl`'s editor. */
  readonly focus: () => void;
  readonly handlers: {
    /**
     * ⛔ **The wheel is a native listener on this element, not `onWheel`.**
     * React attaches `wheel` PASSIVELY at the root, where `preventDefault` is
     * ignored — so turning a knob in the device rack scrolled the rack under
     * it. The ref is how the gesture reaches the element to listen properly.
     */
    readonly ref: (element: HTMLElement | null) => void;
    readonly onPointerDown: (event: React.PointerEvent<HTMLElement>) => void;
    readonly onPointerMove: (event: React.PointerEvent<HTMLElement>) => void;
    readonly onPointerUp: (event: React.PointerEvent<HTMLElement>) => void;
    readonly onPointerCancel: (event: React.PointerEvent<HTMLElement>) => void;
    readonly onLostPointerCapture: (event: React.PointerEvent<HTMLElement>) => void;
    readonly onDoubleClick: (event: React.MouseEvent<HTMLElement>) => void;
    readonly onContextMenu: (event: React.MouseEvent<HTMLElement>) => void;
    readonly onKeyDown: (event: React.KeyboardEvent<HTMLElement>) => void;
  };
}

/**
 * ⛔⛔ **What a typed number MEANS, for a control whose value is not what its
 * readout shows** — CRB6.
 *
 * ▶ A device knob's value is TRAVEL, 0…1, and the typed editor committed what
 * was typed straight into it: a producer typing `6` for +6 dB got the top of
 * the range, clamped, every time. The mixer's pan is −1…+1 and reads `R50`, so
 * typing `50` gave R100.
 *
 * ⚠ **Left out, the value IS the readout's number** — a fader in dB, a knob in
 * Hz — and the editor behaves exactly as it always has.
 */
export interface TypedUnits {
  /** The control's value as the number its readout shows — what the editor opens with. */
  readonly toTyped: (value: number) => number;
  /** A number typed in those units, back to the control's value. */
  readonly fromTyped: (typed: number) => number;
  /**
   * ⚠ The readout's own spelling — `L50`, `C` — read before the plain-number
   * rule, in TYPED units. `null` for text it does not recognise.
   */
  readonly parse?: ((text: string) => number | null) | undefined;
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
export function useValueControl(
  options: Omit<DragValueOptions, 'onType'> & {
    /** What a typed number means — see `TypedUnits`. Left out, it is the value. */
    readonly typed?: TypedUnits | undefined;
  },
): ValueControlResult {
  const { value, min, max, onChange, typed } = options;
  const [typing, setTyping] = useState(false);
  const id = useId();
  /** ⛔ Did the editor close on a KEY? Only then does the keyboard come back here. */
  const focusBack = useRef(false);

  const drag = useDragValue({
    ...options,
    onType: () => {
      setTyping(true);
    },
  });

  const close = (closedBy: ClosedBy) => {
    focusBack.current = closedBy === 'key';
    setTyping(false);
  };

  // ⛔ **The keyboard goes back to the control** once the editor is gone. It
  // took focus to be typed into, and closing it with Enter or Escape dropped
  // focus on `<body>` — the next arrow press moved nothing and the producer's
  // place in the rack was lost. ⚠ After the unmount, not in the key handler:
  // focusing the control while the field is still there blurs the field, and
  // its blur is a second commit. ⚠ Never after a BLUR commit — focus is already
  // wherever the producer clicked.
  const { focus } = drag;
  useEffect(() => {
    if (typing || !focusBack.current) return;
    focusBack.current = false;
    focus();
  }, [focus, typing]);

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
        // ⛔ In the units the readout shows — see `TypedUnits`.
        value={typed === undefined ? value : typed.toTyped(value)}
        parse={typed?.parse}
        onCommit={(next, closedBy) => {
          // ⛔ Clamped here, because `TypedValue` deliberately does not know the
          // range — somebody can type 400 into a −60…0 dB field. ⚠ And AFTER
          // the conversion, because the range is the value's, not the readout's.
          onChange(clamp(typed === undefined ? next : typed.fromTyped(next), min, max));
          close(closedBy);
        }}
        onCancel={close}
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
  const [turned, setTurned] = useState(false);
  const turnedTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  /** ⚠ Marks a turn from the keyboard or the wheel — see `turned`. */
  const turn = useCallback(() => {
    setTurned(true);
    clearTimeout(turnedTimer.current);
    turnedTimer.current = setTimeout(() => {
      setTurned(false);
    }, TURNED_MS);
  }, []);
  useEffect(() => {
    // ⚠ The ref itself, not its `current`: the cleanup clears whichever timer
    // is running when the control unmounts.
    const timer = turnedTimer;
    return () => {
      clearTimeout(timer.current);
    };
  }, []);
  const start = useRef<{
    /** Where the drag is measured from. ⚠ Re-based when a detent lets go. */
    y: number;
    value: number;
    /** ⛔ Set on the grab: inside the grip zone the whole drag is fine. */
    grip: boolean;
    /** The pointer Y the value stuck at the detent, or `null` when it is not stuck. */
    held: number | null;
    /**
     * ⚠ The last value THIS DRAG sent. The crossing test reads this and not the
     * `value` prop, which lags a backend round trip behind the hand.
     */
    last: number;
    /** ⚠ Has it already pushed out of the detent once? Then sitting on it is not "leaving the centre". */
    released: boolean;
  } | null>(null);

  /**
   * ⛔ **Does THIS control hold the reflow?** — CRB11.
   *
   * ▶ The hold was released on `pointerup` and `pointercancel` only, and every
   * release took one off the shared count whether this control had put one on
   * or not. So a control unmounted mid-drag never released its hold — `uiScale`
   * then deferred every rescale of the window for the rest of the session —
   * while a stray `pointerup` (the one after an Alt-click reset, or the
   * `lostpointercapture` a real browser fires straight after it) took away a
   * hold another control's drag still needed. ⚠ A stable object, so the
   * unmount cleanup below reads the live flag.
   */
  const reflow = useRef({ held: false });

  const letGo = useCallback(() => {
    if (!reflow.current.held) return;
    reflow.current.held = false;
    releaseReflow();
  }, []);

  useEffect(() => {
    const hold = reflow.current;
    return () => {
      if (!hold.held) return;
      hold.held = false;
      releaseReflow();
    };
  }, []);

  /** The element the handlers are spread on — for the wheel and for focus. */
  const node = useRef<HTMLElement | null>(null);
  const ref = useCallback((element: HTMLElement | null) => {
    node.current = element;
  }, []);
  const focus = useCallback(() => {
    node.current?.focus();
  }, []);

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
      start.current = { y: event.clientY, value, grip, held: null, last: value, released: false };
      setDragging(true);
      setFine(grip || event.shiftKey);
      event.currentTarget.setPointerCapture(event.pointerId);
      // ⛔ § F-35: never reflow mid-drag. `uiScale` holds its recomputation
      // until every drag is up, so a control cannot change size under the hand.
      // ⚠ Once per control: a second press without an up must not count twice.
      if (!reflow.current.held) {
        reflow.current.held = true;
        holdReflow('control');
      }
    },
    [defaultValue, onChange, value],
  );

  const onPointerMove = useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      const from = start.current;
      if (from === null) return;
      const isFine = from.grip || event.shiftKey;
      setFine(isFine);
      const perPixel = ((max - min) / PIXELS_FOR_FULL_RANGE) * (isFine ? FINE_FACTOR : 1);
      const send = (next: number) => {
        from.last = next;
        onChange(next);
      };

      // ⛔ **The detent: resistance, not a snap.** Crossing it holds the value
      // there; continuing to drag past `DETENT_PIXELS` releases it and the
      // control carries on from where it stuck. A hard snap is the thing § 3.3
      // forbids by name.
      if (detent !== undefined && from.held !== null) {
        const pulled = from.held - event.clientY;
        if (Math.abs(pulled) < DETENT_PIXELS) {
          send(detent);
          return;
        }
        // ⛔ **Carry on FROM the detent, not from the grab.** The released
        // value used to be worked out from where the drag began, so every pixel
        // the detent had swallowed arrived at once: on a ±12 dB knob, one pixel
        // past the resistance jumped it from 0 to +1.76 dB. Re-based at the edge
        // of the resistance, the first pixel through is one pixel's worth.
        from.y = from.held - Math.sign(pulled) * DETENT_PIXELS;
        from.value = detent;
        from.held = null;
        from.released = true;
      }

      // ⚠ Up increases. Screen Y grows downward, so the sign is inverted here
      // exactly once — doing it at each call site is how one control ends up
      // backwards.
      const raw = clamp(from.value + (from.y - event.clientY) * perPixel, min, max);

      if (detent !== undefined) {
        const crossed =
          (from.last < detent && raw >= detent) || (from.last > detent && raw <= detent);
        // ⚠ A grab AT the centre resists leaving it — but only until it has
        // pushed through once, or a release that lands exactly on the detent
        // would catch again on the very next pixel, for ever.
        const leaving = from.last === detent && raw !== detent && !from.released;
        if (crossed || leaving) {
          from.held = leaving ? from.y : event.clientY;
          send(detent);
          return;
        }
      }
      send(raw);
    },
    [detent, max, min, onChange],
  );

  const release = useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      start.current = null;
      setDragging(false);
      setFine(false);
      if (event.currentTarget.hasPointerCapture(event.pointerId)) {
        event.currentTarget.releasePointerCapture(event.pointerId);
      }
      // ⛔ Only a hold THIS control took — see `reflow` above.
      letGo();
    },
    [letGo],
  );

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
   *
   * ⛔⛔ **A native, NON-passive listener on the control.** React's `onWheel`
   * is passive, so nothing it did could stop the page: turning a knob in the
   * device rack scrolled the rack under the pointer. ⛔ And Chromium delivers
   * `Shift`+wheel as a HORIZONTAL scroll — `deltaY` 0, the notch in `deltaX` —
   * so fine mode never adjusted anything and only scrolled the rack sideways.
   * ⚠ Prevented only when the control takes the gesture; a plain sideways
   * scroll carries on to the page. At the end of the range it is still the
   * control's gesture, so the rack does not lurch under a hand still turning.
   */
  useEffect(() => {
    const element = node.current;
    if (element === null) return undefined;
    const onWheel = (event: WheelEvent) => {
      const delta = event.deltaY !== 0 ? event.deltaY : event.shiftKey ? event.deltaX : 0;
      if (delta === 0) return;
      event.preventDefault();
      const scale = event.shiftKey ? FINE_FACTOR : 1;
      const direction = delta < 0 ? 1 : -1;
      onChange(clamp(value + direction * step * scale, min, max));
      turn();
    };
    element.addEventListener('wheel', onWheel, { passive: false });
    return () => {
      element.removeEventListener('wheel', onWheel);
    };
  }, [max, min, onChange, step, turn, value]);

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
        turn();
        return;
      }
      if (event.key === 'Home') {
        event.preventDefault();
        onChange(min);
        turn();
        return;
      }
      if (event.key === 'End') {
        event.preventDefault();
        onChange(max);
        turn();
      }
    },
    [max, min, onChange, step, turn, value],
  );

  return {
    dragging,
    turned,
    fine,
    focus,
    handlers: {
      ref,
      onPointerDown,
      onPointerMove,
      onPointerUp: release,
      onPointerCancel: release,
      // ⛔ CRB11: a capture taken away — the window losing focus mid-drag, the
      // element hidden — ends the drag as surely as a pointer-up does.
      onLostPointerCapture: release,
      onDoubleClick,
      onContextMenu,
      onKeyDown,
    },
  };
}
