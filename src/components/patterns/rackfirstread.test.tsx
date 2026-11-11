/**
 * ⛔⛔ **THE OPEN PATTERN'S STEPS, WHEREVER THE OPEN PATTERN CAME FROM** —
 * R5C-1, M3's closeout round five (2026-10-31).
 *
 * ▶ `patternrack::view` gives steps ONLY to the pattern the read names. The
 * first read names none, and a read after the open pattern was removed — or
 * another project opened — names one that is gone; the rack then opened
 * `patterns[0]` itself and never read again, so every row drew with no steps.
 * ⚠ The mock answers as Rust does: steps on `args.open`'s rows and no other.
 */

import { act, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { PatternRackRow } from '../../bindings/PatternRackRow';
import type { PatternRackView } from '../../bindings/PatternRackView';

const { asks, project } = vi.hoisted(() => ({
  asks: [] as { name: string; args: Record<string, unknown> | undefined }[],
  /** The patterns the model holds now. */
  project: { patterns: ['pattern-1', 'pattern-2'] },
}));

function aRow(stepping: boolean): PatternRackRow {
  return {
    track: 'track-keys',
    name: 'Keys',
    kind: 'midi',
    devices: 1,
    clip: null,
    clipName: 'Verse',
    clipContent: null,
    sketch: [],
    drumKit: false,
    choices: [],
    source: 'part-keys',
    lengthTicks: 3840,
    part: 'part-keys',
    parts: [{ id: 'part-keys', name: 'Verse' }],
    parked: false,
    steps: stepping
      ? {
          notes: [],
          truncated: false,
          note: 60,
          drumKit: false,
          lanes: [],
          machine: null,
          plays: [],
          swing: 0,
        }
      : null,
  };
}

/** `patternrack::view(project, open)`: a row carries steps only when `open` names its pattern. */
function viewFor(open: unknown): PatternRackView {
  return {
    patterns: project.patterns.map((id) => ({
      id,
      name: id,
      rows: [aRow(open === id)],
      bars: 1,
      grid: 16,
      lengthTicks: 3840,
      stepTicks: 240,
      steps: 16,
      swing: 0,
      maxSteps: 256,
      barSteps: 16,
    })),
    tracks: [{ id: 'track-keys', name: 'Keys', kind: 'midi' }],
    maxRows: 512,
    maxPatterns: 512,
    ppq: 960,
  };
}

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    return Promise.resolve(name === 'pattern_rack' ? viewFor(args?.open) : undefined);
  }),
  callBackendResult: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    return Promise.resolve({ value: name === 'pattern_rack_edit' ? {} : undefined });
  }),
  hasBackend: vi.fn(() => true),
}));

// ⚠ The seam's answer is absorbed by nothing here.
vi.mock('../../state/seam', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  absorb: vi.fn(),
}));

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (key: string, opts?: { readonly defaultValue?: string }) => opts?.defaultValue ?? key,
  }),
}));

const { PatternRack } = await import('./PatternRack');
const { editPatternRack, resetPatternRackForTest, usePatternRack } =
  await import('../../state/patternrack');
const { useProject } = await import('../../state/project');

/** Which pattern each read of the rack named, in order. */
function readsNamed(): unknown[] {
  return asks.filter((one) => one.name === 'pattern_rack').map((one) => one.args?.open);
}

/** The open pattern's row draws its steps. */
async function stepsDrawn(why: string): Promise<void> {
  await waitFor(() => {
    expect(
      screen.queryByTestId('rack-steps-track-keys'),
      `⛔⛔ ${why} — the reads named ${JSON.stringify(readsNamed())}`,
    ).not.toBeNull();
  });
}

describe('⛔⛔ R5C-1 — the open pattern draws its steps however it was opened', () => {
  beforeEach(() => {
    asks.length = 0;
    project.patterns = ['pattern-1', 'pattern-2'];
    resetPatternRackForTest();
  });

  it('⛔⛔ the rack opened for the first time draws the steps of the pattern it opens', async () => {
    render(<PatternRack />);
    await stepsDrawn('the first pattern opened with no steps');
    expect(usePatternRack.getState().open).toBe('pattern-1');
    // ⚠ The second read named the pattern the first one opened.
    expect(readsNamed()).toEqual([null, 'pattern-1']);
  });

  it('⛔⛔ removing the open pattern opens the next one WITH its steps', async () => {
    usePatternRack.setState({ open: 'pattern-2' });
    render(<PatternRack />);
    await stepsDrawn('the pattern opened by the producer drew no steps');
    // ⚠ The model after `removePattern pattern-2`: only pattern-1 is left.
    project.patterns = ['pattern-1'];
    await act(async () => {
      await editPatternRack({ kind: 'removePattern', pattern: 'pattern-2' });
    });
    expect(usePatternRack.getState().open).toBe('pattern-1');
    await stepsDrawn('the pattern opened in place of the removed one drew no steps');
  });

  it('⛔⛔ another project opened draws ITS first pattern’s steps', async () => {
    usePatternRack.setState({ open: 'pattern-2' });
    render(<PatternRack />);
    await stepsDrawn('the pattern opened by the producer drew no steps');
    // ⚠ Another project: none of its patterns is the one that was open.
    project.patterns = ['other-1', 'other-2'];
    act(() => {
      useProject.setState({
        summary: {
          name: 'Another song',
          path: null,
          dirty: false,
          readOnly: false,
          trackCount: 1,
          clipCount: 0,
          patternCount: 2,
          canUndo: false,
          canRedo: false,
          undoLabelKey: null,
          redoLabelKey: null,
          operations: 0,
          flushIntervalMs: 3000,
        },
      });
    });
    await waitFor(() => {
      expect(usePatternRack.getState().open).toBe('other-1');
    });
    await stepsDrawn('the other project’s first pattern drew no steps');
  });
});
