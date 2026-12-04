/**
 * ⛔⛔ **ONE SHELL, EVERY DEVICE** — `build-stock-plugins-prompts.md` § 3.1.
 *
 * ▶ *"One shell, 75 devices, so they read as a family — the single thing that
 * decides whether the set looks designed or assembled."* A device that drew its
 * own chassis would be the first of seventy-five that each look slightly
 * different, and nobody would be able to say when it happened.
 *
 * ## What is on it, top to bottom
 *
 * - **Chassis** — one surface, one radius, one border, a background that is a
 *   *token*. ⛔ No noise texture, no brushed-metal bitmap, no screws: § 3.0's
 *   resolution is *realistic in behaviour, modern in form*.
 * - **Header** — one dot and the name. Fixed height, identical on all
 *   seventy-five. ⛔ **The dot IS the bypass**, and there is no second control
 *   for it. ▶ Owner, 2026-09-05: *"i do not need a 'Bypass' button or label, and
 *   i just need the one dot on the top left which enables it to turn on and off
 *   when you click the dot for the bypass and the dot either fills in when it is
 *   on or is hollow when it is bypassing."* ⚠ The card said the same thing twice
 *   and so did this header; the owner asked for one dot, not one dot and a word.
 * - **Body** — the device's own controls, on § 3.4's grid.
 * - **Footer** — ⛔ **only where the device has something honest to report.**
 *   § 3.1: *"a device with a latency shows it. Hiding it in a manual is how a
 *   producer discovers their drums are late."*
 *
 * ⛔ **The chassis is `position: relative` and every layer inside it is
 * positioned.** `build-prompts-guide.md` records `.stage__error` sitting
 * invisible behind an FX layer for a whole phase because it was a static
 * sibling of an `inset: 0` element. Seventy-five panels with canvas layers is
 * that trap seventy-five times, so it is settled here once.
 */

import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import { LampToggle } from '../hardware/LampToggle';

export interface DeviceShellProps {
  /** What it is called. */
  readonly name: string;
  /** Plain English, for the header's title attribute. */
  readonly whatItIs: string;
  /** Whether it is switched on. */
  readonly enabled: boolean;
  /** ⛔ Bypass, which is not remove — the device stays loaded and stays late. */
  readonly onBypass: (enabled: boolean) => void;
  /** Its declared delay, in frames. ⚠ Shown when it is not zero. */
  readonly latencySamples: number;
  /**
   * The same delay in milliseconds.
   *
   * ⚠ **Computed by the backend, not divided here.** A rate of zero — a panel
   * drawn before any audio device has opened — is an ordinary state, and this
   * file dividing by it would print `Infinity ms`.
   */
  readonly latencyMs: number;
  /** The device's own controls. */
  readonly children: ReactNode;
  readonly testId?: string;
  /**
   * ⛔ **How much room this device asked for** — TASK-101, `Face::width`.
   *
   * ⚠ A data attribute rather than a style: the sizes are tokens, so a theme
   * or a rack layout can change what *compact* means without touching a
   * component. ⚠ `undefined` is the ordinary width — what a hosted plugin's
   * panel gets, because Wavelyne has no declaration for a stranger's controls.
   */
  readonly width?: string | undefined;
}

export function DeviceShell({
  name,
  whatItIs,
  enabled,
  onBypass,
  latencySamples,
  latencyMs,
  children,
  testId,
  width,
}: DeviceShellProps) {
  const { t } = useTranslation();

  return (
    <section
      className="wavelyne-device"
      data-enabled={enabled}
      /* ⛔ **The width the DEVICE declared** — TASK-101, `Face::width`. A
         token drives what each one means, so a theme can change the sizes
         without touching a component. */
      data-width={width}
      data-testid={testId}
      aria-label={name}
    >
      <header className="wavelyne-device-header">
        {/* ⛔⛔ **ONE DOT, TOP LEFT, AND IT IS THE SWITCH** — owner, 2026-09-05.
            ⚠ **It used to be an `aria-hidden` `<span>` beside a `Bypass`
            button**: a picture of the state next to the control for it. The
            owner asked for the picture to BE the control, so the span became a
            real `<button>` — the same `.wavelyne-device-power` the card and the
            group bar draw, so one dot means one thing everywhere in the rack.

            ⛔ **`aria-pressed` and a label, because filled-against-hollow is a
            shape.** § 9 forbids meaning by appearance alone, and this is now the
            only way to bypass a device from its open panel — a styled span would
            have put it out of reach of a keyboard entirely.

            ⚠ It is a state, not an animation: § 3.6, *"no motion on the
            audio-critical readouts"*.

            ⚠ **The tooltip is the sentence the removed button carried** — why a
            bypass is not a remove: the device stays loaded and its delay stays
            compensated, so nothing else on the track moves (§ F-34).

            ⛔⛔ **The dot is the light itself now** (the owner, 2026-11-17: *"you
            should just have to click the light to turn on and off the plugin …
            just like Ableton's"*) — the set's lamp the card and the group bar
            draw, with no legend of its own. */}
        <LampToggle
          on={enabled}
          label={enabled ? t('devices.switchOff') : t('devices.switchOn')}
          data-testid="device-power"
          data-on={enabled ? 'true' : 'false'}
          title={t('devices.bypassWhy')}
          onClick={() => onBypass(!enabled)}
        />
        <h3 className="wavelyne-device-name" title={whatItIs}>
          {name}
        </h3>
      </header>

      <div className="wavelyne-device-body">{children}</div>

      {/* ⛔ Only when there is something honest to report. A footer that said
          "0 samples" on every device would be noise, and noise is what a
          producer learns to stop reading. */}
      {latencySamples > 0 && (
        <footer className="wavelyne-device-footer" data-testid="device-latency">
          {t('devices.latency', {
            samples: latencySamples,
            ms: latencyMs.toFixed(2),
          })}
        </footer>
      )}
    </section>
  );
}
