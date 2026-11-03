/**
 * ⛔ **How a pan and a level read, and how a typed pan is read back** — the mixer
 * strip, the sound rack above the keyboard and the pattern rack's row heads draw
 * the same pan and level and must agree on all of them.
 *
 * ⚠ Its own file, not an export from `ChannelStrip.tsx`: a module that exports
 * both a component and a constant breaks Fast Refresh (see `decibels.ts`).
 */

import { MIN_FADER_DB } from '../../state/mixer';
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
 * How a fader position reads. ⚠ `−∞` at the bottom, never `-96.0` — the mixer's
 * fader and a rack row's volume knob alike (M4's `/simplify`: the rack had a copy).
 */
export function formatGain(db: number): string {
  if (db <= MIN_FADER_DB) return '−∞ dB';
  return `${db >= 0 ? '+' : ''}${db.toFixed(1)} dB`;
}

/**
 * ⚠ **A signed number with a real minus sign, never a hyphen** — a rack step's
 * fine pitch, a flow grid syllable's offset in milliseconds.
 */
export function signed(value: number): string {
  if (value > 0) return `+${String(value)}`;
  if (value < 0) return `−${String(-value)}`;
  return '0';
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
