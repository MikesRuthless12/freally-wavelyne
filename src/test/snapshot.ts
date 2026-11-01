/**
 * ⛔⛔ **ONE METER SNAPSHOT FIXTURE, FOR EVERY TEST THAT NEEDS ONE.**
 *
 * ⚠ **There were eleven copies of this object literal**, and layout 7 broke all
 * eleven at once — which is the only reason it was ever counted. Every copy
 * listed the same nine `Signals` fields by hand, so a tenth field meant eleven
 * edits and a tenth field somebody forgot meant a test file that no longer
 * compiled for a reason having nothing to do with what it tests.
 *
 * ▶ **The rule this follows is the product's own:** when two places can name a
 * shape, only one may be authoritative and the rest must derive it. `Signals` is
 * generated from Rust; this is the one fixture built against it, so a field
 * added there lands here and nowhere else.
 *
 * ⚠ **Zeroed, not plausible.** A fixture carrying interesting defaults makes a
 * test that forgot to set the field it cares about pass for the wrong reason;
 * every caller sets exactly what it is about and nothing else.
 */

import type { MeterSnapshot, Signals } from '../lib/meterBridge';

/** Every signal at rest. */
export function idleSignals(over: Partial<Signals> = {}): Signals {
  return {
    seam: 0,
    attention: 0,
    panels: 0,
    dropSerial: 0,
    dropState: 0,
    dropX: 0,
    dropY: 0,
    convertState: 0,
    convertPermille: 0,
    // ⛔ Layout 7, TASK-097A. `exportFile` is 1-based, so `0` is "no export".
    exportFile: 0,
    exportFiles: 0,
    exportPermille: 0,
    // ⛔ Layout 8, CRS4 — the preferences counter.
    prefs: 0,
    // ⛔ Layout 9, TASK-368B — an export starting its plugins. `0` is none.
    exportState: 0,
    // ⛔ Layout 10, R5C-2 — the Pattern / Song switch's counter.
    listen: 0,
    ...over,
  };
}

/** A whole snapshot with no channels, carrying `signals` and nothing else. */
export function idleSnapshot(
  signals: Partial<Signals> = {},
  over: Partial<Omit<MeterSnapshot, 'signals'>> = {},
): MeterSnapshot {
  return {
    channels: [],
    overflowed: false,
    transport: { position: 0, state: 'stopped', xruns: 0, seconds: 0, countIn: 0 },
    ...over,
    signals: idleSignals(signals),
  };
}
