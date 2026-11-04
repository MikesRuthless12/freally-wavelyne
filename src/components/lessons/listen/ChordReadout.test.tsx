/**
 * The chord heard (TASK-405; Handscore's PRD FR-159): shown only while the Listen dialog's own
 * input listens — its symbol and its name in words — or what to do until one is heard; through the
 * test's mocked bridge as its status carries it.
 *
 * ▶ Carried from Freally Handscore's `src/components/Listen/ChordReadout.test.tsx` at `7949472`,
 * its in-page mock (`window.__handscore`) swapped for `score/test/ipc-mock-listen.ts`'s dispatcher.
 */

import { act, cleanup, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';
import type { ChordHeard } from '../../../score/lib/bridge-types';
import type * as IpcModule from '../../../score/lib/ipc';
import {
  CLOSED,
  openListening,
  refreshListen,
  resetListen,
  useListen,
} from '../../../score/state/listen';
import { mockListen, type ListenBridge } from '../../../score/test/ipc-mock-listen';
import { ChordReadout } from './ChordReadout';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

// ⚠ Only `invoke` is replaced: `BridgeRefusal` stays the real class the store tells apart.
vi.mock('../../../score/lib/ipc', async (importOriginal) => ({
  ...(await importOriginal<typeof IpcModule>()),
  invoke,
}));

let bridge: ListenBridge;

beforeEach(() => {
  bridge = mockListen();
  invoke.mockImplementation(bridge.invoke);
});
afterEach(() => {
  cleanup();
  resetListen();
  invoke.mockReset();
});

const dialog = (chord: ChordHeard | null) =>
  act(() => useListen.setState({ status: { ...CLOSED, open: true, purpose: 'dialog', chord } }));

describe('the chord heard', () => {
  it('names each quality by its symbol', () => {
    render(<ChordReadout />);
    const cases: [ChordHeard, string][] = [
      [{ root: 0, quality: 'maj' }, 'C'],
      [{ root: 1, quality: 'min' }, 'C♯m'],
      [{ root: 7, quality: '7' }, 'G7'],
      [{ root: 11, quality: 'dim' }, 'B°'],
      [{ root: 0, quality: 'aug' }, 'C+'],
      [{ root: 9, quality: 'm7' }, 'Am7'],
      [{ root: 2, quality: 'maj7' }, 'Dmaj7'],
      [{ root: 4, quality: 'sus4' }, 'Esus4'],
      [{ root: 4, quality: 'sus2' }, 'Esus2'],
      [{ root: 6, quality: '5' }, 'F♯5'],
    ];
    for (const [chord, symbol] of cases) {
      dialog(chord);
      const shown = screen.getByTestId('listen-chord').querySelector('[aria-hidden="true"]');
      expect(shown?.textContent).toBe(symbol);
    }
  });

  it('shows nothing unless the dialog’s own input listens', () => {
    const { container } = render(<ChordReadout />);
    expect(container.textContent).toBe('');
    act(() =>
      useListen.setState({
        status: {
          ...CLOSED,
          open: true,
          purpose: 'lesson',
          chord: { root: 0, quality: 'maj' },
        },
      }),
    );
    expect(container.textContent).toBe('');
  });

  it('says what to do until a chord is heard, then its symbol and its name in words', () => {
    render(<ChordReadout />);
    dialog(null);
    expect(screen.getByTestId('listen-chord-waiting').textContent).toBe('Strum or play a chord.');
    dialog({ root: 1, quality: 'min' });
    const heard = screen.getByTestId('listen-chord');
    expect(heard.textContent).toBe('C♯mC♯ minor');
    // The symbol is for the eye; a reader hears the words.
    expect(heard.querySelector('[aria-hidden="true"]')?.textContent).toBe('C♯m');
    dialog({ root: 7, quality: '5' });
    expect(screen.getByTestId('listen-chord').textContent).toBe('G5G power chord');
    // Named by its heading, which says what it is.
    expect(screen.getByRole('region', { name: 'Chord heard' })).toBeTruthy();
  });

  it('reads the chord the mocked bridge’s input hears, while it listens for the dialog', async () => {
    render(<ChordReadout />);
    await act(async () => {
      await openListening('dialog');
    });
    bridge.hooks.listenChord({ root: 9, quality: 'm7' });
    await act(async () => {
      await refreshListen();
    });
    expect(screen.getByTestId('listen-chord').textContent).toBe('Am7A minor seventh');
  });
});
