/**
 * The toggle — a switch with a label, used everywhere a setting is on or off.
 *
 * ⛔ **A real `<button>` with `role="switch"` and `aria-checked`**, not a
 * styled `<div>` and not a checkbox pretending to be a switch. It gets keyboard activation, focus and
 * the right announcement for free, and every one of those has to be
 * reimplemented — badly — by anything else.
 *
 * ⛔ **Not colour alone.** On and off differ in the knob's *position* and in the
 * word pressed into the free side as well as in the track's colour, which is
 * what makes a switch readable to somebody who cannot separate the two hues.
 *
 * ⛔⛔ **Drawn as Freally Flipcopy's switch** (owner, 2026-10-06: the same
 * Blender-rendered controls in every Freally app): the pill track, on and off,
 * and the round knob with its shadow are the playbook's renders
 * (`--hw-art-switch_*`); the word is the page's, so it is said in every
 * language. ⚠ A picture of a physical object: on is to the right in every
 * language, as the fader's scale stays on its left.
 *
 * ⛔⛔ **The *why* is said WITH the switch** (DoD review, 2026-10-09). The
 * switch is named by `aria-label`, so the description beside it was a sibling
 * nothing pointed at: a screen reader heard "Include the room code, switch,
 * off" and never that the code is a password, and a dimmed switch never said
 * why. Both the drawn description and the undrawn `hint` are the switch's
 * `aria-describedby`.
 */

import { useId } from 'react';
import { useTranslation } from 'react-i18next';

export function Toggle({
  label,
  description,
  hint,
  checked,
  onChange,
  disabled = false,
  testId,
}: {
  label: string;
  /** The line under the label. Optional, and it is where the *why* goes. */
  description?: string;
  /**
   * ⛔ **The *why*, for a switch with no room to draw it** — a toolbar's, like
   * the piano roll's scale lock. Never drawn: said to a screen reader as the
   * switch's description, and shown to the pointer as the row's tooltip.
   */
  hint?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  testId?: string;
}) {
  const { t } = useTranslation();
  const id = useId();
  const descriptionId = description === undefined ? undefined : `${id}-description`;
  const hintId = hint === undefined ? undefined : `${id}-hint`;
  // ⚠ The drawn line first, then the hint: the order a sighted reader meets them.
  const describedBy = [descriptionId, hintId].filter((part) => part !== undefined).join(' ');
  return (
    <label className="wavelyne-toggle-row" title={hint}>
      <span className="wavelyne-toggle-text">
        <span className="wavelyne-toggle-label">{label}</span>
        {description !== undefined && (
          <span id={descriptionId} className="wavelyne-toggle-description">
            {description}
          </span>
        )}
        {hint !== undefined && (
          <span id={hintId} className="wavelyne-visually-hidden">
            {hint}
          </span>
        )}
      </span>

      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
        aria-describedby={describedBy === '' ? undefined : describedBy}
        disabled={disabled}
        data-testid={testId}
        className="wavelyne-toggle"
        onClick={() => {
          onChange(!checked);
        }}
      >
        <span className="wavelyne-toggle-body" aria-hidden="true">
          {/* both words laid in one place, one shown: the pill is as wide as
              the longer, so turning it never moves anything beside it */}
          <span className="wavelyne-toggle-words">
            <span className="wavelyne-toggle-word" data-shown={checked}>
              {t('controls.on')}
            </span>
            <span className="wavelyne-toggle-word" data-shown={!checked}>
              {t('controls.off')}
            </span>
          </span>
          <span className="wavelyne-toggle-knob" />
        </span>
      </button>
    </label>
  );
}
