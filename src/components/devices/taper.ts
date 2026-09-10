/**
 * ⛔ **The one place a control's travel becomes a value.**
 *
 * ⚠ **Its own file, and not because of a lint.** The mapping is the single
 * calculation the front end does that the backend also does — everything else
 * a panel draws is a string the backend made. `ParamSpec::from_travel` is the
 * other half, and if the two disagree then every logarithmic control puts the
 * DSP somewhere other than where the knob is pointing, silently, at a different
 * amount for every value. Keeping it out of the component makes it something a
 * reader can find and a test can hold on to.
 *
 * ⛔ `panel.test.tsx` asserts the SAME figures `wavelyne-dsp`'s `device.rs`
 * asserts, to the same precision: two languages, one answer.
 */

import type { PanelParam } from '../../bindings/PanelParam';

/**
 * ⛔ **A control's value from where the knob was dragged to.**
 *
 * ⚠ **The taper is applied here and nowhere else.** The backend sent `travel`
 * through the same mapping; this is its inverse, and the pair is asserted in
 * `devicePanel.test.ts` over every control of every built device. A logarithmic
 * control whose panel used a linear mapping would put 632 Hz where the DSP has
 * 10 kHz, and every value in between would be wrong by a different amount.
 */
export function valueFromTravel(param: PanelParam, travel: number): number {
  const clamped = Math.min(1, Math.max(0, travel));
  const span = param.max - param.min;
  switch (param.taper) {
    case 'logarithmic':
      // ⚠ Guarded, exactly as the Rust is: a logarithmic control through zero
      // is not a thing, and the fallback is linear rather than a NaN.
      if (param.min <= 0 || param.max <= 0) return param.min + clamped * span;
      return param.min * Math.pow(param.max / param.min, clamped);
    case 'squared':
      return param.min + clamped * clamped * span;
    case 'stepped':
      return Math.round(param.min + clamped * span);
    default:
      return param.min + clamped * span;
  }
}

/** Where a control sits, in `0 ..= 1`. ⚠ The exact inverse of the above. */
export function travelFromValue(param: PanelParam, value: number): number {
  const span = param.max - param.min;
  if (span === 0) return 0;
  const clamped = Math.min(param.max, Math.max(param.min, value));
  let travel: number;
  switch (param.taper) {
    case 'logarithmic':
      travel =
        param.min <= 0 || param.max <= 0
          ? (clamped - param.min) / span
          : Math.log(clamped / param.min) / Math.log(param.max / param.min);
      break;
    case 'squared':
      travel = Math.sqrt(Math.max(0, (clamped - param.min) / span));
      break;
    default:
      travel = (clamped - param.min) / span;
  }
  return Math.min(1, Math.max(0, travel));
}
