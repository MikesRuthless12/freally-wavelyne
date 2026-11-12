/**
 * ⛔⛔ **THE PERFORMANCE METER'S FIGURES AND ITS ASKING** — TASK-638.
 *
 * The bar's four segments, the audio figure's tone, each unit as the page's
 * language writes it, the one poll every reader shares, and the ▾ detail's
 * arming of the engine's per-track timing — and the preference that remembers
 * what the meter shows, read from an untrusted document.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
}));

vi.mock('../lib/backend', () => ({ callBackend, hasBackend: () => true }));

import { DEFAULTS, parsePreferences } from './preferences';
import {
  NEAR_THE_LINE,
  audioShares,
  audioTone,
  gigabytes,
  kilohertz,
  memory,
  millis,
  percent,
  resetPerfForTest,
  segments,
  setDetail,
  usePerf,
  watchPerf,
} from './perf';
import type { PerfReading } from '../bindings/PerfReading';

beforeEach(() => {
  resetPerfForTest();
  callBackend.mockClear();
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe('the four-segment bar', () => {
  it('⛔ lights a segment for any load and one more for each quarter begun — the approved drawing', () => {
    // ▶ The owner's drawing: *Audio 3 % ▮▯▯▯*, *CPU … 31 % ▮▮▯▯*, *RAM … 9.8 of 16 GB ▮▮▮▯*.
    expect(segments(0.03)).toBe(1);
    expect(segments(0.31)).toBe(2);
    expect(segments(9.8 / 16)).toBe(3);
    expect(segments(0.76)).toBe(4);
    expect(segments(1.4)).toBe(4);
  });

  it('lights nothing at rest, and nothing for a figure that is not a number', () => {
    expect(segments(0)).toBe(0);
    expect(segments(-1)).toBe(0);
    expect(segments(Number.NaN)).toBe(0);
  });
});

describe("the audio figure's tone", () => {
  it('⛔ is red once a block was late, amber near the line, calm below it', () => {
    expect(audioTone(0.2, 0)).toBe('calm');
    expect(audioTone(NEAR_THE_LINE, 0)).toBe('near');
    expect(audioTone(0.95, 0)).toBe('near');
    // ⚠ A late block is red whatever the mean was: the dropout already happened.
    expect(audioTone(0.1, 1)).toBe('late');
  });

  it('reads the load against its budget, and nothing before the first second', () => {
    const reading = {
      audio: {
        load: { meanUs: 300, peakUs: 900, budgetUs: 1_000, blocks: 375, late: 2, frames: 48 },
        xruns: 0,
        sampleRate: 48_000,
        latencyFrames: 0,
      },
    } as unknown as PerfReading;
    expect(audioShares(reading)).toEqual({ mean: 0.3, peak: 0.9, late: 2 });
    expect(audioShares(null)).toBeNull();
    expect(
      audioShares({ audio: { ...reading.audio, load: null } } as unknown as PerfReading),
    ).toBeNull();
  });
});

describe('the units, in the language of the page', () => {
  it('writes a percentage, a rate, a time and a size as the language does', () => {
    expect(percent('en', 0.031)).toBe('3%');
    // ⚠ German keeps the number and its sign together with a no-break space.
    expect(percent('de', 0.31)).toBe('31 %');
    expect(kilohertz('en', 48_000)).toBe('48');
    expect(kilohertz('en', 44_100)).toBe('44.1');
    expect(kilohertz('de', 44_100)).toBe('44,1');
    expect(millis('en', 5_333)).toBe('5.33 ms');
    // ⛔ The drawing's *1.4 / 9.8 of 16 GB*: a tenth at most, no trailing zero.
    expect(gigabytes('en', 1.4 * 1024 ** 3)).toBe('1.4');
    expect(gigabytes('en', 16 * 1024 ** 3, true)).toBe('16 GB');
    expect(gigabytes('fr', 15.5 * 1024 ** 3, true).replace(/\s/g, ' ')).toBe('15,5 Go');
    expect(memory('en', 512 * 1024 ** 2)).toBe('512 MB');
    expect(memory('en', 2 * 1024 ** 3)).toBe('2 GB');
  });
});

describe('the asking', () => {
  it('⛔ asks once a second, once for every reader, and stops when the last goes', async () => {
    const stopA = watchPerf();
    const stopB = watchPerf();
    await vi.advanceTimersByTimeAsync(3_000);
    // ⚠ One immediate ask and one a second — never one per reader.
    expect(callBackend.mock.calls.filter(([command]) => command === 'perf_reading')).toHaveLength(
      4,
    );
    stopA();
    await vi.advanceTimersByTimeAsync(1_000);
    expect(callBackend.mock.calls.filter(([command]) => command === 'perf_reading')).toHaveLength(
      5,
    );
    stopB();
    callBackend.mockClear();
    await vi.advanceTimersByTimeAsync(5_000);
    expect(callBackend).not.toHaveBeenCalled();
  });

  it('⛔ keeps the last reading when an ask comes back empty — the browser, or the first second', async () => {
    const reading = { threads: [0.5] } as unknown as PerfReading;
    usePerf.setState({ reading });
    const stop = watchPerf();
    await vi.advanceTimersByTimeAsync(1_000);
    expect(usePerf.getState().reading).toBe(reading);
    stop();
  });

  it('⛔⛔ arms the per-track timing while the detail is open, and disarms it when it shuts', async () => {
    await setDetail(true);
    expect(usePerf.getState().detail).toBe(true);
    expect(callBackend).toHaveBeenCalledWith('perf_detail', { open: true });
    await setDetail(false);
    expect(usePerf.getState().detail).toBe(false);
    expect(callBackend).toHaveBeenLastCalledWith('perf_detail', { open: false });
  });
});

describe('the preference that remembers what the meter shows', () => {
  it('⛔ shows the meter, all three figures and the mean by default — the owner asked for it on the bar', () => {
    expect(DEFAULTS.perfMeter).toEqual({
      show: true,
      figures: { audio: true, cpu: true, ram: true },
      reads: 'mean',
    });
    expect(parsePreferences({}).perfMeter).toEqual(DEFAULTS.perfMeter);
  });

  it('hides only on an exact false, and reads the peak only by name', () => {
    expect(
      parsePreferences({ perfMeter: { show: false, figures: { cpu: false }, reads: 'peak' } })
        .perfMeter,
    ).toEqual({ show: false, figures: { audio: true, cpu: false, ram: true }, reads: 'peak' });
    for (const rubbish of ['no', 0, null, 'false']) {
      const read = parsePreferences({
        perfMeter: { show: rubbish, figures: { ram: rubbish }, reads: 'loudest' },
      }).perfMeter;
      expect(read, String(rubbish)).toEqual(DEFAULTS.perfMeter);
    }
    expect(parsePreferences({ perfMeter: 'on' }).perfMeter).toEqual(DEFAULTS.perfMeter);
  });
});
