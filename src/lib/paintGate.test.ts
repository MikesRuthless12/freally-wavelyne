/**
 * ⛔ **The paint gate's own rules** — TASK-679D. The surfaces' end of it is
 * `components/arrangement/idlepaint.test.tsx` and
 * `components/editors/idlepaint.test.tsx`.
 */

import { describe, expect, it } from 'vitest';

import { HEARTBEAT_MS, inputSerial, paintGate } from './paintGate';

describe('⛔ a paint gate', () => {
  it('⛔ paints its first frame, then not again while the key holds', () => {
    const gate = paintGate();
    expect(gate.due([800, 400, 'palette'], 0)).toBe(true);
    expect(gate.due([800, 400, 'palette'], 16)).toBe(false);
    expect(gate.due([800, 400, 'palette'], 32)).toBe(false);
  });

  it('⛔ paints when any value in the key moved — compared by identity, not by shape', () => {
    const gate = paintGate();
    const gesture = { kind: 'none' };
    gate.due([gesture, 10], 0);
    expect(gate.due([gesture, 11], 16)).toBe(true);
    expect(gate.due([{ kind: 'none' }, 11], 32)).toBe(true);
    // ⚠ `NaN` is itself: a playhead that is not a number does not paint every frame.
    gate.due([Number.NaN], 48);
    expect(gate.due([Number.NaN], 64)).toBe(false);
  });

  it('⛔ any input in the window paints the next frame — a gesture moves refs in place', () => {
    const gate = paintGate();
    gate.due([1], 0);
    const before = inputSerial();
    window.dispatchEvent(new Event('pointermove'));
    expect(inputSerial()).toBe(before + 1);
    expect(gate.due([1], 16)).toBe(true);
    expect(gate.due([1], 32)).toBe(false);
  });

  it('⚠ an unchanged picture is painted again once a heartbeat has passed', () => {
    const gate = paintGate();
    gate.due([1], 1_000);
    expect(gate.due([1], 1_000 + HEARTBEAT_MS - 1)).toBe(false);
    expect(gate.due([1], 1_000 + HEARTBEAT_MS)).toBe(true);
  });

  it('⚠ reset forgets the last paint, so a new frame callback paints at once', () => {
    const gate = paintGate();
    gate.due([1], 0);
    gate.reset();
    expect(gate.due([1], 16)).toBe(true);
  });
});
