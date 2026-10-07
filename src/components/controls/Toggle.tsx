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
 */

import { useTranslation } from 'react-i18next';

export function Toggle({
  label,
  description,
  checked,
  onChange,
  disabled = false,
  testId,
}: {
  label: string;
  /** The line under the label. Optional, and it is where the *why* goes. */
  description?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  testId?: string;
}) {
  const { t } = useTranslation();
  return (
    <label className="wavelyne-toggle-row">
      <span className="wavelyne-toggle-text">
        <span className="wavelyne-toggle-label">{label}</span>
        {description !== undefined && (
          <span className="wavelyne-toggle-description">{description}</span>
        )}
      </span>

      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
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
