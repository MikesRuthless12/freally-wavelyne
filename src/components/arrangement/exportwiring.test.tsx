/**
 * ⛔⛔ **THE EXPORT BAR IS CONNECTED TO SOMETHING** — TASK-097A.
 *
 * ▶ **This is the gate for a mechanism that had no producer and no consumer for
 * two phases.** `Bouncing`, `overallFraction`, `fileFraction` and
 * `absorbBouncing` were all built and all unit-tested; nothing in Rust ever made
 * one, nothing carried one across the seam, and nothing drew one. The unit tests
 * passed the whole time, because each half was correct on its own.
 *
 * ⛔ **So every assertion here crosses the seam the product actually uses** — a
 * `MeterSnapshot`, through `absorbBouncing`, into the store, onto the screen.
 * A test that wrote the store directly would prove exactly what the old ones
 * proved: nothing about whether anything is connected.
 */

import { act, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import i18n from '../../i18n';
import { EXPORT_NONE, EXPORT_STARTING_PLUGINS } from '../../lib/meterBridge';
import { absorbBouncing, resetExportForTest, useExportOptions } from '../../state/exporting';
import { idleSnapshot } from '../../test/snapshot';

import { ExportBar } from './ExportBar';

afterEach(() => {
  resetExportForTest();
});

/** One frame of the courier, as the backend writes it. */
function courier(file: number, files: number, permille: number) {
  return idleSnapshot({ exportFile: file, exportFiles: files, exportPermille: permille });
}

describe('the export bar reads the meter courier', () => {
  it('⛔ draws nothing when no export is running', () => {
    act(() => {
      absorbBouncing(courier(0, 0, 0));
    });
    render(<ExportBar />);
    expect(screen.queryByTestId('export-progress')).not.toBeInTheDocument();
  });

  it('⛔⛔ a courier frame reaches the screen', () => {
    act(() => {
      absorbBouncing(courier(7, 24, 500));
    });
    render(<ExportBar />);

    const bar = screen.getByTestId('export-progress');
    expect(bar).toBeVisible();
    // ⛔ "File 7 of 24" — the number TASK-097A asks for in as many words.
    expect(screen.getByTestId('export-which').textContent).toContain('7');
    expect(screen.getByTestId('export-which').textContent).toContain('24');
  });

  it('⛔ the OVERALL bar is not the per-file one, and both are on screen', () => {
    // ⚠ Halfway through the seventh of twenty-four is 50 % of a file and 27 %
    // of the job — twenty minutes apart, and one bar is ambiguous between them.
    act(() => {
      absorbBouncing(courier(7, 24, 500));
    });
    render(<ExportBar />);

    expect(screen.getByTestId('export-overall')).toHaveAttribute('aria-valuenow', '27');
    expect(screen.getByTestId('export-file-percent').textContent).toContain('50');
  });

  it('⛔ the bar goes away when the export ends rather than sitting full', () => {
    act(() => {
      absorbBouncing(courier(24, 24, 1_000));
    });
    const { rerender } = render(<ExportBar />);
    expect(screen.getByTestId('export-progress')).toBeVisible();

    act(() => {
      absorbBouncing(courier(0, 0, 0));
    });
    rerender(<ExportBar />);
    // ⚠ A full bar that never leaves is a control saying *something happened
    // once* — the rule `ConvertBar` already follows.
    expect(screen.queryByTestId('export-progress')).not.toBeInTheDocument();
  });

  it('⛔ file 0 is the OFF state, not the first file', () => {
    // ⚠ The courier is 1-based precisely so these two are different values. A
    // zero-based one would make "no export" and "writing the first stem"
    // indistinguishable on the wire.
    act(() => {
      absorbBouncing(courier(0, 24, 500));
    });
    expect(useExportOptions.getState().bouncing).toBeNull();
  });

  it('⚠ a frame that changed nothing does not write the store', () => {
    // ⚠ This runs at frame rate. An unconditional `setState` is sixty store
    // writes and sixty listener sweeps a second for three numbers that move a
    // handful of times — the rule `state/drop.ts` follows on this channel.
    act(() => {
      absorbBouncing(courier(3, 9, 250));
    });
    const first = useExportOptions.getState().bouncing;
    act(() => {
      absorbBouncing(courier(3, 9, 250));
    });
    expect(useExportOptions.getState().bouncing).toBe(first);
  });

  it('a frame that DID change writes it', () => {
    act(() => {
      absorbBouncing(courier(3, 9, 250));
    });
    const first = useExportOptions.getState().bouncing;
    act(() => {
      absorbBouncing(courier(3, 9, 251));
    });
    expect(useExportOptions.getState().bouncing).not.toBe(first);
    expect(useExportOptions.getState().bouncing?.permille).toBe(251);
  });
});

/**
 * ⛔⛔ **TASK-368B — THE SECONDS BEFORE FILE 1, WHILE THE EXPORT STARTS ITS
 * PLUGINS.**
 *
 * ▶ An export runs every hosted plugin in a sandbox of its own, and starting
 * them — a process each, its state handed over, activated — can take seconds
 * before the first file begins. The page showed nothing for them, which reads
 * as an export that never started. ⚠ Through the courier, as everything here
 * is: layout 9's `exportState`.
 */
describe('the export bar says when an export is starting its plugins', () => {
  it('⛔⛔ a courier frame saying so reaches the screen', () => {
    act(() => {
      absorbBouncing(idleSnapshot({ exportState: EXPORT_STARTING_PLUGINS }));
    });
    render(<ExportBar />);

    const starting = screen.getByTestId('export-starting');
    expect(starting).toBeVisible();
    expect(starting).toHaveAttribute('role', 'status');
    expect(i18n.exists('export.startingPlugins')).toBe(true);
    expect(starting.textContent).toBe(i18n.t('export.startingPlugins'));
    // ⚠ No file is being written yet, so there is no bar to draw.
    expect(screen.queryByTestId('export-overall')).not.toBeInTheDocument();
  });

  it('⛔ it gives way to the bar when the first file starts', () => {
    act(() => {
      absorbBouncing(idleSnapshot({ exportState: EXPORT_STARTING_PLUGINS }));
    });
    const { rerender } = render(<ExportBar />);
    expect(screen.getByTestId('export-starting')).toBeVisible();

    act(() => {
      absorbBouncing(courier(1, 3, 0));
    });
    rerender(<ExportBar />);
    expect(screen.queryByTestId('export-starting')).not.toBeInTheDocument();
    expect(screen.getByTestId('export-progress')).toBeVisible();
  });

  it('⛔ and nothing is drawn once the courier is back at rest', () => {
    act(() => {
      absorbBouncing(idleSnapshot({ exportState: EXPORT_STARTING_PLUGINS }));
    });
    const { rerender } = render(<ExportBar />);
    act(() => {
      absorbBouncing(idleSnapshot({ exportState: EXPORT_NONE }));
    });
    rerender(<ExportBar />);
    expect(screen.queryByTestId('export-starting')).not.toBeInTheDocument();
    expect(useExportOptions.getState().starting).toBe(false);
  });

  it('⚠ a frame that changed nothing does not write the store', () => {
    act(() => {
      absorbBouncing(idleSnapshot({ exportState: EXPORT_STARTING_PLUGINS }));
    });
    const before = useExportOptions.getState();
    act(() => {
      absorbBouncing(idleSnapshot({ exportState: EXPORT_STARTING_PLUGINS }));
    });
    expect(useExportOptions.getState()).toBe(before);
  });
});
