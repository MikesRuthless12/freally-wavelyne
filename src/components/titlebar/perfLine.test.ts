/**
 * ⛔ **The compact line's figures and its levels** — TASK-638. The mean is the
 * last second's; the peak is the audio thread's longest block of the second
 * and the highest CPU and memory of the last minute. The line steps down one
 * level at a time and never past the shortest.
 */

import { describe, expect, it } from 'vitest';

import type { PerfReading } from '../../bindings/PerfReading';

import { LEVELS, figuresOf, shorter } from './perfLine';

const GB = 1024 ** 3;

const READING = {
  audio: {
    load: { meanUs: 250, peakUs: 750, budgetUs: 1_000, blocks: 1_000, late: 0, frames: 48 },
    xruns: 0,
    sampleRate: 44_100,
    latencyFrames: 0,
  },
  cpu: { app: 0.05, machine: 0.2, threads: 8 },
  memory: {
    app: 2 * GB,
    used: 8 * GB,
    available: 8 * GB,
    total: 16 * GB,
    committed: null,
    committedExact: false,
  },
  processes: [],
  threads: [],
  history: {
    audioMean: [],
    audioPeak: [],
    cpuApp: [0.1, 0.05],
    cpuMachine: [0.6, 0.2],
    ramApp: [0.25, 0.125],
    ramUsed: [0.75, 0.5],
  },
  heaviest: null,
} satisfies PerfReading;

describe('the compact line', () => {
  it('reads the last second for the mean', () => {
    const shown = figuresOf(READING, 'mean', 'en');
    expect(shown.rate).toBe('44.1');
    expect(shown.buffer).toBe(48);
    expect(shown.audio).toEqual({ share: 0.25, peak: 0.75, late: 0 });
    expect([shown.cpuApp, shown.cpuMachine]).toEqual([0.05, 0.2]);
    expect([shown.ramApp, shown.ramUsed, shown.ramTotal]).toEqual([2 * GB, 8 * GB, 16 * GB]);
    expect(shown.ramShare).toBe(0.5);
  });

  it('⛔ reads the longest block, and the highest second of the last minute, for the peak', () => {
    const shown = figuresOf(READING, 'peak', 'en');
    expect(shown.audio?.share).toBe(0.75);
    expect([shown.cpuApp, shown.cpuMachine]).toEqual([0.1, 0.6]);
    expect([shown.ramApp, shown.ramUsed]).toEqual([4 * GB, 12 * GB]);
    expect(shown.ramShare).toBe(0.75);
  });

  it('⚠ has nothing to say before the first reading', () => {
    const shown = figuresOf(null, 'mean', 'en');
    expect(Object.values(shown).every((value) => value === null)).toBe(true);
  });

  it('steps down one level at a time, and stops at the shortest', () => {
    expect(LEVELS.map(shorter)).toEqual(['short', 'compact', 'tight', 'tight']);
  });
});
