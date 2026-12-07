/**
 * ⛔ **A face's figures as its readouts show them** — TASK-654: a level in decibels, a frequency in
 * hertz, a change signed. ⚠ A dash where there is no reading: never a resting number that looks
 * live.
 */

/** ⚠ A level this low reads as silence. */
const SILENT_DB = -119;

/** A level as a readout shows it. */
export function dbText(db: number | null): string {
  if (db === null) return '—';
  if (db <= SILENT_DB) return '−∞ dB';
  return `${db.toFixed(1)} dB`;
}

/** Hertz as a readout shows it. */
export function hzText(hz: number | null): string {
  if (hz === null) return '—';
  if (hz >= 1000) return `${(hz / 1000).toFixed(2)} kHz`;
  return `${hz.toFixed(0)} Hz`;
}

/** A change in level, signed. */
export function changeText(db: number): string {
  return `${db > 0 ? '+' : ''}${db.toFixed(1)} dB`;
}
