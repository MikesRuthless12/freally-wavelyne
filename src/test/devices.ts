/**
 * ⛔ **ONE RACK-PANEL CONTROL, FOR EVERY DEVICE FACE'S TEST** — the M7–M10 `/simplify`: each
 * face's test built the same `PanelParam` by hand.
 *
 * A control named by its id, at `value` (which is also its default), its readout the number
 * itself, its travel 0 and nowhere to resist. `choices` make it a selector whose range is their
 * indices; anything else a test needs, it says in `over`.
 */

import type { PanelParam } from '../bindings/PanelParam';

/** One control, as the panel holds it. */
export function panelParam(
  id: string,
  value: number,
  choices: string[] = [],
  over: Partial<PanelParam> = {},
): PanelParam {
  return {
    id,
    name: id,
    labelKey: id,
    unit: '',
    min: 0,
    max: Math.max(1, choices.length - 1),
    default: value,
    taper: 'linear',
    decimals: 0,
    choices,
    // ⚠ No keys: each choice reads as its English, the panel's own fallback. A test of the
    // translation names its keys in `over`.
    choiceKeys: [],
    value,
    travel: 0,
    readout: String(value),
    readoutFine: String(value),
    detent: null,
    ...over,
  };
}
