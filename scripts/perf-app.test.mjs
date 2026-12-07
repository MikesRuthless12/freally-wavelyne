import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { ROOT } from './lib/files.mjs';
import {
  BUDGETS,
  BUDGET_SECTIONS,
  SECTIONS,
  SESSION,
  budgetsSkipped,
  builtTypes,
  meterAgainst,
  parseArgs,
  restAfterSeconds,
  rosterTypes,
} from './perf-app.mjs';

const REGISTRY = readFileSync(join(ROOT, 'crates', 'wavelyne-dsp', 'src', 'registry.rs'), 'utf8');

describe('the command line', () => {
  it('takes the folder and the defaults', () => {
    expect(parseArgs(['out'])).toMatchObject({ out: 'out', only: null, soak: 5, check: false });
  });

  it('takes the sections, the lengths and the check', () => {
    const args = parseArgs(['out', '--only=idle,play', '--soak=60', '--idle=30', '--check']);
    expect(args).toMatchObject({ only: ['idle', 'play'], soak: 60, idle: 30, check: true });
  });

  it('⛔ refuses a section it has not got, and an option it does not know', () => {
    expect(() => parseArgs(['out', '--only=idle,nap'])).toThrow(/no such section: nap/);
    expect(() => parseArgs(['out', '--fast'])).toThrow(/unknown option --fast/);
    expect(() => parseArgs(['out', '--soak=long'])).toThrow(/--soak takes a number/);
  });
});

describe('the budgets a run answers', () => {
  it('leaves none out of a whole run', () => {
    expect(budgetsSkipped(null)).toEqual([]);
  });

  it('⛔ leaves out every budget with a section the run did not take', () => {
    const skipped = budgetsSkipped(['idle', 'hidden', 'play']);
    expect(skipped).not.toContain('perf.ui-frames');
    // ⚠ Idle's budget also holds the session's workers: without that section it is not judged.
    expect(skipped).toContain('perf.idle');
    expect(skipped).toContain('perf.startup');
    expect(skipped).toContain('perf.ram');
    expect(skipped).toContain('perf.ram-growth');
    expect(budgetsSkipped(['idle', 'hidden', 'session'])).not.toContain('perf.idle');
  });

  it('names only sections the run has', () => {
    for (const sections of Object.values(BUDGET_SECTIONS)) {
      for (const section of sections) expect(SECTIONS).toContain(section);
    }
  });

  it('⛔ names only features of the coverage list, each carrying this task', () => {
    const { features } = JSON.parse(
      readFileSync(join(ROOT, 'e2e', 'app', 'coverage.json'), 'utf8'),
    );
    for (const id of Object.keys(BUDGET_SECTIONS)) {
      const feature = features.find((each) => each.id === id);
      expect(feature, id).toBeDefined();
      expect(feature.tasks, id).toContain('TASK-679D');
    }
  });

  it('⛔ every budget in the file is one a section answers, with a line to hold', () => {
    const { budgets } = JSON.parse(readFileSync(BUDGETS, 'utf8'));
    expect(Object.keys(budgets).length).toBeGreaterThan(0);
    for (const [id, measures] of Object.entries(budgets)) {
      expect(Object.keys(BUDGET_SECTIONS), id).toContain(id);
      expect(Object.keys(measures).length, id).toBeGreaterThan(0);
      for (const [measure, limit] of Object.entries(measures)) {
        const bound = limit.max ?? limit.min;
        expect(typeof bound, `${id} ${measure}`).toBe('number');
        // The figure is one of that budget's sections' own.
        const top = measure.split('.')[0];
        expect(BUDGET_SECTIONS[id], `${id} ${measure}`).toContain(top);
      }
    }
  });
});

describe('the session and the roster', () => {
  it('reads every stock device from the roster', () => {
    const types = rosterTypes(REGISTRY);
    expect(types.length).toBeGreaterThanOrEqual(96);
    expect(new Set(types).size).toBe(types.length);
    expect(types).toContain('eq');
    expect(types).toContain('wavetable');
  });

  it('⛔ opens only the devices the roster has built, and names the declared apart', () => {
    const source = `
      DeviceSpec { type_id: "one", name: "One", status: Status::Built, params: ONE },
      DeviceSpec { type_id: "two", name: "Two", status: Status::Declared, params: TWO },
      DeviceSpec { type_id: "three", name: "Three", status: Status::Built, params: THREE },`;
    expect(builtTypes(source)).toEqual(['one', 'three']);
    // ⚠ And of the real roster: every built one is in it, and there are at least ninety.
    const built = builtTypes(REGISTRY);
    const all = rosterTypes(REGISTRY);
    expect(built.length).toBeGreaterThanOrEqual(90);
    for (const type of built) expect(all, type).toContain(type);
    expect(built).toContain('eq');
  });

  it('⛔ reads how long a silent device is still run from the engine itself', () => {
    const rack = readFileSync(join(ROOT, 'crates', 'wavelyne-audio', 'src', 'rack.rs'), 'utf8');
    expect(restAfterSeconds(rack)).toBeGreaterThan(0);
    expect(restAfterSeconds('pub const REST_AFTER_SECONDS: f64 = 12.5;')).toBe(12.5);
    expect(() => restAfterSeconds('nothing of the kind')).toThrow(/no longer says/);
  });

  it('⛔ builds its session only from devices the roster has', () => {
    const types = new Set(rosterTypes(REGISTRY));
    for (const track of SESSION) {
      expect(track.notes.length, track.name).toBeGreaterThan(0);
      for (const device of track.devices) expect(types.has(device), device).toBe(true);
    }
    expect(SESSION).toHaveLength(8);
  });
});

describe('the app’s own meter against the readings', () => {
  const cost = { seconds: 60, cpu: { total: 3.2 } };
  const ram = { totalMb: 380, workingMb: 520 };
  const reading = (cpuApp, memoryMb) => ({
    cpu: { app: cpuApp, machine: 0.1, threads: 32 },
    memory: { app: memoryMb * 1024 * 1024 },
    history: { cpuApp: Array.from({ length: 60 }, () => cpuApp) },
    processes: [{}, {}, {}],
    audio: null,
  });

  it('⛔ reads the meter’s share of the machine as a share of one core', () => {
    // 0.001 of 32 threads is 3.2 % of one.
    const meter = meterAgainst(reading(0.001, 520), cost, ram);
    expect(meter.cpuPercent).toBeCloseTo(3.2, 6);
    expect(meter.cpuAgrees).toBe(true);
    expect(meter.memoryAgrees).toBe(true);
    expect(meter.processes).toBe(3);
  });

  it('⛔ says when the meter and the measurement disagree', () => {
    // Ten times the CPU, and half the memory.
    const meter = meterAgainst(reading(0.01, 260), cost, ram);
    expect(meter.cpuAgrees).toBe(false);
    expect(meter.memoryAgrees).toBe(false);
  });

  it('answers nothing for a meter that answered nothing', () => {
    expect(meterAgainst(null, cost, ram)).toBeNull();
  });
});
