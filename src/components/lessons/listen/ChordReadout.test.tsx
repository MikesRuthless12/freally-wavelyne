/**
 * The notes heard (TASK-405; Handscore's PRD FR-159): shown only while the Listen dialog's own
 * input listens — each pitch class the strum or chord held, by its name, from the bass up — or
 * what to do until something is heard; through the test's mocked bridge as its status carries it.
 *
 * ⛔⛔ **Never a chord's name** (2026-12-05, the owner's word): naming a chord by comparing what was
 * heard with stored chord templates is what Sunhouse's US 10,283,101 B2 claims (in force to
 * 2035-09-25), so the readout says only which notes it heard.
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

describe('the notes heard', () => {
  it('names each note it heard, from the bass up, and never the chord', () => {
    render(<ChordReadout />);
    const cases: [ChordHeard, string][] = [
      [{ notes: [0, 4, 7] }, 'C E G'],
      [{ notes: [1, 4, 8] }, 'C♯ E G♯'],
      [{ notes: [9, 0, 4, 7] }, 'A C E G'],
      [{ notes: [6, 1] }, 'F♯ C♯'],
    ];
    for (const [chord, shown] of cases) {
      dialog(chord);
      expect(screen.getByTestId('listen-chord').textContent).toBe(shown);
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
          chord: { notes: [0, 4, 7] },
        },
      }),
    );
    expect(container.textContent).toBe('');
  });

  it('says what to do until something is heard, then the notes', () => {
    render(<ChordReadout />);
    dialog(null);
    expect(screen.getByTestId('listen-chord-waiting').textContent).toBe('Strum or play a chord.');
    dialog({ notes: [7, 11, 2] });
    expect(screen.getByTestId('listen-chord').textContent).toBe('G B D');
    // Named by its heading, which says what it is.
    expect(screen.getByRole('region', { name: 'Notes heard' })).toBeTruthy();
  });

  it('reads the notes the mocked bridge’s input hears, while it listens for the dialog', async () => {
    render(<ChordReadout />);
    await act(async () => {
      await openListening('dialog');
    });
    bridge.hooks.listenChord({ notes: [9, 0, 4, 7] });
    await act(async () => {
      await refreshListen();
    });
    expect(screen.getByTestId('listen-chord').textContent).toBe('A C E G');
  });
});
