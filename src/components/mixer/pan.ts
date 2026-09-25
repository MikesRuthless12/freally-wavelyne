/**
 * ⛔ **How a pan reads, and how a typed one is read back** — the mixer strip and
 * the sound rack above the keyboard draw the same pan and must agree on both.
 *
 * ⚠ Its own file, not an export from `ChannelStrip.tsx`: a module that exports
 * both a component and a constant breaks Fast Refresh (see `decibels.ts`).
 */

import type { TypedUnits } from '../controls/gesture';

/**
 * How a pan position reads.
 *
 * ⚠ `C`, `L50`, `R100` — the convention every desk uses, rather than `-0.5`.
 * A number a producer has to translate is a number they misread under pressure.
 */
export function formatPan(pan: number): string {
  const amount = Math.round(Math.abs(pan) * 100);
  if (amount === 0) return 'C';
  return `${pan < 0 ? 'L' : 'R'}${amount}`;
}

/**
 * ⛔⛔ **A typed pan is in the READOUT's units** — CRB6.
 *
 * ▶ The value is −1…+1 and the readout says `R50`, and the typed editor
 * committed what was typed straight into the value: `50` was clamped to +1, the
 * far right, every time. ⚠ So the editor opens on `50`, a plain `50` is R50 and
 * `-50` is L50, and the readout's own spelling — `L25`, `R25`, `C` — reads too,
 * because that is what a producer copies off the strip.
 */
export const PAN_TYPED: TypedUnits = {
  toTyped: (pan) => pan * 100,
  fromTyped: (amount) => amount / 100,
  parse: (text) => {
    const spelled = /^\s*([LRC])\s*(\d+(?:[.,]\d+)?)?\s*$/iu.exec(text);
    if (spelled === null) return null;
    const side = (spelled[1] ?? '').toUpperCase();
    const digits = spelled[2];
    if (side === 'C') return digits === undefined ? 0 : null;
    if (digits === undefined) return null;
    const amount = Number(digits.replace(',', '.'));
    if (!Number.isFinite(amount)) return null;
    return side === 'L' ? -amount : amount;
  },
};
