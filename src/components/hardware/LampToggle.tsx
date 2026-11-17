/**
 * ⛔⛔ **THE LIGHT THAT SWITCHES A DEVICE** — the owner, 2026-11-17, on Ableton's device title bar:
 * *"you should just have to click the light to turn on and off the plugin … just like Ableton's"*.
 *
 * ▶ A device's switch was the playbook's square toggle key with an LED window (2026-10-06). It is
 * the light itself now: the fleet hardware set's rendered lamp (`Freally/blender/fader.py`,
 * `lamp_*`, synced by `art:fader`), lit green while the device is on and smoked while it is off,
 * and a press anywhere on it switches it. The same light on a device's card, its group's bar and
 * its open face: one dot means one thing in the rack.
 *
 * ⚠ A real `<button>` with `aria-pressed` and a label: lit against smoked is a look a screen reader
 * cannot see (§ 9), and this is the one control that switches the device. Its box is the hit
 * target's (§ F-35), the lamp drawn in the middle of it.
 */
import type { ButtonHTMLAttributes } from 'react';

export function LampToggle({
  on,
  label,
  ...rest
}: Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'className' | 'children'> & {
  on: boolean;
  label: string;
}) {
  return (
    <button
      type="button"
      // ⚠ A caller's `data-testid`, `title` and handlers arrive here.
      {...rest}
      className="wavelyne-lamp-toggle"
      aria-pressed={on}
      aria-label={label}
    >
      <span className="wavelyne-lamp-toggle-lamp" aria-hidden="true" />
    </button>
  );
}
