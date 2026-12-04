import { describe, expect, it } from 'vitest';

import {
  cpuBetween,
  growthOf,
  judge,
  kindOf,
  megabytes,
  ramOf,
  wakeupsBetween,
} from './perf-measure.mjs';

const WEBVIEW = 'msedgewebview2.exe';

describe('which process is which', () => {
  it('names the app under both of its names', () => {
    expect(kindOf('freally-wavelyne.exe')).toBe('app');
    expect(kindOf('Freally Wavelyne.exe', '"C:\\Program Files\\…"')).toBe('app');
  });

  it('⛔ tells WebView2’s processes apart by their command lines', () => {
    expect(kindOf(WEBVIEW, '"msedgewebview2.exe" --embedded-browser-webview=1')).toBe('browser');
    expect(kindOf(WEBVIEW, '… --type=renderer --lang=en-US')).toBe('renderer');
    expect(kindOf(WEBVIEW, '… --type=gpu-process --gpu-preferences=…')).toBe('gpu');
    expect(
      kindOf(WEBVIEW, '… --type=utility --utility-sub-type=network.mojom.NetworkService'),
    ).toBe('utility');
    expect(kindOf(WEBVIEW, '… --type=crashpad-handler')).toBe('crashpad');
  });

  it('names the sidecars, and guesses nothing about a stranger', () => {
    expect(kindOf('wavelyne-hostproc.exe')).toBe('sandbox');
    expect(kindOf('wavelyne-room.exe')).toBe('room');
    expect(kindOf('wavelyne-mixsir.exe')).toBe('mixsir');
    expect(kindOf('conhost.exe')).toBe('other');
    expect(kindOf(WEBVIEW, '… --type=zygote')).toBe('other');
  });
});

describe('the CPU between two readings', () => {
  const row = (pid, name, commandLine, cpuMs) => ({ pid, name, commandLine, cpuMs });

  it('⛔ is a share of one core, by kind and in all', () => {
    const before = {
      at: 1000,
      rows: [
        row(1, 'freally-wavelyne.exe', '', 500),
        row(2, WEBVIEW, '--type=renderer', 100),
        row(3, WEBVIEW, '--type=renderer', 0),
      ],
    };
    const after = {
      at: 11_000,
      rows: [
        row(1, 'freally-wavelyne.exe', '', 700),
        row(2, WEBVIEW, '--type=renderer', 150),
        row(3, WEBVIEW, '--type=renderer', 50),
      ],
    };
    const cpu = cpuBetween(before, after);
    expect(cpu.seconds).toBe(10);
    // 200 ms of CPU over 10 s is 2 % of a core; each renderer 50 ms is 0.5 %.
    expect(cpu.byKind.app).toBeCloseTo(2, 9);
    expect(cpu.byKind.renderer).toBeCloseTo(1, 9);
    expect(cpu.total).toBeCloseTo(3, 9);
    expect(cpu.processes[0]).toMatchObject({ pid: 1, kind: 'app' });
  });

  it('counts a process that started inside the window, and not one that left', () => {
    const before = {
      at: 0,
      rows: [row(1, 'freally-wavelyne.exe', '', 0), row(9, WEBVIEW, '', 900)],
    };
    const after = {
      at: 1000,
      rows: [row(1, 'freally-wavelyne.exe', '', 10), row(4, 'wavelyne-hostproc.exe', '', 30)],
    };
    const cpu = cpuBetween(before, after);
    expect(cpu.byKind.sandbox).toBeCloseTo(3, 9);
    expect(cpu.byKind.browser).toBeUndefined();
  });

  it('⚠ never takes a reused id for the process that had it before', () => {
    const before = { at: 0, rows: [row(7, 'conhost.exe', '', 5000)] };
    const after = { at: 1000, rows: [row(7, WEBVIEW, '--type=renderer', 20)] };
    expect(cpuBetween(before, after).byKind.renderer).toBeCloseTo(2, 9);
  });

  it('refuses two readings out of order', () => {
    expect(() => cpuBetween({ at: 5, rows: [] }, { at: 5, rows: [] })).toThrow(/after the first/);
  });
});

describe('the memory', () => {
  it('⛔ sums each kind, keeps the largest of each, and never reads a missing figure as zero', () => {
    const MB = 1024 * 1024;
    const ram = ramOf({
      at: 0,
      rows: [
        {
          name: 'freally-wavelyne.exe',
          commandLine: '',
          privateBytes: 90 * MB,
          workingBytes: 120 * MB,
        },
        {
          name: WEBVIEW,
          commandLine: '--type=renderer',
          privateBytes: 60 * MB,
          workingBytes: 100 * MB,
        },
        { name: WEBVIEW, commandLine: '--type=renderer', privateBytes: 110 * MB },
        { name: WEBVIEW, commandLine: '--type=gpu-process', privateBytes: null },
      ],
    });
    expect(megabytes(ram.byKind.renderer)).toBe(170);
    expect(megabytes(ram.largest.renderer)).toBe(110);
    expect(megabytes(ram.total)).toBe(260);
    expect(megabytes(ram.working)).toBe(220);
    expect(ram.counts).toEqual({ app: 1, renderer: 2, gpu: 1 });
    expect(ram.unread).toBe(1);
    expect(ram.byKind.gpu).toBeUndefined();
  });
});

describe('the threads that wake', () => {
  it('⛔ counts each name’s wake-ups a second, busiest first, the nameless together', () => {
    const before = {
      at: 0,
      rows: [
        { id: 1, name: 'wavelyne-playback', switches: 1000, cpuMs: 10 },
        { id: 2, name: '', switches: 50, cpuMs: 0 },
        { id: 3, name: '', switches: 70, cpuMs: 0 },
        { id: 4, name: 'wavelyne-retro', switches: 400, cpuMs: 1 },
      ],
    };
    const after = {
      at: 10_000,
      rows: [
        { id: 1, name: 'wavelyne-playback', switches: 1040, cpuMs: 30 },
        { id: 2, name: '', switches: 150, cpuMs: 0 },
        { id: 3, name: '', switches: 670, cpuMs: 100 },
        { id: 4, name: 'wavelyne-retro', switches: 400, cpuMs: 1 },
      ],
    };
    const woke = wakeupsBetween(before, after);
    expect(woke.map((each) => each.name)).toEqual([
      '(unnamed)',
      'wavelyne-playback',
      'wavelyne-retro',
    ]);
    expect(woke[0]).toMatchObject({ threads: 2, perSecond: 70 });
    expect(woke[0].cpuPercent).toBeCloseTo(1, 9);
    expect(woke[1].perSecond).toBe(4);
    expect(woke[2].perSecond).toBe(0);
  });

  it('counts a thread that started inside the window from nothing', () => {
    const woke = wakeupsBetween(
      { at: 0, rows: [] },
      { at: 2000, rows: [{ id: 8, name: 'late', switches: 30, cpuMs: 4 }] },
    );
    expect(woke[0]).toMatchObject({ name: 'late', perSecond: 15 });
  });
});

describe('growth over a soak', () => {
  const HOUR = 3_600_000;

  it('⛔ reads the trend, so one sample before a collection is not a leak', () => {
    // Flat at 100, with the last sample caught 30 above just before a collection: the plain
    // difference says 30, and a fitted line would say 12 an hour.
    const samples = Array.from({ length: 13 }, (_, at) => ({
      atMs: (at * HOUR) / 12,
      value: at === 12 ? 130 : 100,
    }));
    const growth = growthOf(samples);
    expect(growth.lastMinusFirst).toBe(30);
    expect(growth.perHour).toBe(0);
    expect(growth.hours).toBeCloseTo(1, 9);
  });

  it('⚠ and a sawtooth between collections is flat', () => {
    const samples = Array.from({ length: 24 }, (_, at) => ({
      atMs: (at * HOUR) / 24,
      value: 200 + (at % 4) * 6,
    }));
    expect(Math.abs(growthOf(samples).perHour)).toBeLessThan(1);
  });

  it('reads a steady climb as what it is', () => {
    const samples = Array.from({ length: 7 }, (_, at) => ({
      atMs: at * 600_000,
      value: 50 + at * 4,
    }));
    // 4 every ten minutes is 24 an hour.
    expect(growthOf(samples).perHour).toBeCloseTo(24, 6);
  });

  it('says nothing from too few samples, or from samples at one moment', () => {
    expect(
      growthOf([
        { atMs: 0, value: 1 },
        { atMs: 9, value: 2 },
      ]),
    ).toBeNull();
    expect(
      growthOf([
        { atMs: 5, value: 1 },
        { atMs: 5, value: 2 },
        { atMs: 5, value: 3 },
      ]),
    ).toBeNull();
  });
});

describe('the budgets', () => {
  const budgets = {
    'perf.idle': { 'idle.cpu.total': { max: 2 } },
    'perf.ui-frames': { 'play.frames.p5Fps': { min: 50 }, 'play.longTasks': { max: 0 } },
  };

  it('holds a figure to its side of the line', () => {
    const lines = judge(
      { idle: { cpu: { total: 1.4 } }, play: { frames: { p5Fps: 58 }, longTasks: 2 } },
      budgets,
    );
    expect(lines.map((line) => [line.measure, line.ok])).toEqual([
      ['idle.cpu.total', true],
      ['play.frames.p5Fps', true],
      ['play.longTasks', false],
    ]);
    expect(lines[2]).toMatchObject({ value: 2, limit: 0, sense: 'max' });
  });

  it('⛔ fails a figure that was never measured, and says so', () => {
    const lines = judge({ idle: {} }, budgets);
    expect(lines.every((line) => !line.ok)).toBe(true);
    expect(lines[0]).toMatchObject({ id: 'perf.idle', value: null, why: 'not measured' });
  });

  it('⚠ never passes a figure that is not a number', () => {
    const lines = judge({ idle: { cpu: { total: Number.NaN } } }, { a: budgets['perf.idle'] });
    expect(lines[0].ok).toBe(false);
  });

  it('leaves out what the run did not take', () => {
    const lines = judge({ idle: { cpu: { total: 9 } } }, budgets, ['perf.ui-frames']);
    expect(lines).toHaveLength(1);
    expect(lines[0].ok).toBe(false);
  });
});
