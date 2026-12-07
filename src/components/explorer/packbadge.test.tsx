/**
 * ⛔⛔ **THE SYMBOL BESIDE A SAMPLE PACK THE ROOM ALSO OWNS** — TASK-106C.
 *
 * ▶ **Owner, 2026-09-07:** *"put a symbol next to the sample packs that both of
 * them own that are the same?"*
 *
 * ## ⚠ Why this file exists when `pack.rs` has six tests of its own
 *
 * ⛔ **Because those prove the digest and this proves the screen.** This
 * project's most-recorded defect is a mechanism that is correct and reachable by
 * nobody — fifteen instances, the last of which made the whole of Phase 9
 * invisible because a `Region` was handed no children. ▶ A fingerprint nothing
 * draws is that defect with a hash in it.
 *
 * ⛔ **It marks and never moves.** The transfer half was refused by the owner the
 * same day: byte-identical is what piracy *produces*, so a match proves the
 * bytes are the same and never how either person came by them.
 */

import { render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { Browser } from './Browser';
import type { Home } from '../../bindings/Home';
import type { PackBadge } from '../../bindings/PackBadge';
import type { Verdict } from '../../bindings/Verdict';
import { resetBrowserForTest, useBrowser } from '../../state/browser';
import { resetPreviewForTest } from '../../state/preview';
import { resetAddGuardForTest } from '../../state/plugins';
import { useRoom } from '../../state/room';

vi.mock('../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
}));

const MINE = 'C:\\Users\\mike\\Packs\\Vengeance Essential House 3';
const ALSO = 'C:\\Users\\mike\\Packs\\Some Other Pack';

const HOME: Home = {
  places: [
    { place: 'instruments', labelKey: 'places.instruments', count: 0, needsNotes: true },
    { place: 'drumPacks', labelKey: 'places.drumPacks', count: 0, needsNotes: false },
    { place: 'audioEffects', labelKey: 'places.audioEffects', count: 0, needsNotes: false },
    { place: 'midiEffects', labelKey: 'places.midiEffects', count: 0, needsNotes: true },
    { place: 'plugins', labelKey: 'places.plugins', count: 0, needsNotes: false },
  ],
  roots: [
    { name: 'Vengeance Essential House 3', path: MINE, available: true },
    { name: 'Some Other Pack', path: ALSO, available: true },
  ],
  kits: [],
};

function badge(root: string, verdict: Verdict): PackBadge {
  return { root, verdict };
}

function show(packs: readonly PackBadge[]) {
  useBrowser.setState({ home: HOME });
  useRoom.setState({ packs });
  render(<Browser />);
}

describe('the sample pack badge', () => {
  beforeEach(() => {
    resetBrowserForTest();
    resetPreviewForTest();
    resetAddGuardForTest();
    useRoom.setState({ packs: [] });
  });

  /**
   * ⛔⛔ **NO ROOM, NO MARK.**
   *
   * ⚠ A badge reading *"only yours"* to a producer working alone would be
   * answering a question they never asked, and would read as a warning about
   * their own library.
   */
  it('draws nothing at all when no room is open', () => {
    show([]);
    expect(screen.queryAllByTestId('browser-root-pack')).toHaveLength(0);
  });

  it('marks the pack the room also holds, and only that one', () => {
    show([badge(MINE, 'same')]);

    const marks = screen.getAllByTestId('browser-root-pack');
    expect(marks, 'the badge is drawn beside exactly the pack it is about').toHaveLength(1);
    expect(marks[0]).toHaveAttribute('data-verdict', 'same');
  });

  /**
   * ⛔⛔ **A WORD, NOT ONLY A COLOUR.**
   *
   * ⚠ The same rule the unavailable-folder marker two rows up follows. Colour
   * alone says *"the same pack"* to everybody who can see the colour and to
   * nobody else — and this one is about a licence, which is the worst kind of
   * thing to communicate only to people with unimpaired colour vision.
   */
  it('says what it means in words', () => {
    show([badge(MINE, 'same')]);
    expect(screen.getByTestId('browser-root-pack')).toHaveTextContent(/also in the room/i);
  });

  /** ⚠ Each of the four states is a different word, and none is a raw key. */
  it('has a word for every verdict the backend can answer', () => {
    for (const verdict of ['same', 'probably', 'differs', 'alone'] as const) {
      useBrowser.setState({ home: HOME });
      useRoom.setState({ packs: [badge(MINE, verdict)] });
      const { unmount } = render(<Browser />);
      const mark = screen.getByTestId('browser-root-pack');
      expect(mark, `${verdict} is drawn`).toHaveAttribute('data-verdict', verdict);
      expect(
        mark.textContent ?? '',
        `\u26d4 the ${verdict} badge shows a raw locale key`,
      ).not.toContain('folders.pack');
      expect((mark.textContent ?? '').trim().length, `${verdict} has a word`).toBeGreaterThan(0);
      unmount();
    }
  });

  /**
   * ⛔ **A pack the room does not have keeps its row and gets no claim made
   * about it.** ⚠ `alone` is a real answer and is drawn; what must never happen
   * is a badge on a folder nobody reported on, which would be a claim from no
   * evidence.
   */
  it('makes no claim about a folder nobody reported on', () => {
    show([badge(MINE, 'same')]);

    const rows = screen.getAllByTestId('browser-root');
    const other = rows.find((row) => row.getAttribute('data-tip') === ALSO);
    expect(other, 'the second folder is on screen').toBeDefined();
    expect(other?.querySelector('[data-testid="browser-root-pack"]')).toBeNull();
  });
});
