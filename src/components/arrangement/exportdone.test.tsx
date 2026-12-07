/**
 * ⛔⛔ **A FINISHED COMPANION EXPORT SAYS WHAT IT KEPT BACK AND WHAT IT WROTE ANYWAY** — 425.2
 * (CR10).
 *
 * ▶ `export_companion` answers a `CompanionReport`, and the page threw it away: a classic's
 * melody, counter or bass kept in Wavelyne rather than written as MIDI (`keptInApp`), and a
 * muted part written all the same (`renderedMuted`), were said only in the folder's README.txt —
 * so a producer handing the folder on learned of a missing part from the collaborator. ⚠ Each
 * assertion crosses the seam the product uses: the command's answer, through
 * `exportCompanion()`, into the store, onto the screen.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import type { CompanionReport } from '../../bindings/CompanionReport';

const answers = vi.hoisted(() => [] as { value?: unknown; error?: string }[]);

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve(answers.shift() ?? {})),
  hasBackend: vi.fn(() => true),
}));

const { exportCompanion } = await import('../../state/project');
const { useProject } = await import('../../state/seam');
const { CompanionDone } = await import('./ExportBar');

const REPORT: CompanionReport = {
  folder: 'C:/Exports/Song.wavelyne.export',
  master: true,
  stems: 4,
  midi: 2,
  renderedMuted: ['Pad', 'Choir'],
  keptInApp: ['Melody', 'Bass'],
};

async function exported(answer: { value?: unknown; error?: string }): Promise<void> {
  answers.push(answer);
  await act(async () => {
    await exportCompanion();
  });
}

beforeEach(() => {
  answers.length = 0;
  useProject.setState({ problem: undefined, companion: null });
});

describe('⛔⛔ what a companion export kept back, said on screen', () => {
  it('⛔ a report with both lists says both, each part by name', async () => {
    await exported({ value: REPORT });
    render(<CompanionDone />);
    const line = screen.getByTestId('export-companion-done');
    expect(line.textContent).toContain('Kept in Wavelyne, not written as MIDI: Melody and Bass');
    expect(line.textContent).toContain('Muted, written anyway: Pad and Choir');
  });

  it('⚠ one list alone is one line', async () => {
    await exported({ value: { ...REPORT, renderedMuted: [] } });
    render(<CompanionDone />);
    const line = screen.getByTestId('export-companion-done');
    expect(line.textContent).toContain('Melody and Bass');
    expect(line.textContent).not.toContain('Muted, written anyway');
  });

  it('an export that kept nothing back and wrote nothing muted says nothing', async () => {
    await exported({ value: { ...REPORT, renderedMuted: [], keptInApp: [] } });
    render(<CompanionDone />);
    expect(screen.queryByTestId('export-companion-done')).not.toBeInTheDocument();
  });

  it('⛔ the ✕ puts it away', async () => {
    await exported({ value: REPORT });
    render(<CompanionDone />);
    fireEvent.click(screen.getByTestId('export-companion-dismiss'));
    expect(screen.queryByTestId('export-companion-done')).not.toBeInTheDocument();
  });

  it('⚠ the next press clears the last report — cancelled or refused, it is not this one', async () => {
    await exported({ value: REPORT });
    await exported({ value: null });
    expect(useProject.getState().companion).toBeNull();
    await exported({ value: REPORT });
    await exported({ error: 'the folder could not be written' });
    expect(useProject.getState().companion).toBeNull();
    render(<CompanionDone />);
    expect(screen.queryByTestId('export-companion-done')).not.toBeInTheDocument();
  });
});
