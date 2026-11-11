/**
 * ⛔⛔ **KICK AND BASS MATCH** — TASK-444: a kick picked in the open folder, the rest ranked by
 * Rust (`kick_bass_match`), each row's figures and its retune in words, and a pair auditioned
 * (`kick_bass_audition`) with the retune it was given.
 */
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import i18n from '../../i18n';

import type { KickBassMatch as Match } from '../../bindings/KickBassMatch';

import { callBackend } from '../../lib/backend';
import { useBrowser } from '../../state/browser';
import { resetPreviewForTest, resetPreviewTicketForTest, usePreview } from '../../state/preview';
import { KickBassMatch } from './KickBassMatch';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

const FOLDER = [
  { name: 'kick.wav', path: '/s/kick.wav', kind: 'audio' as const },
  { name: '808 F.wav', path: '/s/808 F.wav', kind: 'audio' as const },
  { name: 'reese.wav', path: '/s/reese.wav', kind: 'audio' as const },
  { name: 'loops', path: '/s/loops', kind: 'folder' as const },
];

const ANSWER: Match = {
  kick: { name: 'kick.wav', settledHz: 43.4, note: ['F1', -10], t20Ms: 180 },
  kickRefused: null,
  rows: [
    {
      path: '/s/808 F.wav',
      name: '808 F.wav',
      root: [43.65, 'F1'],
      score: [91, 99, 88, 70, 100],
      retuneCents: 10,
      target: 'root',
      refused: null,
    },
    {
      path: '/s/reese.wav',
      name: 'reese.wav',
      root: null,
      score: null,
      retuneCents: null,
      target: null,
      refused: 'noPitch',
    },
  ],
  tookMs: 1234,
};

beforeEach(() => {
  useBrowser.setState({ listing: { path: '/s', parent: null, entries: FOLDER, hasRoot: true } });
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve((command === 'kick_bass_match' ? ANSWER : undefined) as never),
  );
});

afterEach(() => {
  vi.clearAllMocks();
});

describe('Kick and Bass Match', () => {
  it('⛔ C9 (488.2): its name follows the language, in its header and as the panel’s name', async () => {
    // ▶ The title and the region's name were the English "Kick and Bass Match" in every language.
    try {
      await act(async () => {
        await i18n.changeLanguage('de');
      });
      render(<KickBassMatch />);
      expect(screen.getByRole('region', { name: 'Kick- und Bass-Abgleich' })).toBe(
        screen.getByTestId('kick-bass-match'),
      );
      expect(screen.getByRole('heading', { name: 'Kick- und Bass-Abgleich' })).toBeTruthy();
    } finally {
      await act(async () => {
        await i18n.changeLanguage('en');
      });
    }
  });

  it('⛔ ranks the folder against the kick and auditions a pair with its retune', async () => {
    render(<KickBassMatch />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('kick-bass-rank'));
      await Promise.resolve();
    });
    expect(callBackend).toHaveBeenCalledWith('kick_bass_match', {
      kick: '/s/kick.wav',
      basses: ['/s/808 F.wav', '/s/reese.wav'],
    });
    const row = screen.getByTestId('kick-bass-row-808 F.wav');
    expect(row.textContent).toContain('91');
    expect(row.textContent).toContain('+10 ¢');
    expect(screen.getByTestId('kick-bass-row-reese.wav').textContent).toContain('Can');
    expect(screen.getByTestId('kick-bass-kick-read').textContent).toContain('F1');
    await act(async () => {
      fireEvent.click(screen.getByTestId('kick-bass-hear-808 F.wav'));
      await Promise.resolve();
    });
    expect(callBackend).toHaveBeenCalledWith('kick_bass_audition', {
      kick: '/s/kick.wav',
      bass: '/s/808 F.wav',
      cents: 10,
    });
    expect(screen.getByTestId('kick-bass-hear-reese.wav')).toBeDisabled();
  });

  it('⛔ R4-7: never offers a folder named like a sound as a kick or a bass', async () => {
    useBrowser.setState({
      listing: {
        path: '/s',
        parent: null,
        entries: [
          ...FOLDER,
          { name: 'one shots.wav', path: '/s/one shots.wav', kind: 'folder' as const },
        ],
        hasRoot: true,
      },
    });
    render(<KickBassMatch />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('kick-bass-rank'));
      await Promise.resolve();
    });
    expect(callBackend).toHaveBeenCalledWith('kick_bass_match', {
      kick: '/s/kick.wav',
      basses: ['/s/808 F.wav', '/s/reese.wav'],
    });
  });

  it('⛔ R4-8: a ranking that lands after the kick changed is not shown as the new kick’s', async () => {
    let land: (answer: Match) => void = () => undefined;
    vi.mocked(callBackend).mockImplementation((command: string) =>
      command === 'kick_bass_match'
        ? new Promise<Match>((resolve) => {
            land = resolve;
          })
        : Promise.resolve(undefined),
    );
    render(<KickBassMatch />);
    fireEvent.click(screen.getByTestId('kick-bass-rank'));
    // ⚠ While the folder is read for kick.wav, the producer picks another kick.
    fireEvent.click(screen.getByTestId('kick-bass-kick'));
    fireEvent.click(within(screen.getByRole('listbox')).getByRole('option', { name: 'reese.wav' }));
    await act(async () => {
      land(ANSWER);
      await Promise.resolve();
    });
    expect(screen.queryByTestId('kick-bass-rows')).toBeNull();
    expect(screen.queryByTestId('kick-bass-kick-read')).toBeNull();
  });

  it('⛔ R4-13: with the kick unreadable, a bass that read is not called unreadable', async () => {
    const refusedKick: Match = {
      kick: null,
      kickRefused: 'silent',
      rows: [
        {
          path: '/s/808 F.wav',
          name: '808 F.wav',
          root: [43.65, 'F1'],
          score: null,
          retuneCents: null,
          target: null,
          refused: null,
        },
      ],
      tookMs: 12,
    };
    vi.mocked(callBackend).mockImplementation((command: string) =>
      Promise.resolve((command === 'kick_bass_match' ? refusedKick : undefined) as never),
    );
    render(<KickBassMatch />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('kick-bass-rank'));
      await Promise.resolve();
    });
    expect(screen.getByTestId('kick-bass-kick-refused')).toBeInTheDocument();
    expect(screen.getByTestId('kick-bass-row-808 F.wav').textContent).not.toContain(
      'Can’t be read',
    );
    expect(screen.getByTestId('kick-bass-row-808 F.wav').textContent).not.toContain(
      "Can't be read",
    );
  });

  it('⛔ R4-14: a pair auditioned is what the player shows — and one that cannot play is said', async () => {
    // ⚠ The audition replaces the preview voice's sound: the player must be told, or its title,
    // waveform and transport stay the last file's (or nothing, Stop disabled) over the pair.
    resetPreviewForTest();
    resetPreviewTicketForTest();
    let heard: boolean = true;
    vi.mocked(callBackend).mockImplementation((command: string) =>
      Promise.resolve(
        (command === 'kick_bass_match'
          ? ANSWER
          : command === 'kick_bass_audition'
            ? heard
            : undefined) as never,
      ),
    );
    render(<KickBassMatch />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('kick-bass-rank'));
      await Promise.resolve();
    });
    fireEvent.click(screen.getByTestId('kick-bass-hear-808 F.wav'));
    await waitFor(() => {
      expect(usePreview.getState().loaded).toEqual({
        label: 'kick.wav + 808 F.wav',
        kind: 'file',
      });
    });
    expect(callBackend).toHaveBeenCalledWith('preview_shape', expect.anything());
    heard = false;
    fireEvent.click(screen.getByTestId('kick-bass-hear-808 F.wav'));
    await waitFor(() => {
      expect(usePreview.getState().refusal).toBe('unreadable');
    });
  });

  it('draws nothing over a folder with fewer than two sounds', () => {
    useBrowser.setState({
      listing: { path: '/s', parent: null, entries: FOLDER.slice(0, 1), hasRoot: true },
    });
    const { container } = render(<KickBassMatch />);
    expect(container.innerHTML).toBe('');
  });
});
