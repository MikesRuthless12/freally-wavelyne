/**
 * ⛔ **Wavelyne Reverb's momentary freeze** — TASK-654 (the register's momentary freeze: *"the
 * face's button behaviour"*, TASK-643's report; the latched Freeze is the device's). Held — by the
 * pointer, or by Space or Enter — the tail freezes; let go and it decays again. ⛔ Through the one
 * door (`onParam`, the Freeze control itself), so the engine hears exactly what the latch would
 * send. ⚠ While the latch is on, holding changes nothing, and letting go leaves it on.
 */

import { useRef, useState, type KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';

import { IconButton } from '../../kit/IconButton';

import { isOn, type Found } from './controls';

export function HoldFreeze({
  freeze,
  onParam,
}: {
  /** The device's Freeze control. */
  readonly freeze: Found;
  readonly onParam: (index: number, value: number) => void;
}) {
  const { t } = useTranslation();
  /** Whether this press froze the tail (and so lets it go): for the events, and to draw. */
  const holding = useRef(false);
  const [held, setHeld] = useState(false);
  // ⚠ On because the latch is, not because this press holds it.
  const latched = isOn(freeze.param) && !held;

  const hold = () => {
    if (holding.current || latched) return;
    holding.current = true;
    setHeld(true);
    onParam(freeze.index, 1);
  };
  const release = () => {
    if (!holding.current) return;
    holding.current = false;
    setHeld(false);
    onParam(freeze.index, 0);
  };
  const pressKey = (event: KeyboardEvent) => event.key === ' ' || event.key === 'Enter';

  return (
    <span className="wavelyne-kit-field wavelyne-m13b-switch">
      <span className="wavelyne-kit-eng" aria-hidden="true">
        {t('m13bFaces.holdFreeze')}
      </span>
      <IconButton
        glyph="pause"
        label={t('m13bFaces.holdFreeze')}
        description={t('m13bFaces.holdFreezeHint')}
        testId="reverb-hold-freeze"
        disabled={latched}
        disabledReason={t('m13bFaces.holdFreezeLatched')}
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
