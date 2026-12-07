/**
 * ⛔⛔ **A SWITCH HELD BY A HAND: PLAYED, NEVER RECORDED** — Hold to freeze (TASK-654), the one
 * copy (the gates of M12–M14: Wavelyne Echo Reverb and Wavelyne Reverb each had their own, and
 * the Reverb's wrote Freeze on and off through the panel's door, two undo steps a hold).
 *
 * Held, by the pointer or by Space or Enter, the device's switch `control` plays on; let go and
 * it plays as the project has it again.
 *
 * ⛔ **No undo step, no operation**: a hold is a performance, not an edit. It does not go through
 * the panel's door (`onParam`, one operation a press); it asks the engine to play the switch on
 * while it is held (`device_hold`), and the project is never written: Undo never meets a hold
 * nobody chose to keep, the file never saves one, and a room never hears one. The latched switch
 * (the face's own toggle) is the edit. ⚠ While the latch is on, the hold waits.
 *
 * ⚠ Let go on every way a hold can end: the pointer up, cancelled or lost; the key up; the cap
 * losing focus; the window losing focus; the face going away.
 *
 * ⛔ Held, the cap is ON — the kit's own on state (`pressed`: `aria-pressed` and its lit pip), so
 * it wears the toggles' gray, white and green like every toggle (TASK-678), never a look of its own.
 */

import { useEffect, useRef, useState, type KeyboardEvent } from 'react';

import { callBackend } from '../../lib/backend';
import type { GlyphName } from '../glyphs/geometry';
import { IconButton } from '../kit/IconButton';

/** ⛔ Tells the engine to hold (or let go of) the device's switch — never the project. */
function sendHold(track: string, device: string, control: string, held: boolean): void {
  void callBackend<boolean>('device_hold', { track, device, control, held });
}

export function HoldSwitch({
  track,
  device,
  control,
  latched,
  words,
  glyph,
  testId,
  className,
}: {
  readonly track: string;
  readonly device: string;
  /** The switch held, by its id on the device (`freeze`). */
  readonly control: string;
  /** Whether the device's own switch is on: the hold then waits. */
  readonly latched: boolean;
  /** What the cap is called, what it does, and why it waits while the latch is on. */
  readonly words: { readonly label: string; readonly hint: string; readonly latched: string };
  readonly glyph: GlyphName;
  readonly testId: string;
  /** The face's own class for a switch with its word. */
  readonly className: string;
}) {
  /** Whether this face is holding the switch (and so must let it go): for the events, and to draw. */
  const holding = useRef(false);
  const [held, setHeld] = useState(false);
  /**
   * What the last committed render was drawn for — the device a let-go is sent to. ⚠ Moved in an
   * effect, after the cleanups, so a face handed another device lets go of the one it held.
   */
  const at = useRef({ track, device, control });
  useEffect(() => {
    at.current = { track, device, control };
  });

  /** Lets go, if this face holds: the one way a hold ends. */
  const release = () => {
    if (!holding.current) return;
    holding.current = false;
    setHeld(false);
    sendHold(at.current.track, at.current.device, at.current.control, false);
  };
  const hold = () => {
    if (holding.current || latched) return;
    holding.current = true;
    setHeld(true);
    sendHold(at.current.track, at.current.device, at.current.control, true);
  };
  /** {@link release}, as the last render wrote it: for the effects, which outlive a render. */
  const letGo = useRef(release);
  useEffect(() => {
    letGo.current = release;
  });

  // ⛔ A hold never outlives its face, its device or the window's focus.
  useEffect(() => {
    const onBlur = () => letGo.current();
    window.addEventListener('blur', onBlur);
    return () => {
      window.removeEventListener('blur', onBlur);
      onBlur();
    };
  }, [track, device, control]);

  // ⚠ The latch turned on mid-hold: the cap is disabled and will hear no let-go, so let go now —
  // the latch keeps the switch on.
  useEffect(() => {
    if (latched) letGo.current();
  }, [latched]);

  const pressKey = (event: KeyboardEvent) => event.key === ' ' || event.key === 'Enter';

  return (
    <span className={`wavelyne-kit-field ${className}`}>
      <span className="wavelyne-kit-eng" aria-hidden="true">
        {words.label}
      </span>
      <IconButton
        glyph={glyph}
        label={words.label}
        description={words.hint}
        testId={testId}
        pressed={held}
        disabled={latched}
        disabledReason={words.latched}
        onPointerDown={(event) => {
          // ⚠ Captured, so a pointer that slides off the cap still lets go here.
          const cap = event.currentTarget;
          if (typeof cap.setPointerCapture === 'function') cap.setPointerCapture(event.pointerId);
          hold();
        }}
        onPointerUp={release}
        onPointerCancel={release}
        onLostPointerCapture={release}
        onBlur={release}
        onKeyDown={(event) => {
          if (!pressKey(event) || event.repeat) return;
          event.preventDefault();
          hold();
        }}
        onKeyUp={(event) => {
          if (!pressKey(event)) return;
          event.preventDefault();
          release();
        }}
      />
    </span>
  );
}
