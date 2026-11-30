/**
 * ⛔ **The ears kept small over a long run** (676's Wavetable probe, 2026-11-23): node's 8 GB
 * heap ran out at 2 h 54 min, 2,573 controls into the face's sweep, and the run's verdicts were
 * never printed. Every answer was already cut to 256 characters; the polls' sheer number was not.
 */

import { describe, expect, it } from 'vitest';

import { trimEars } from './probe-ears.mjs';

const BIG = 'x'.repeat(10_000);
const isPoll = (command) => command === 'device_readings';

function heard() {
  const calls = [
    { command: 'set_param', ok: false, body: BIG, sent: BIG, askedAt: 0 },
    { command: 'set_param', ok: true, body: BIG, sent: BIG, askedAt: 1 },
    { command: 'score', ok: true, body: BIG, sent: BIG, askedAt: 2 },
  ];
  for (let i = 3; i < 1000; i += 1) {
    calls.push({ command: `device_${'readings'}`, ok: true, body: BIG, sent: BIG, askedAt: i });
  }
  return { calls, asked: calls.map((call) => `${call.command}`), errors: [] };
}

describe('⛔ trimEars', () => {
  it('keeps an old answered poll to its command and its place, nothing else', () => {
    const ears = heard();
    const to = trimEars(ears, { calls: 0, asked: 0 }, { keep: 400, isPoll });
    expect(to).toEqual({ calls: 600, asked: 600 });
    const old = ears.calls[500];
    expect(old).toMatchObject({ command: 'device_readings', ok: true, askedAt: 500 });
    expect(old.body).toBe('');
    expect(old.sent).toBe('');
  });

  it('keeps a refusal’s words, an answer’s head and what was sent, as before', () => {
    const ears = heard();
    trimEars(ears, { calls: 0, asked: 0 }, { keep: 400, isPoll });
    expect(ears.calls[0].body.length).toBe(4096);
    expect(ears.calls[1].body.length).toBe(256);
    expect(ears.calls[1].sent.length).toBe(512);
    expect(ears.calls[2].body.length).toBe(256);
  });

  it('leaves the newest calls whole, and the commands asked as they were', () => {
    const ears = heard();
    trimEars(ears, { calls: 0, asked: 0 }, { keep: 400, isPoll });
    expect(ears.calls[999].body).toBe(BIG);
    expect(ears.calls[600].sent).toBe(BIG);
    expect(ears.asked[500]).toBe('device_readings');
    expect(ears.asked.length).toBe(1000);
  });

  it('starts where the last trim stopped', () => {
    const ears = heard();
    const first = trimEars(ears, { calls: 0, asked: 0 }, { keep: 900, isPoll });
    expect(first).toEqual({ calls: 100, asked: 100 });
    const second = trimEars(ears, first, { keep: 400, isPoll });
    expect(second).toEqual({ calls: 600, asked: 600 });
    expect(ears.calls[50].body).toBe('');
  });
});
