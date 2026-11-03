/**
 * ⛔ TASK-398E (owner, 2026-11-02): **Auto judges a preset by its slowest frames** — the 5th
 * percentile against PRD § 7's 50 fps — **instead of its median**, starting at High everywhere,
 * so it drops a preset only where the machine really stutters.
 *
 * ▶ Why: a median cannot see stutter. On the owner's laptop, before M3's hands got cheaper, High's
 * median frame passed Auto's old 55 fps (80 fps) while its slowest frames dipped to 40–48, and
 * Auto kept High. After the cut, the same window held 80 fps at the 5th percentile (TASK-384), so
 * judged by its slowest frames it keeps High there now; no graphics card is guessed from its name.
 */

import { describe, expect, it } from 'vitest';

import { AUTO_SLOW_FPS, AutoProbe, PROBE_MS, SETTLE_FRAMES } from './quality';

/**
 * One probe's length of frames: `slowShare` of them at `slowMs`, spread evenly through the rest at
 * `fastMs` — the way a hitch recurs while a song plays.
 */
function runMix(probe: AutoProbe, fastMs: number, slowMs: number, slowShare: number) {
  for (let i = 0; i < SETTLE_FRAMES; i++) probe.frame(1000);
  let slowOwed = 0;
  for (let at = 0; at < PROBE_MS;) {
    slowOwed += slowShare;
    const ms = slowOwed >= 1 ? slowMs : fastMs;
    if (slowOwed >= 1) slowOwed -= 1;
    probe.frame(ms);
    at += ms;
  }
}

describe('Auto judges a preset by its slowest frames (TASK-398E)', () => {
  it('steps down from a preset whose median passes but whose slowest frames stutter', () => {
    const probe = new AutoProbe();
    // 80 fps most of the time, one frame in ten at 45 fps: the owner's High before the IK cut.
    runMix(probe, 12.5, 1000 / 45, 0.1);
    expect(probe.quality, 'High dropped for its stutter').toBe('medium');
    expect(probe.done).toBe(false);
  });

  it('keeps a steady preset whose median is under the old 55 fps but whose slowest hold 50', () => {
    const probe = new AutoProbe();
    runMix(probe, 1000 / 52, 1000 / 52, 0);
    expect(probe.done).toBe(true);
    expect(probe.quality, 'a steady 52 fps is smooth').toBe('high');
  });

  it('keeps High where the window measured at M3’s close: a median of 120 fps, 80 at the 5th percentile', () => {
    const probe = new AutoProbe();
    runMix(probe, 1000 / 120, 12.5, 0.05);
    expect(probe.done).toBe(true);
    expect(probe.quality).toBe('high');
  });

  it('holds PRD § 7’s floor: 50 fps at the 5th percentile', () => {
    expect(AUTO_SLOW_FPS).toBe(50);
  });

  it('starts at High everywhere: no graphics card is guessed', () => {
    expect(new AutoProbe().quality).toBe('high');
  });
});
