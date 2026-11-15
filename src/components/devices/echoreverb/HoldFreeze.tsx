/**
 * ⛔⛔ **WAVELYNE ECHO REVERB'S HOLD-TO-FREEZE** — TASK-654: a live performance control. Held — by
 * the pointer, or by Space or Enter — the tail freezes; let go and it decays again.
 *
 * ⛔ **No undo step, no operation**: a hold is a performance, not an edit. It does not go through
 * the panel's door (`onParam`, one operation a press); it asks the engine to play Freeze while it
 * is held (`echo_reverb_hold`), and the project is never written — so Undo never meets a freeze
 * nobody chose to keep, the file never saves one, and a room never hears one. The latched Freeze
 * (the head's toggle) is the edit. ⚠ While the latch is on, the hold waits.
 *
 * ⚠ Let go on every way a hold can end: the pointer up, cancelled or lost; the key up; the cap
 * losing focus; the window losing focus; the face going away.
 *
 * ⛔ Held, the cap is ON — the kit's own on state (`pressed`: `aria-pressed` and its lit pip), so
 * it wears the toggles' gray, white and green like every toggle (TASK-678), never a look of its own.
 */

import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';

import { callBackend } from '../../../lib/backend';
import { IconButton } from '../../kit/IconButton';

/** ⛔ Tells the engine to hold (or let go of) the device's Freeze — never the project. */
function sendHold(track: string, device: string, held: boolean): void {
  void callBackend<boolean>('echo_reverb_hold', { track, device, held });
}

export function HoldFreeze({
  track,
  device,
  latched,
}: {
  readonly track: string;
  readonly device: string;
  /** Whether the device's own Freeze is on: the hold then waits. */
  readonly latched: boolean;
}) {
  const { t } = useTranslation();
  /** Whether this face is holding the tail (and so must let it go): for the events, and to draw. */
  const holding = useRef(false);
  const [held, setHeld] = useState(false);
  /**
   * What the last committed render was drawn for — the device a let-go is sent to. ⚠ Moved in an
   * effect, after the cleanups, so a face handed another device lets go of the one it held.
   */
  const at = useRef({ track, device });
  useEffect(() => {
    at.current = { track, device };
  });

  const release = () => {
    if (!holding.current) return;
    holding.current = false;
    setHeld(false);
    sendHold(at.current.track, at.current.device, false);
  };
  const hold = () => {
    if (holding.current || latched) return;
    holding.current = true;
    setHeld(true);
    sendHold(at.current.track, at.current.device, true);
  };

  // ⛔ A hold never outlives its face, its device or the window's focus.
  useEffect(() => {
    const onBlur = () => {
      if (!holding.current) return;
      holding.current = false;
      setHeld(false);
      sendHold(at.current.track, at.current.device, false);
    };
    window.addEventListener('blur', onBlur);
    return () => {
      window.removeEventListener('blur', onBlur);
      onBlur();
    };
  }, [track, device]);

  // ⚠ The latch turned on mid-hold: the cap is disabled and will hear no let-go, so let go now —
  // the latch keeps the tail frozen.
  useEffect(() => {
    if (!latched || !holding.current) return;
    holding.current = false;
    setHeld(false);
    sendHold(at.current.track, at.current.device, false);
  }, [latched]);

  const pressKey = (event: KeyboardEvent) => event.key === ' ' || event.key === 'Enter';

  return (
    <span className="wavelyne-kit-field wavelyne-echoreverb-switch">
      <span className="wavelyne-kit-eng" aria-hidden="true">
        {t('echoReverbFace.holdFreeze')}
      </span>
      <IconButton
        glyph="pause"
        label={t('echoReverbFace.holdFreeze')}
        description={t('echoReverbFace.holdFreezeHint')}
        testId="echo-reverb-hold-freeze"
        pressed={held}
        disabled={latched}
        disabledReason={t('echoReverbFace.holdFreezeLatched')}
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
