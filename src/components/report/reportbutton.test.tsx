/**
 * ⛔⛔ **"REPORT THIS" BESIDE AN ERROR LINE** (owner, 2026-10-01) — a Report
 * button beside an error Wavelyne made itself, and nothing beside a refusal:
 * the page's half of `src-tauri/src/report.rs`, against a fake Rust ledger.
 *
 * ⚠ The ledger here is the contract `report_find` and `report_open` keep: Rust
 * answers an id for the exact words of a fault it recorded, `null` for any
 * other words, and opens a page by id alone.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { findReport } from '../../lib/report';
import { acceptEula } from '../../state/eula';
import { usePlugins } from '../../state/plugins';
import { resetPreferencesForTest } from '../../state/preferences';
import { PluginsSection } from '../settings/PluginsSection';

import { ReportButton } from './ReportButton';

type Args = Record<string, unknown> | undefined;
type Answer = { value?: unknown; error?: string };

/** A fake Rust ledger: the words each fault was shown as, and its id. */
const rust = vi.hoisted(() => ({
  faults: new Map<string, number>(),
  opened: [] as number[],
  refusing: false,
}));

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((command: string, args?: Args): Promise<unknown> => {
    if (command !== 'report_find') return Promise.resolve(undefined);
    return Promise.resolve(rust.faults.get(String(args?.message)) ?? null);
  }),
  callBackendResult: vi.fn((command: string, args?: Args): Promise<Answer> => {
    if (command !== 'report_open') return Promise.resolve({});
    if (rust.refusing) return Promise.resolve({ error: 'the report page could not be opened' });
    rust.opened.push(Number(args?.report));
    return Promise.resolve({ value: null });
  }),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: () => true,
}));

/** Let every pending answer land. */
const settle = () =>
  act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });

/** Every command the page sent, by name. */
function commands(): string[] {
  return [...callBackend.mock.calls, ...callBackendResult.mock.calls].map((call) =>
    String(call[0]),
  );
}

const FAULT = 'could not write take-1759300000-0001.wav: Access is denied. (os error 5)';

beforeEach(() => {
  resetPreferencesForTest();
  rust.faults.clear();
  rust.opened.length = 0;
  rust.refusing = false;
  callBackend.mockClear();
  callBackendResult.mockClear();
});

describe('beside an error line', () => {
  it("offers Report for Wavelyne's own failure and opens the fault Rust kept", async () => {
    acceptEula();
    rust.faults.set(FAULT, 4);
    render(<ReportButton message={FAULT} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Report' }));
    await waitFor(() => {
      expect(rust.opened).toEqual([4]);
    });
  });

  it('offers nothing beside a refusal: words Rust never kept as a fault', async () => {
    acceptEula();
    rust.faults.set(FAULT, 4);
    render(<ReportButton message="nothing is armed" />);
    await settle();
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('offers nothing in a build without a report key', async () => {
    // ⚠ Such a build records no fault, so every lookup answers `null`.
    acceptEula();
    render(<ReportButton message={FAULT} />);
    await settle();
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('⛔ offers nothing, and asks nothing, before the agreement is accepted', async () => {
    rust.faults.set(FAULT, 4);
    render(<ReportButton message={FAULT} />);
    await settle();
    expect(screen.queryByRole('button')).toBeNull();
    expect(commands()).not.toContain('report_find');
  });

  it('asks as soon as the agreement is accepted', async () => {
    rust.faults.set(FAULT, 4);
    render(<ReportButton message={FAULT} />);
    await settle();
    act(() => {
      acceptEula();
    });
    expect(await screen.findByRole('button', { name: 'Report' })).toBeTruthy();
  });

  it('offers nothing for no words at all', async () => {
    acceptEula();
    render(<ReportButton message={null} />);
    await settle();
    expect(screen.queryByRole('button')).toBeNull();
    expect(commands()).not.toContain('report_find');
  });

  it('says so, and stays, when the report page could not be opened', async () => {
    acceptEula();
    rust.faults.set(FAULT, 4);
    rust.refusing = true;
    render(<ReportButton message={FAULT} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Report' }));
    expect(await screen.findByText('The report page could not be opened.')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Report' })).toBeTruthy();
    expect(rust.opened).toEqual([]);
  });

  it("never draws an earlier error's report beside new words", async () => {
    acceptEula();
    rust.faults.set('the first failure', 1);
    const { rerender } = render(<ReportButton message="the first failure" />);
    await screen.findByRole('button', { name: 'Report' });
    rerender(<ReportButton message="a refusal after it" />);
    expect(screen.queryByRole('button')).toBeNull();
    await settle();
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('⛔ hands Rust only the id and the language — never the words', async () => {
    acceptEula();
    rust.faults.set(FAULT, 4);
    render(<ReportButton message={FAULT} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Report' }));
    await waitFor(() => {
      expect(rust.opened).toEqual([4]);
    });
    const sent = callBackendResult.mock.calls.find((call) => call[0] === 'report_open');
    expect(Object.keys(sent?.[1] ?? {}).sort()).toEqual(['lang', 'report']);
  });
});

describe('a line that shows `String(error)`', () => {
  // ⚠ `Error: ` is the page's prefix, never Rust's: the fault is the words.
  it('finds the fault behind an "Error: " prefix', async () => {
    acceptEula();
    rust.faults.set(FAULT, 9);
    expect(await findReport(`Error: ${FAULT}`)).toBe(9);
  });

  it('asks again only without `Error: ` — any other prefix is a sentence of its own', async () => {
    acceptEula();
    rust.faults.set(FAULT, 9);
    expect(await findReport(`Failed: ${FAULT}`)).toBeNull();
  });
});

describe('in a real error line', () => {
  it('offers Report for a fault inside the line, and nothing for a refusal', async () => {
    acceptEula();
    rust.faults.set(FAULT, 6);
    usePlugins.setState({ loaded: true, problem: FAULT });
    const { unmount } = render(<PluginsSection />);
    const line = await screen.findByTestId('plugin-paths-problem');
    expect(line).toHaveTextContent(FAULT);
    fireEvent.click(await within(line).findByTestId('report-button'));
    await waitFor(() => {
      expect(rust.opened).toEqual([6]);
    });
    unmount();

    usePlugins.setState({ loaded: true, problem: 'that folder is already in the list' });
    render(<PluginsSection />);
    const refused = await screen.findByTestId('plugin-paths-problem');
    await settle();
    expect(within(refused).queryByTestId('report-button')).toBeNull();
    expect(refused).toHaveTextContent('that folder is already in the list');
  });
});

describe('wired into every line that shows an error', () => {
  /**
   * ⛔ Each error display the brief names, and the words its button is asked
   * about — the same expression the line shows, so the lookup is for exactly
   * the words on screen.
   */
  const LINES: [string, string][] = [
    ['menus/FileMenu.tsx', '<ReportButton message={problem.message} />'],
    ['transport/TransportBar.tsx', '<ReportButton message={error} />'],
    ['explorer/ExplorerPanel.tsx', '<ReportButton message={problem} />'],
    ['patterns/PatternRack.tsx', '<ReportButton message={problem} />'],
    ['room/RoomPanel.tsx', '<ReportButton message={refusal} />'],
    ['room/RoomPanel.tsx', '<ReportButton message={problem !== null ? null : refusal} />'],
    ['settings/UpdatesSection.tsx', '<ReportButton message={phase.reason} />'],
    ['settings/PluginsSection.tsx', '<ReportButton message={problem} />'],
    ['share/SessionCard.tsx', '<ReportButton message={problem} />'],
    ['share/Timelapse.tsx', '<ReportButton message={problem} />'],
    // ⚠ The crash dialog and the crash notice offer their own Report.
    ['report/ReportDialog.tsx', 'data-testid="crash-report"'],
    ['settings/GeneralSection.tsx', 'data-testid="crash-report"'],
  ];

  it.each(LINES)('%s offers Report beside what it shows', (file, wiring) => {
    const source = readFileSync(join(__dirname, '..', file), 'utf8');
    expect(source, `${file} has no Report`).toContain(wiring);
  });
});
