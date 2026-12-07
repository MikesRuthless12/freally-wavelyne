/**
 * ⛔⛔ **WHICH CONTROLS ARE A BAND, DECIDED IN ONE PLACE** — OWNER-B2.
 *
 * ▶ Owner instruction, 2026-09-15, with an Ableton EQ Eight screenshot: the
 * cards want *"an actual UI for the UI cards, not just knobs only"*. ⚠ EQ
 * Eight's whole gesture is **dragging a numbered handle on the curve** — one
 * grab that moves frequency and gain together — and that needs to know which of
 * a device's controls belong to which band.
 *
 * # ⚠ FROM THE PARAMETER IDS, WHICH ARE ALREADY REGULAR
 *
 * The roster already names them `freq1`, `gain1`, `q1`, `shape1`, `freq2` …, so
 * a band is discoverable without a second table. ▶ **And a second table is
 * exactly what must not be added**: `[[lesson-two-constants-one-name]]` records
 * what happens when two places name the same thing, and a hand-written map of
 * device → bands would be wrong the first time a device gained one.
 *
 * ⛔ **A band needs BOTH a frequency and a gain to be draggable**, because the
 * handle's two axes are those two controls. A high-pass with a frequency and no
 * gain is a real control and not a handle — it is left to its knob.
 */

import type { PanelParam } from '../../bindings/PanelParam';

/** One draggable band: where its handle sits and which controls it moves. */
export interface Band {
  /** 1, 2, 3 … as the device numbers them, and as the handle is labelled. */
  readonly number: number;
  /** Index of the frequency control in `params`, for `onParam`. */
  readonly freqIndex: number;
  /** Its frequency now, in hertz. */
  readonly hz: number;
  /** Index of the gain control. */
  readonly gainIndex: number;
  /** Its gain now, in decibels. */
  readonly db: number;
  /** The frequency control, for its `min` and `max`. */
  readonly freq: PanelParam;
  /** The gain control, for the same. */
  readonly gain: PanelParam;
}

/** `freq12` → 12. ⚠ `undefined` for a control that is not numbered. */
function numberOf(id: string, prefix: string): number | undefined {
  if (!id.startsWith(prefix)) return undefined;
  const rest = id.slice(prefix.length);
  // ⚠ **Digits only.** `freqShift` starts with `freq` and is not band 0 — a
  // looser match would put a handle on a control that has nothing to do with a
  // band, and it would move something a producer did not touch.
  if (rest === '' || !/^\d+$/.test(rest)) return undefined;
  return Number(rest);
}

/**
 * ⛔ **Every band this device's controls describe**, in band order.
 *
 * Empty for a device with no numbered frequency-and-gain pairs, which is most of
 * them — and empty means the curve draws with no handles rather than with
 * handles that do nothing.
 */
export function bandsOf(params: readonly PanelParam[]): Band[] {
  const freqs = new Map<number, { index: number; param: PanelParam }>();
  const gains = new Map<number, { index: number; param: PanelParam }>();

  params.forEach((param, index) => {
    const asFreq = numberOf(param.id, 'freq');
    if (asFreq !== undefined) {
      freqs.set(asFreq, { index, param });
      return;
    }
    const asGain = numberOf(param.id, 'gain');
    if (asGain !== undefined) {
      gains.set(asGain, { index, param });
    }
  });

  const found: Band[] = [];
  for (const [number, freq] of [...freqs].sort((a, b) => a[0] - b[0])) {
    const gain = gains.get(number);
    // ⛔ Both, or it is not a handle. See the module note.
    if (gain === undefined) continue;
    found.push({
      number,
      freqIndex: freq.index,
      hz: freq.param.value,
      gainIndex: gain.index,
      db: gain.param.value,
      freq: freq.param,
      gain: gain.param,
    });
  }
  return found;
}
