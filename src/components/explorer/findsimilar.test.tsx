/**
 * ⛔⛔ TASK-484/485 — **Find Similar, the explorer's panel**: opened, it brings the index up to
 * date (a bar that is a number); *Find similar* searches the chosen sound or loop; every row
 * says its score and its reasons in words; and the pair is heard as A, B or A+B.
 *
 * ⚠ The matching is Rust's and is measured there, on the corpus
 * (`crates/wavelyne-explorer/tests/find_similar_finds_its_variants.rs`); this holds the page
 * to what it sends and what it says.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { ExplorerPanel } from './ExplorerPanel';
import { FindSimilar } from './FindSimilar';
import { resetBrowserForTest, useBrowser } from '../../state/browser';
import { usePlugins } from '../../state/plugins';
import { resetPreviewForTest, resetPreviewTicketForTest, usePreview } from '../../state/preview';

vi.mock('../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve(undefined)),
}));

const { callBackend } = await import('../../lib/backend');

const LISTING = {
  path: '/lib',
  parent: null,
  hasRoot: true,
  entries: [
    { name: 'kick.wav', path: '/lib/kick.wav', kind: 'audio' as const },
    { name: 'groove.mid', path: '/lib/groove.mid', kind: 'midi' as const },
    { name: 'deeper', path: '/lib/deeper', kind: 'folder' as const },
  ],
};

const INDEXED = { scanning: null, sounds: 1200, loops: 30, unprinted: 0 };

const FOUND = {
  rows: [
    {
      path: '/lib/b/kick copy.wav',
      name: 'kick copy.wav',
      folder: 'b',
      midi: false,
      score: 96,
      tier: 'nearExact',
      reasons: [
        { kind: 'gain', db: -6 },
        { kind: 'offset', ms: 120 },
      ],
      lagMs: 120,
    },
  ],
  refused: null,
  indexed: 1230,
  tookMs: 40,
};

function answers(overrides: Record<string, unknown> = {}) {
  vi.mocked(callBackend).mockImplementation((command: string) => {
    const table: Record<string, unknown> = {
      find_similar_scan: INDEXED,
      find_similar_state: INDEXED,
      find_similar_search: FOUND,
      find_similar_audition: true,
      ...overrides,
    };
    return Promise.resolve(table[command]);
  });
}

const calls = (command: string) =>
  vi.mocked(callBackend).mock.calls.filter(([name]) => name === command);

beforeEach(() => {
  resetBrowserForTest();
  resetPreviewForTest();
  resetPreviewTicketForTest();
  vi.mocked(callBackend).mockReset();
  answers();
  useBrowser.setState({ listing: LISTING });
});

async function opened() {
  render(<FindSimilar />);
  fireEvent.click(screen.getByTestId('find-similar-open'));
  await screen.findByTestId('find-similar-indexed');
}

describe('⛔ Find Similar in the explorer', () => {
  it('⛔ is in the explorer panel — a panel nothing mounts is not a feature', () => {
    usePlugins.setState({ loaded: true });
    render(<ExplorerPanel />);
    expect(screen.getByTestId('find-similar')).toBeInTheDocument();
  });

  it('draws shut, and opened brings the index up to date once', async () => {
    render(<FindSimilar />);
    expect(screen.queryByTestId('find-similar-body')).toBeNull();
    expect(screen.getByTestId('find-similar-open')).toHaveAttribute('aria-pressed', 'false');

    fireEvent.click(screen.getByTestId('find-similar-open'));
    const line = await screen.findByTestId('find-similar-indexed');
    expect(calls('find_similar_scan')).toHaveLength(1);
    expect(line.textContent).toContain('1,200');
    expect(line.textContent).toContain('30');
    expect(screen.getByTestId('find-similar-open')).toHaveAttribute('aria-pressed', 'true');
  });

  it('⛔ searches the chosen sound and says each row in words: its score, its tier, its reasons', async () => {
    await opened();
    fireEvent.click(screen.getByTestId('find-similar-find'));
    const row = await screen.findByTestId('find-similar-row-kick copy.wav');

    expect(calls('find_similar_search')[0]?.[1]).toEqual({ file: '/lib/kick.wav' });
    expect(row.textContent).toContain('96');
    expect(row.textContent).toContain('Same sound');
    // ⚠ Measured, in words: a true minus sign, and the offset said as a direction.
    expect(row.textContent).toContain('−6 dB');
    expect(row.textContent).toContain('120 ms later');
    expect(row.textContent).not.toContain('similar.');
  });

  it('⛔ hears a row as A, B or A+B — the switch is what is sent', async () => {
    await opened();
    fireEvent.click(screen.getByTestId('find-similar-find'));
    await screen.findByTestId('find-similar-row-kick copy.wav');

    fireEvent.click(screen.getByTestId('find-similar-hear-kick copy.wav'));
    expect(calls('find_similar_audition').at(-1)?.[1]).toEqual({
      file: '/lib/kick.wav',
      otherFile: '/lib/b/kick copy.wav',
      side: 'both',
      lagMs: 120,
    });

    const switcher = screen.getByTestId('find-similar-side');
    fireEvent.click(screen.getByRole('radio', { name: 'B: the look-alike' }));
    expect(switcher.querySelector('[aria-checked="true"]')?.textContent).toContain('B');
    fireEvent.click(screen.getByTestId('find-similar-hear-kick copy.wav'));
    expect(calls('find_similar_audition').at(-1)?.[1]).toMatchObject({ side: 'b' });
  });

  it('⛔ A is the reference a row was found for — after the explorer moves to another folder too', async () => {
    // ⛔ 488.2 (R7-2): the audition sent whatever the selector showed NOW. ▶ Browse to another
    // folder with the results up and the selector falls to that folder's first sound — and A
    // played a file the row was never compared with, A+B lined up by another pair's lag.
    await opened();
    fireEvent.click(screen.getByTestId('find-similar-find'));
    await screen.findByTestId('find-similar-row-kick copy.wav');

    act(() => {
      useBrowser.setState({
        listing: {
          path: '/other',
          parent: null,
          hasRoot: true,
          entries: [{ name: 'snare.wav', path: '/other/snare.wav', kind: 'audio' as const }],
        },
      });
    });
    fireEvent.click(screen.getByTestId('find-similar-hear-kick copy.wav'));
    expect(calls('find_similar_audition').at(-1)?.[1]).toMatchObject({
      file: '/lib/kick.wav',
      otherFile: '/lib/b/kick copy.wav',
    });
  });

  it('⛔ an answer for a reference no longer chosen is never shown under the new one', async () => {
    // ⛔ 488.2 (R7-2): choosing another reference clears the rows — and the search still in
    // flight for the old one then put ITS rows back, under the new reference's name.
    let answer: (value: unknown) => void = () => undefined;
    vi.mocked(callBackend).mockImplementation((command: string) => {
      if (command === 'find_similar_search') {
        return new Promise((resolve) => {
          answer = resolve;
        });
      }
      return Promise.resolve(command === 'find_similar_audition' ? true : INDEXED);
    });
    await opened();
    fireEvent.click(screen.getByTestId('find-similar-find'));
    await screen.findByTestId('find-similar-busy');

    fireEvent.click(screen.getByTestId('find-similar-reference'));
    fireEvent.click(await screen.findByRole('option', { name: 'groove.mid' }));
    expect(screen.getByTestId('find-similar-reference')).toHaveAttribute(
      'data-value',
      '/lib/groove.mid',
    );
    await act(async () => {
      answer(FOUND);
      await Promise.resolve();
    });
    expect(screen.queryByTestId('find-similar-rows')).toBeNull();
    expect(screen.getByTestId('find-similar-find')).toBeEnabled();
  });

  it('⛔ what a row plays is what the player shows — so its transport can stop it', async () => {
    // ⛔ 488.2 (R7-7): the audition replaced the preview voice's sound and told the player
    // nothing. ▶ Its title and waveform stayed the last file's — or *nothing*, with Play, Stop
    // and Loop disabled while A+B played (looped, if the loop was on) — and Grain Layers' *take
    // the previewed file* took a file nobody was hearing. TASK-091's recorded bug, again.
    await opened();
    fireEvent.click(screen.getByTestId('find-similar-find'));
    await screen.findByTestId('find-similar-row-kick copy.wav');

    fireEvent.click(screen.getByTestId('find-similar-hear-kick copy.wav'));
    await waitFor(() => {
      expect(usePreview.getState().loaded).toEqual({
        label: 'kick.wav + kick copy.wav',
        kind: 'file',
      });
    });
    expect(calls('preview_shape').length).toBeGreaterThan(0);

    fireEvent.click(screen.getByRole('radio', { name: 'B: the look-alike' }));
    fireEvent.click(screen.getByTestId('find-similar-hear-kick copy.wav'));
    await waitFor(() => {
      expect(usePreview.getState().loaded).toEqual({
        label: 'kick copy.wav',
        kind: 'file',
        path: '/lib/b/kick copy.wav',
      });
    });

    // ⚠ One the backend overtook says nothing; one it could not play is said.
    answers({ find_similar_audition: { stale: true } });
    fireEvent.click(screen.getByTestId('find-similar-hear-kick copy.wav'));
    await act(async () => {
      await Promise.resolve();
    });
    expect(usePreview.getState().loaded?.label).toBe('kick copy.wav');
    answers({ find_similar_audition: false });
    fireEvent.click(screen.getByTestId('find-similar-hear-kick copy.wav'));
    await waitFor(() => {
      expect(usePreview.getState().refusal).toBe('unreadable');
    });
  });

  it('⛔ a scan in progress is a bar with a number — never a spinner — and it can be stopped', async () => {
    answers({
      find_similar_scan: { ...INDEXED, scanning: { done: 4, total: 10, current: 'snare.wav' } },
    });
    render(<FindSimilar />);
    fireEvent.click(screen.getByTestId('find-similar-open'));
    const bar = await screen.findByTestId('find-similar-bar');
    expect(bar).toHaveAttribute('value', '4');
    expect(bar).toHaveAttribute('max', '10');
    expect(screen.getByTestId('find-similar-scanning').textContent).toContain('snare.wav');

    fireEvent.click(screen.getByTestId('find-similar-stop'));
    expect(calls('find_similar_cancel')).toHaveLength(1);
    // ⚠ And it asks again while the scan runs.
    await waitFor(() => {
      expect(calls('find_similar_state').length).toBeGreaterThan(0);
    });
  });

  it('says why when the reference is refused, and when nothing looks like it', async () => {
    answers({ find_similar_search: { rows: [], refused: 'silent', indexed: 0, tookMs: 0 } });
    await opened();
    fireEvent.click(screen.getByTestId('find-similar-find'));
    expect((await screen.findByTestId('find-similar-refused')).textContent).toContain('silent');

    answers({ find_similar_search: { rows: [], refused: null, indexed: 1230, tookMs: 5 } });
    fireEvent.click(screen.getByTestId('find-similar-find'));
    expect((await screen.findByTestId('find-similar-none')).textContent).toContain('1,230');
  });

  it('⛔ a folder with nothing to search says so, and the key is disabled', async () => {
    useBrowser.setState({ listing: { ...LISTING, entries: [LISTING.entries[2]!] } });
    await opened();
    expect(screen.getByTestId('find-similar-no-reference')).toBeInTheDocument();
    expect(screen.getByTestId('find-similar-find')).toBeDisabled();
  });

  it('says its honest limits where the results are (NFR-005)', async () => {
    await opened();
    expect(screen.getByTestId('find-similar-limits').textContent).toContain('3 semitones');
  });
});
