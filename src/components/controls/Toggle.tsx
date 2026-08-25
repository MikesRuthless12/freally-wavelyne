/**
 * The toggle — a switch with a label, used everywhere a setting is on or off.
 *
 * ⛔ **A real `<button>` with `aria-pressed`**, not a styled `<div>` and not a
 * checkbox pretending to be a switch. It gets keyboard activation, focus and
 * the right announcement for free, and every one of those has to be
 * reimplemented — badly — by anything else.
 *
 * ⛔ **Not colour alone.** On and off differ in the knob's *position* as well as
 * in the track's colour, which is what makes a switch readable to somebody who
 * cannot separate the two hues.
 */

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
  return (
    <label className="ronin-toggle-row">
      <span className="ronin-toggle-text">
        <span className="ronin-toggle-label">{label}</span>
        {description !== undefined && (
          <span className="ronin-toggle-description">{description}</span>
        )}
      </span>

      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
        disabled={disabled}
        data-testid={testId}
        className="ronin-toggle"
        onClick={() => {
          onChange(!checked);
        }}
      >
        <span className="ronin-toggle-knob" aria-hidden="true" />
      </button>
    </label>
  );
}
