/**
 * ⛔⛔ **THE PERFORMANCE METER AND ITS DETAIL** — TASK-638.
 *
 * The owner approved the line as drawn (2026-11-12):
 *
 * ```text
 * 48 kHz · 256 │ Audio 3 % ▮▯▯▯ │ CPU 6 % / 31 % ▮▮▯▯ │ RAM 1.4 / 9.8 of 16 GB ▮▮▮▯ │ ▾
 * ```
 *
 * These hold the order, the separators, the four segments after each figure,
 * CPU as Wavelyne's / the machine's, RAM as Wavelyne's / the machine's used
 * *of* its total, the ▾ at the end — and what the ▾ opens: the mean or the
 * peak, the audio thread, the last minute, every process by name, the heaviest
 * tracks and devices (the engine's timing armed only while it is open), and
 * the machine. ⚠ The drag region and the narrow bar are `Titlebar.test.tsx`'s.
 */

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { PerfReading } from '../../bindings/PerfReading';
import { resetPreferencesForTest, usePreferences } from '../../state/preferences';
import { resetPerfForTest, usePerf } from '../../state/perf';

import { PerfMeter } from './PerfMeter';

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
  ),
}));

vi.mock('../../lib/backend', () => ({ callBackend, hasBackend: () => false }));

const GB = 1024 ** 3;

/** ⚠ The drawing's own numbers: 3 %, 6 % / 31 %, 1.4 / 9.8 of 16 GB, at 48 kHz in 256s. */
const READING: PerfReading = {
  audio: {
    load: { meanUs: 160, peakUs: 900, budgetUs: 5_333, blocks: 187, late: 0, frames: 256 },
    xruns: 2,
    sampleRate: 48_000,
    latencyFrames: 480,
  },
  cpu: { app: 0.06, machine: 0.31, threads: 32 },
  memory: {
    app: 1.4 * GB,
    used: 9.8 * GB,
    available: 6.2 * GB,
    total: 16 * GB,
    committed: 14.2 * GB,
    committedExact: true,
  },
  processes: [
    { kind: 'app', name: '', pid: 100, cpu: 0.04, memory: 1.0 * GB },
    { kind: 'plugin', name: 'Pro Reverb', pid: 200, cpu: 0.015, memory: 0.3 * GB },
    { kind: 'mixsir', name: '', pid: 300, cpu: 0.005, memory: 0.1 * GB },
  ],
  threads: Array.from({ length: 32 }, (_, at) => at / 32),
  history: {
    audioMean: [0.02, null, 0.03],
    audioPeak: [0.1, null, 0.17],
    cpuApp: [0.05, 0.09, 0.06],
    cpuMachine: [0.3, 0.4, 0.31],
    ramApp: [0.08, 0.09, 0.0875],
    ramUsed: [0.6, 0.62, 0.6125],
  },
  heaviest: null,
};

/**
 * The text a node shows, piece by piece as a reader meets it — each element's
 * own words apart from the next — its spaces made plain (Intl writes no-break
 * ones).
 */
const text = (node: Element | null): string => {
  if (node === null) return '';
  const parts: string[] = [];
  const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
  while (walker.nextNode()) parts.push(walker.currentNode.textContent ?? '');
  return parts.join(' ').replace(/\s+/g, ' ').trim();
};

beforeEach(() => {
  resetPreferencesForTest();
  resetPerfForTest();
  callBackend.mockClear();
  usePerf.setState({ reading: READING });
});

describe('the compact line', () => {
  it('⛔⛔ is the approved drawing, in its order, a rule between each and the ▾ at the end', () => {
    render(<PerfMeter />);
    const meter = screen.getByTestId('perf-meter');
    const order = [...meter.querySelectorAll('[data-testid]')].map((node) =>
      node.getAttribute('data-testid'),
    );
    expect(order).toEqual(['perf-rate', 'perf-audio', 'perf-cpu', 'perf-ram', 'perf-open']);
    expect(meter.querySelectorAll('.wavelyne-perf-rule')).toHaveLength(4);
    expect(text(screen.getByTestId('perf-rate'))).toBe('48 kHz · 256');
    expect(text(screen.getByTestId('perf-audio'))).toBe('Audio 3%');
    // ⛔ CPU: Wavelyne's share / the machine's.
    expect(text(screen.getByTestId('perf-cpu'))).toBe('CPU 6% / 31%');
    // ⛔ RAM: Wavelyne's / the machine's used OF its total.
    expect(text(screen.getByTestId('perf-ram'))).toBe('RAM 1.4 / 9.8 of 16 GB');
  });

  it('⛔ puts a four-segment bar after each figure, lit as the drawing', () => {
    render(<PerfMeter />);
    const lit = (id: string) => {
      const bar = screen.getByTestId(id).querySelector('.wavelyne-perf-bar');
      expect(bar?.querySelectorAll('.wavelyne-perf-seg')).toHaveLength(4);
      return bar?.querySelectorAll('.wavelyne-perf-seg[data-state="lit"]').length;
    };
    // ▮▯▯▯ · ▮▮▯▯ · ▮▮▮▯
    expect(lit('perf-audio')).toBe(1);
    expect(lit('perf-cpu')).toBe(2);
    expect(lit('perf-ram')).toBe(3);
    // ⚠ The audio thread's longest block of the second, as a tick across its bar.
    expect(screen.getByTestId('perf-audio').querySelector('.wavelyne-perf-tick')).not.toBeNull();
  });

  it('⛔ turns the audio figure amber near the line, and red once a block was late', () => {
    const { rerender } = render(<PerfMeter />);
    expect(screen.getByTestId('perf-audio')).toHaveAttribute('data-tone', 'calm');
    act(() => {
      usePerf.setState({
        reading: {
          ...READING,
          audio: {
            ...READING.audio!,
            load: { ...READING.audio!.load!, meanUs: 4_400, peakUs: 5_000 },
          },
        },
      });
    });
    rerender(<PerfMeter />);
    expect(screen.getByTestId('perf-audio')).toHaveAttribute('data-tone', 'near');
    act(() => {
      usePerf.setState({
        reading: {
          ...READING,
          audio: { ...READING.audio!, load: { ...READING.audio!.load!, late: 1 } },
        },
      });
    });
    rerender(<PerfMeter />);
    expect(screen.getByTestId('perf-audio')).toHaveAttribute('data-tone', 'late');
    expect(screen.getByTestId('perf-audio').getAttribute('data-hint')).toContain(
      'Blocks late in the last second: 1',
    );
  });

  it('⛔ gives every figure its hint, for the status bar and the tooltip', () => {
    render(<PerfMeter />);
    for (const [id, words] of [
      ['perf-rate', '256 samples'],
      ['perf-audio', '17%'],
      ['perf-cpu', '32 threads'],
      ['perf-ram', '9.8 of 16 GB'],
      ['perf-open', 'every process'],
    ] as const) {
      const node = screen.getByTestId(id);
      expect(node.getAttribute('data-hint'), id).toContain(words);
      expect(node.getAttribute('data-tip'), id).not.toBe('');
    }
  });

  it('⚠ draws a dash before the first reading — never a zero that reads as idle', () => {
    act(() => {
      usePerf.setState({ reading: null });
    });
    render(<PerfMeter />);
    expect(text(screen.getByTestId('perf-audio'))).toBe('Audio —');
    expect(text(screen.getByTestId('perf-cpu'))).toBe('CPU — / —');
    expect(text(screen.getByTestId('perf-ram'))).toBe('RAM —');
    expect(screen.getByTestId('perf-ram').querySelectorAll('[data-state="lit"]')).toHaveLength(0);
  });

  it('⛔ is hidden by Settings, or shows only the figures Settings picked', () => {
    act(() => {
      usePreferences.getState().update({
        perfMeter: {
          show: true,
          figures: { audio: true, cpu: false, ram: true },
          reads: 'mean',
        },
      });
    });
    const { rerender } = render(<PerfMeter />);
    expect(screen.queryByTestId('perf-cpu')).toBeNull();
    expect(screen.getByTestId('perf-ram')).toBeInTheDocument();
    act(() => {
      usePreferences.getState().update({
        perfMeter: { ...usePreferences.getState().perfMeter, show: false },
      });
    });
    rerender(<PerfMeter />);
    expect(screen.queryByTestId('perf-meter')).toBeNull();
  });
});

describe('the ▾ and its detail', () => {
  it('⛔⛔ opens the detail and arms the engine’s timing; Escape shuts it, disarms it, and gives focus back', async () => {
    render(<PerfMeter />);
    const open = screen.getByTestId('perf-open');
    expect(open).toHaveAttribute('aria-expanded', 'false');
    expect(open).not.toHaveAttribute('data-on');
    await act(async () => {
      fireEvent.click(open);
      await Promise.resolve();
    });
    expect(open).toHaveAttribute('aria-expanded', 'true');
    expect(open).toHaveAttribute('data-on', 'true');
    expect(callBackend).toHaveBeenCalledWith('perf_detail', { open: true });
    const detail = screen.getByTestId('perf-detail');
    expect(detail).toHaveAttribute('role', 'dialog');
    expect(document.activeElement).toBe(detail);
    await act(async () => {
      fireEvent.keyDown(detail, { key: 'Escape' });
      await Promise.resolve();
    });
    expect(screen.queryByTestId('perf-detail')).toBeNull();
    expect(callBackend).toHaveBeenLastCalledWith('perf_detail', { open: false });
    expect(document.activeElement).toBe(open);
  });

  it('⚠ shuts on a press outside it', async () => {
    render(<PerfMeter />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('perf-open'));
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.mouseDown(document.body);
      await Promise.resolve();
    });
    expect(screen.queryByTestId('perf-detail')).toBeNull();
    expect(callBackend).toHaveBeenLastCalledWith('perf_detail', { open: false });
  });

  it('⛔ its first row picks the mean or the peak, and the compact figures follow', async () => {
    render(<PerfMeter />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('perf-open'));
      await Promise.resolve();
    });
    const reads = within(screen.getByTestId('perf-reads'));
    expect(reads.getByRole('radio', { name: 'Mean' })).toHaveAttribute('aria-checked', 'true');
    act(() => {
      fireEvent.click(reads.getByRole('radio', { name: 'Peak' }));
    });
    expect(usePreferences.getState().perfMeter.reads).toBe('peak');
    // ⛔ The audio thread's longest block, and the highest CPU of the last minute.
    expect(text(screen.getByTestId('perf-audio'))).toBe('Audio 17%');
    expect(text(screen.getByTestId('perf-cpu'))).toBe('CPU 9% / 40%');
  });

  it('⛔ shows the audio thread: mean, peak and budget, late blocks, dropouts, buffer, rate and latency', async () => {
    render(<PerfMeter />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('perf-open'));
      await Promise.resolve();
    });
    expect(text(screen.getByTestId('perf-mean-block'))).toBe('Mean block 0.16 ms');
    expect(text(screen.getByTestId('perf-peak-block'))).toBe('Longest block 0.9 ms');
    expect(text(screen.getByTestId('perf-budget'))).toBe('Budget per block 5.33 ms');
    expect(text(screen.getByTestId('perf-late'))).toBe('Late blocks, last second 0');
    // ⛔ The status bar's dropout counter — one source.
    expect(text(screen.getByTestId('perf-xruns'))).toBe('Dropouts since cleared 2');
    expect(text(screen.getByTestId('perf-buffer'))).toBe('Buffer 256 samples');
    expect(text(screen.getByTestId('perf-sample-rate'))).toBe('Sample rate 48 kHz');
    expect(text(screen.getByTestId('perf-latency'))).toBe('Plugin latency 10 ms · 480 samples');
  });

  it('⛔ graphs the last 60 seconds of each of the three, a gap where nothing ran', async () => {
    render(<PerfMeter />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('perf-open'));
      await Promise.resolve();
    });
    for (const id of ['perf-graph-audio', 'perf-graph-cpu', 'perf-graph-ram']) {
      expect(screen.getByTestId(id).querySelectorAll('.plot-line').length, id).toBeGreaterThan(0);
    }
    // ⚠ The audio's mean is two runs either side of the second with no device.
    expect(
      screen
        .getByTestId('perf-graph-audio')
        .querySelectorAll('svg [data-series="first"] .plot-line'),
    ).toHaveLength(2);
  });

  it('⛔ names every process — the app, each plugin sandbox by its plugin, the sidecars', async () => {
    render(<PerfMeter />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('perf-open'));
      await Promise.resolve();
    });
    const rows = [...screen.getByTestId('perf-processes').querySelectorAll('tbody tr')].map((row) =>
      text(row),
    );
    expect(rows).toEqual([
      'Freally Wavelyne 4% 1 GB',
      'Pro Reverb (plugin sandbox) 2% 307 MB',
      'Phone server (MixSir) 1% 102 MB',
    ]);
  });

  it('⛔ lists the five heaviest tracks and devices once the engine has timed them — measuring until then', async () => {
    render(<PerfMeter />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('perf-open'));
      await Promise.resolve();
    });
    expect(screen.getByTestId('perf-heavy-tracks-none')).toHaveTextContent('Measuring…');
    act(() => {
      usePerf.setState({
        reading: {
          ...READING,
          heaviest: {
            tracks: [{ name: 'Vocals', track: null, meanUs: 1_200, share: 0.22 }],
            devices: [{ name: 'Whetstone', track: 'Vocals', meanUs: 900, share: 0.17 }],
          },
        },
      });
    });
    expect(text(screen.getByTestId('perf-heavy-tracks'))).toBe('Vocals 1.2 ms 22%');
    expect(text(screen.getByTestId('perf-heavy-devices'))).toBe('Whetstone on Vocals 0.9 ms 17%');
  });

  it('⛔ shows the machine: each thread’s load, memory used, available and committed', async () => {
    render(<PerfMeter />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('perf-open'));
      await Promise.resolve();
    });
    const threads = screen.getByTestId('perf-threads').querySelectorAll('li');
    expect(threads).toHaveLength(32);
    expect(threads[16]).toHaveAttribute('aria-label', 'Thread 17: 50%');
    expect(text(screen.getByTestId('perf-memory'))).toBe(
      'In use 9.8 GB Available 6.2 GB Committed 14.2 GB Installed 16 GB',
    );
  });

  it('⚠ says committed memory honestly — a bound under the installed, or not kept at all', async () => {
    act(() => {
      usePerf.setState({
        reading: {
          ...READING,
          memory: { ...READING.memory, committed: 16 * GB, committedExact: false },
        },
      });
    });
    const { unmount } = render(<PerfMeter />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('perf-open'));
      await Promise.resolve();
    });
    expect(text(screen.getByTestId('perf-committed'))).toBe('Committed under 16 GB');
    act(() => {
      usePerf.setState({
        reading: { ...READING, memory: { ...READING.memory, committed: null } },
      });
    });
    expect(text(screen.getByTestId('perf-committed'))).toBe('Committed not kept by this system');
    unmount();
  });

  it('⛔ disarms the timing when the meter leaves the bar with its detail open', async () => {
    const { unmount } = render(<PerfMeter />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('perf-open'));
      await Promise.resolve();
    });
    callBackend.mockClear();
    await act(async () => {
      unmount();
      await Promise.resolve();
    });
    expect(callBackend).toHaveBeenCalledWith('perf_detail', { open: false });
  });
});

describe('⛔ the detail’s graphs, in the fleet’s pen (TASK-679I)', () => {
  it('⛔ draws the mean lit over a fill of light and the peak dotted, in the plot kit’s parts', async () => {
    render(<PerfMeter />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('perf-open'));
      await Promise.resolve();
    });
    const graph = screen.getByTestId('perf-graph-cpu');
    expect(graph.querySelectorAll('polyline')).toHaveLength(0);
    const mean = graph.querySelector('svg [data-series="first"]');
    expect(mean?.querySelector('.plot-fill')).not.toBeNull();
    expect(mean?.querySelector('.plot-line')).not.toBeNull();
    const peak = graph.querySelector('svg [data-series="second"]');
    expect(peak?.querySelector('.plot-line[data-kind="dotted"]')).not.toBeNull();
    // ⚠ The light's gradients, defined in the plot.
    expect(graph.querySelector('linearGradient')).not.toBeNull();
  });
});
