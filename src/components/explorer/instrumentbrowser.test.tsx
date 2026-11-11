/**
 * ⛔⛔ **THE INSTRUMENT BROWSER** — TASK-382, FR-102, FR-102A, § 8.13.
 *
 * ▶ *"all 1,648 instruments in categories, folders and chips, in virtualised
 * rows, with search and stars; moving onto an instrument plays the track's own
 * MIDI through it; save a sound"*, and PACK: *"up to 25 one-shots from any of
 * the 1,648 instruments, auditioned, swapped and exported"*.
 *
 * ⚠ Each case drives the explorer the way a producer does and holds what went
 * across the bridge, because every one of these is Rust's to answer: the
 * stars, the sounds, the rack and the renders.
 */

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { ChannelStrip } from '../../bindings/ChannelStrip';
import type { DeviceRow } from '../../bindings/DeviceRow';
import type { PackView } from '../../bindings/PackView';
import type { Soundbook } from '../../bindings/Soundbook';
import '../../i18n';
import { resetBrowserForTest, useBrowser } from '../../state/browser';
import { resetPackForTest } from '../../state/pack';
import { usePlugins, useRack } from '../../state/plugins';
import { resetPreviewForTest, resetPreviewTicketForTest, usePreview } from '../../state/preview';
import { useMixer } from '../../state/seam';
import { resetSoundbookForTest } from '../../state/soundbook';

import { Browser } from './Browser';
import { PackRack } from './PackRack';
import type { Destination } from './navigation';

vi.mock('../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
}));

const { callBackend, callBackendResult } = await import('../../lib/backend');

const FAMILIES = ['Keys', 'Strings', 'Bass', 'Pads'] as const;

/** One factory instrument row, as `browser_place` answers it. */
function row(at: number, family: string = FAMILIES[at % FAMILIES.length] ?? 'Keys'): DeviceRow {
  return {
    typeId: `factory.instrument${at}`,
    name: `Instrument ${String(at).padStart(4, '0')}`,
    whatItIs: family,
    domain: 'instrument',
    canHear: true,
    needsSample: false,
    pitchMod: false,
    family,
    roles: ['melody'],
  };
}

/** ⛔ The whole library: every one of the 1,648 in one list. */
const LIBRARY: readonly DeviceRow[] = Array.from({ length: 1_648 }, (_, at) => row(at));
const FEW: readonly DeviceRow[] = [row(0, 'Keys'), row(1, 'Strings'), row(2, 'Keys')];

let served: readonly DeviceRow[] = FEW;
let book: Soundbook = { stars: [], sounds: [] };
let pack: PackView = { slots: [], max: 25 };

const settle = async (): Promise<void> => {
  await act(async () => {
    for (let at = 0; at < 6; at += 1) await Promise.resolve();
  });
};

const sent = (command: string): unknown[] =>
  [...vi.mocked(callBackend).mock.calls, ...vi.mocked(callBackendResult).mock.calls]
    .filter(([name]) => name === command)
    .map(([, args]) => args);

/** ⛔ A row of the grid (TASK-437I), by its device's type id. */
function rowOf(typeId: string): HTMLElement {
  const row = screen.getByTestId(`browser-device-${typeId}`).closest<HTMLElement>('[role="row"]');
  if (row === null) throw new Error(`${typeId} is not in a row of a grid`);
  return row;
}

function at(view: Destination): void {
  useBrowser.setState({
    history: { entries: [{ kind: 'categories' }, view], cursor: 1 },
    devices: [...served],
  });
}

function midiTrack(): void {
  useMixer.setState({
    selected: 'track-1',
    strips: [{ trackId: 'track-1', kind: 'midi' } as unknown as ChannelStrip],
  });
}

beforeEach(() => {
  resetBrowserForTest();
  resetPreviewForTest();
  resetPreviewTicketForTest();
  resetSoundbookForTest();
  resetPackForTest();
  served = FEW;
  book = { stars: [], sounds: [] };
  pack = { slots: [], max: 25 };
  vi.mocked(callBackend).mockReset();
  vi.mocked(callBackendResult).mockReset();
  vi.mocked(callBackend).mockImplementation((command: string) => {
    switch (command) {
      case 'browser_place':
        return Promise.resolve([...served]);
      case 'browser_library':
        return Promise.resolve(book);
      case 'pack_view':
        return Promise.resolve(pack);
      case 'browser_axes':
        return Promise.resolve({
          families: [...FAMILIES],
          roles: [{ role: 'melody', labelKey: 'roles.melody' }],
        });
      case 'browser_home':
        return Promise.resolve({ places: [], roots: [], kits: [] });
      // ⚠ `null` is the backend's *this track has nothing to play*;
      // `{ stale: true }` is a render a newer audition overtook (F2P-1).
      case 'preview_on_track':
        return Promise.resolve(null);
      default:
        return Promise.resolve(undefined);
    }
  });
  vi.mocked(callBackendResult).mockImplementation(() => Promise.resolve({}));
  usePlugins.setState({ state: undefined });
  useRack.setState({
    view: {
      track: null,
      cards: [],
      totalLatencySamples: 0,
      totalLatencyMs: 0,
      collapsed: false,
      groups: [],
      drops: [],
    },
  });
  useMixer.setState({ selected: null, strips: [] });
});

afterEach(() => {
  vi.useRealTimers();
});

describe('⛔ FR-102 — all 1,648 instruments, in virtualised rows', () => {
  it('⛔ draws a screenful of the 1,648, and tells a reader the whole list', async () => {
    served = LIBRARY;
    at({ kind: 'place', place: 'starred' });
    render(<Browser />);
    await settle();

    const list = screen.getByTestId('browser-devices');
    const drawn = within(list).getAllByRole('row');
    // ⛔ A virtualised list draws what is in view, never every row.
    expect(drawn.length).toBeGreaterThan(5);
    expect(drawn.length).toBeLessThan(60);
    // ⚠ …and still says how long the list is, and where each row sits in it — the grid's
    // own count and index (TASK-437I), every row numbered in the WHOLE list.
    expect(list).toHaveAttribute('aria-rowcount', '1648');
    expect(drawn.map((row) => row.getAttribute('aria-rowindex'))).toEqual(
      drawn.map((_, at) => String(at + 1)),
    );
    // ⚠ The rows not drawn are stood for by space, so the scrollbar is the whole list's.
    expect(screen.getByTestId('browser-gap-after')).toBeInTheDocument();
    expect(list.querySelectorAll('li[data-virtual-row]').length).toBe(drawn.length);
  });

  it('⛔ the search narrows the whole list, not only the rows drawn', async () => {
    served = LIBRARY;
    at({ kind: 'place', place: 'starred' });
    render(<Browser />);
    await settle();
    const { setPreviewFilter } = await import('../../state/preview');
    act(() => setPreviewFilter('Instrument 1647'));
    const list = screen.getByTestId('browser-devices');
    const drawn = within(list).getAllByRole('row');
    expect(drawn).toHaveLength(1);
    expect(drawn[0]?.querySelector('[data-type-id]')).toHaveAttribute(
      'data-type-id',
      'factory.instrument1647',
    );
    // ⚠ The count a reader is told is the narrowed list's, and the one row is its first.
    expect(list).toHaveAttribute('aria-rowcount', '1');
    expect(drawn[0]).toHaveAttribute('aria-rowindex', '1');
  });
});

describe('⛔ FR-102 — the window follows the panel’s own scroller', () => {
  it('⛔ entering a place from the home screen, a scroll of the panel moves the rows drawn', async () => {
    // ⛔ The bug this holds: the scroller was looked for once, when the browser
    // mounted on the home screen with no list in it — so it was never found,
    // and scrolling a shelf of 350 showed the spacer and no rows.
    served = LIBRARY;
    const { go } = await import('../../state/browser');
    render(
      <div data-testid="panel" style={{ overflowY: 'auto' }}>
        <Browser />
      </div>,
    );
    await settle();
    const panel = screen.getByTestId('panel');
    Object.defineProperty(panel, 'clientHeight', { configurable: true, value: 560 });
    await act(async () => {
      await go({ kind: 'place', place: 'starred' });
    });
    await settle();

    // ⚠ jsdom lays nothing out, so the scroll is told by the list's own box:
    // two hundred rows of the fallback height above the panel's top.
    const list = screen.getByTestId('browser-devices');
    list.getBoundingClientRect = () => ({ top: -56 * 200 }) as DOMRect;
    fireEvent.scroll(panel);
    await settle();

    const first = within(list).getAllByRole('row')[0];
    expect(Number(first?.getAttribute('aria-rowindex'))).toBeGreaterThan(150);
    expect(list).toHaveAttribute('aria-rowcount', '1648');
    expect(screen.getByTestId('browser-gap-before')).toBeInTheDocument();
  });

  // ⛔ R5-3, M3's closeout (2026-10-31). ▶ The walk's keys are heard on the
  // focused row, and a row scrolled out of the window left the document with
  // focus in it: focus fell to the body, and the next ↑/↓ went to the window's
  // own shortcuts and moved the arrangement's selected clips (CRA8 by a new
  // road). ⚠ The selected row stays drawn wherever the panel is scrolled.
  it('⛔ the focused row scrolled out of view keeps focus, and ↓ still walks the list', async () => {
    served = LIBRARY;
    const { go } = await import('../../state/browser');
    render(
      <div data-testid="panel" style={{ overflowY: 'auto' }}>
        <Browser />
      </div>,
    );
    await settle();
    const panel = screen.getByTestId('panel');
    Object.defineProperty(panel, 'clientHeight', { configurable: true, value: 560 });
    await act(async () => {
      await go({ kind: 'place', place: 'starred' });
    });
    await settle();

    const top = screen.getByTestId('browser-device-factory.instrument0');
    act(() => top.focus());
    expect(rowOf('factory.instrument0')).toHaveAttribute('aria-selected', 'true');

    // ⚠ The panel scrolled two hundred rows down — by the wheel, not the keys.
    const list = screen.getByTestId('browser-devices');
    list.getBoundingClientRect = () => ({ top: -56 * 200 }) as DOMRect;
    fireEvent.scroll(panel);
    await settle();

    const focused = document.activeElement;
    expect(
      focused?.getAttribute('data-type-id'),
      'the focused row left the document and took focus with it',
    ).toBe('factory.instrument0');
    fireEvent.keyDown(focused ?? document.body, { key: 'ArrowDown' });
    await settle();
    expect(rowOf('factory.instrument1')).toHaveAttribute('aria-selected', 'true');
    expect(document.activeElement?.getAttribute('data-type-id')).toBe('factory.instrument1');
  });

  // ⛔ The rest of R5-3, M3's closeout round two (2026-10-31). ▶ Only the
  // SELECTED row was kept drawn; a star, PACK or Add key holds focus in a row
  // that is not selected (pressing a key selects nothing), and that row
  // scrolled out took focus to the body with it.
  it('⛔ a row whose key holds focus stays drawn when it is not the selected one', async () => {
    served = LIBRARY;
    const { go } = await import('../../state/browser');
    render(
      <div data-testid="panel" style={{ overflowY: 'auto' }}>
        <Browser />
      </div>,
    );
    await settle();
    const panel = screen.getByTestId('panel');
    Object.defineProperty(panel, 'clientHeight', { configurable: true, value: 560 });
    await act(async () => {
      await go({ kind: 'place', place: 'starred' });
    });
    await settle();

    act(() => screen.getByTestId('browser-device-factory.instrument0').focus());
    const star = screen.getByTestId('browser-star-factory.instrument5');
    act(() => star.focus());
    expect(rowOf('factory.instrument5')).toHaveAttribute('aria-selected', 'false');

    const list = screen.getByTestId('browser-devices');
    list.getBoundingClientRect = () => ({ top: -56 * 200 }) as DOMRect;
    fireEvent.scroll(panel);
    await settle();

    expect(
      document.activeElement?.getAttribute('data-testid'),
      'the row holding focus left the document and took focus with it',
    ).toBe('browser-star-factory.instrument5');
    expect(rowOf('factory.instrument0')).toHaveAttribute('aria-selected', 'true');
  });

  // ⛔ TASK-437I: the grid is ONE tab stop — the cell the walk last held. ▶ A stop on a row that
  // left the document is no stop at all: Tab would pass over the whole list. So the row the walk
  // holds is kept drawn wherever the panel is scrolled, as the selected one is (R5-3).
  it('⛔ the grid’s one tab stop stays in the document when its row is scrolled away', async () => {
    served = LIBRARY;
    const { go } = await import('../../state/browser');
    render(
      <div data-testid="panel" style={{ overflowY: 'auto' }}>
        <button type="button" data-testid="elsewhere">
          elsewhere
        </button>
        <Browser />
      </div>,
    );
    await settle();
    const panel = screen.getByTestId('panel');
    Object.defineProperty(panel, 'clientHeight', { configurable: true, value: 560 });
    await act(async () => {
      await go({ kind: 'place', place: 'starred' });
    });
    await settle();

    act(() => screen.getByTestId('browser-star-factory.instrument5').focus());
    // ⚠ Focus leaves the list for the rest of the window, as a Tab away does.
    act(() => screen.getByTestId('elsewhere').focus());

    const list = screen.getByTestId('browser-devices');
    list.getBoundingClientRect = () => ({ top: -56 * 200 }) as DOMRect;
    fireEvent.scroll(panel);
    await settle();

    const stops = [...list.querySelectorAll<HTMLElement>('[tabindex="0"]')];
    expect(
      stops.map((stop) => stop.dataset['testid']),
      'the list lost its tab stop',
    ).toEqual(['browser-star-factory.instrument5']);
    expect(rowOf('factory.instrument5')).toHaveAttribute('aria-rowindex', '6');
  });

  // ⛔ F3P-7, M3's closeout round three (2026-10-31). ▶ The row let go of its place on any
  // blur leaving it — and a window losing focus blurs its focused element with nothing to go
  // to: a producer who scrolled the panel from another app came back to a row that had left
  // the document, focus on the body, and ↑/↓ moving the arrangement's clips (CRA8 again).
  it('⛔ a row holding focus as the window loses it stays drawn while the panel is scrolled', async () => {
    served = LIBRARY;
    const { go } = await import('../../state/browser');
    render(
      <div data-testid="panel" style={{ overflowY: 'auto' }}>
        <Browser />
      </div>,
    );
    await settle();
    const panel = screen.getByTestId('panel');
    Object.defineProperty(panel, 'clientHeight', { configurable: true, value: 560 });
    await act(async () => {
      await go({ kind: 'place', place: 'starred' });
    });
    await settle();

    act(() => screen.getByTestId('browser-device-factory.instrument0').focus());
    const star = screen.getByTestId('browser-star-factory.instrument5');
    act(() => star.focus());
    // ⚠ The window loses focus: its element is blurred with nothing to go to, and stays
    // the document's active element for when the window comes back.
    const away = vi.spyOn(document, 'hasFocus').mockReturnValue(false);
    fireEvent.blur(star, { relatedTarget: null });

    const list = screen.getByTestId('browser-devices');
    list.getBoundingClientRect = () => ({ top: -56 * 200 }) as DOMRect;
    fireEvent.scroll(panel);
    await settle();
    away.mockRestore();

    expect(
      star.isConnected,
      'the row holding focus left the document while the window was away',
    ).toBe(true);
    expect(document.activeElement).toBe(star);
  });
});

describe('⛔ FR-102 — folders: a shelf opens into its families', () => {
  it('⛔ draws one folder per family with its count, and opening one is a place to be', async () => {
    at({ kind: 'place', place: 'instruments' });
    render(<Browser />);
    await settle();

    const keys = screen.getByTestId('browser-family-Keys');
    expect(keys).toHaveTextContent('2');
    expect(screen.getByTestId('browser-family-Strings')).toHaveTextContent('1');

    fireEvent.click(keys);
    await settle();
    const { history } = useBrowser.getState();
    expect(history.entries[history.cursor]).toEqual({
      kind: 'place',
      place: 'instruments',
      folder: 'Keys',
    });
    const drawn = within(screen.getByTestId('browser-devices')).getAllByRole('row');
    expect(
      drawn.map((each) => each.querySelector('[data-type-id]')?.getAttribute('data-type-id')),
    ).toEqual(['factory.instrument0', 'factory.instrument2']);
    // ⚠ Inside a folder the bar names it, and there are no folders to open.
    expect(screen.getByTestId('explorer-location')).toHaveTextContent('Keys');
    expect(screen.queryByTestId('browser-families')).not.toBeInTheDocument();
    // ⛔ The folder IS a family: its pills are not drawn, so they cannot narrow it to nothing.
    expect(screen.queryByTestId('tag-filter-families')).not.toBeInTheDocument();
    expect(screen.getByTestId('tag-filter-roles')).toBeInTheDocument();
  });
});

describe('⛔ FR-102 — stars', () => {
  it('⛔ a factory row carries a star, gray until it is pressed, green once Rust kept it', async () => {
    vi.mocked(callBackendResult).mockImplementation((command: string, args) => {
      if (command !== 'browser_star') return Promise.resolve({});
      const typeId = (args as { typeId: string }).typeId;
      book = { stars: [typeId], sounds: [] };
      return Promise.resolve({ value: book });
    });
    at({ kind: 'place', place: 'instruments' });
    render(<Browser />);
    await settle();

    const star = screen.getByTestId('browser-star-factory.instrument1');
    expect(star).toHaveAttribute('aria-pressed', 'false');
    fireEvent.click(star);
    await settle();
    expect(sent('browser_star')).toEqual([{ typeId: 'factory.instrument1', starred: true }]);
    expect(screen.getByTestId('browser-star-factory.instrument1')).toHaveAttribute(
      'aria-pressed',
      'true',
    );
    // ⚠ The home screen's count is Rust's, so it is asked again.
    expect(sent('browser_home').length).toBeGreaterThan(0);
  });

  it('⚠ a refusal is said where the star was pressed', async () => {
    vi.mocked(callBackendResult).mockImplementation(() =>
      Promise.resolve({ error: 'You already have 4096 stars.' }),
    );
    at({ kind: 'place', place: 'instruments' });
    render(<Browser />);
    await settle();
    fireEvent.click(screen.getByTestId('browser-star-factory.instrument0'));
    await settle();
    expect(screen.getByTestId('browser-star-problem')).toHaveTextContent('4096');
  });

  /**
   * ⛔⛔ F2-10 (M3's closeout, round two): **a library this build cannot read
   * is said the moment the browser opens**, on its first screen. ▶ R4-4 kept
   * a damaged copy from being written over, and the browser still opened on
   * an empty library in silence — every star and saved sound gone, as far as
   * the producer could tell, until a star was refused.
   */
  it('⛔ a library this build cannot read is said when the browser opens', async () => {
    for (const [unread, words] of [
      ['damaged', /damaged/i],
      ['newer', /newer Wavelyne/i],
      // ⛔ F3P-8, round three: a copy that could not be opened just now — another program
      // holding it — is not damaged, and moving it aside would lose it for nothing.
      ['unreadable', /try again/i],
    ] as const) {
      book = { stars: [], sounds: [], unread };
      const { unmount } = render(<Browser />);
      await settle();
      expect(screen.getByTestId('browser-library-unread')).toHaveTextContent(words);
      unmount();
    }
    book = { stars: [], sounds: [] };
    render(<Browser />);
    await settle();
    expect(screen.queryByTestId('browser-library-unread')).toBeNull();
  });
});

describe('⛔ FR-102 — moving onto an instrument plays the track’s own MIDI through it', () => {
  it('⛔ with a MIDI track selected, a click plays the track’s notes through the row', async () => {
    midiTrack();
    vi.mocked(callBackend).mockImplementation((command: string) => {
      if (command === 'browser_place') return Promise.resolve([...served]);
      if (command === 'preview_on_track') {
        return Promise.resolve({
          seconds: 2,
          shape: {
            notes: [{ at: 0, width: 0.25, row: 0, velocity: 100 }],
            seconds: 2,
            lowKey: 60,
            highKey: 60,
          },
        });
      }
      return Promise.resolve(undefined);
    });
    at({ kind: 'place', place: 'instruments' });
    render(<Browser />);
    await settle();
    fireEvent.click(screen.getByTestId('browser-device-factory.instrument0'));
    await settle();
    expect(sent('preview_on_track')).toEqual([{ typeId: 'factory.instrument0', track: 'track-1' }]);
    // ⚠ It sounded through the track, so the instrument's own note did not.
    expect(sent('preview_device')).toEqual([]);
  });

  it('⚠ a track with nothing to play falls back to the instrument’s own note', async () => {
    midiTrack();
    at({ kind: 'place', place: 'instruments' });
    render(<Browser />);
    await settle();
    fireEvent.click(screen.getByTestId('browser-device-factory.instrument0'));
    await settle();
    expect(sent('preview_on_track')).toHaveLength(1);
    expect(sent('preview_device')).toEqual([{ typeId: 'factory.instrument0' }]);
  });

  it('⛔ the pointer resting on a row plays it after the dwell, and leaving stops it', async () => {
    vi.useFakeTimers();
    at({ kind: 'place', place: 'instruments' });
    render(<Browser />);
    await act(async () => {
      await vi.runOnlyPendingTimersAsync();
    });
    const target = screen.getByTestId('browser-device-factory.instrument2');
    fireEvent.pointerEnter(target, { pointerType: 'mouse' });
    // ⚠ Not on the first pixel: crossing the list must not shout.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(100);
    });
    expect(sent('preview_device')).toEqual([]);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1_000);
    });
    expect(sent('preview_device')).toEqual([{ typeId: 'factory.instrument2' }]);
    fireEvent.pointerLeave(target, { pointerType: 'mouse' });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10);
    });
    expect(sent('preview_stop')).toHaveLength(1);
  });

  // ⛔ R5-2, M3's closeout (2026-10-31). ▶ Leaving stopped the voice and
  // claimed nothing, so a render through the track still going when the
  // pointer left landed afterwards: the panel took it as playing, and a track
  // with nothing to play fell back to the instrument's own note — a sound
  // starting after the producer had moved away.
  it('⛔ a rest still rendering when the pointer leaves never plays', async () => {
    vi.useFakeTimers();
    midiTrack();
    const renders: ((answer: unknown) => void)[] = [];
    vi.mocked(callBackend).mockImplementation((command: string) => {
      if (command === 'browser_place') return Promise.resolve([...served]);
      if (command === 'preview_on_track') {
        return new Promise((resolve) => {
          renders.push(resolve);
        });
      }
      return Promise.resolve(undefined);
    });
    at({ kind: 'place', place: 'instruments' });
    render(<Browser />);
    await act(async () => {
      await vi.runOnlyPendingTimersAsync();
    });
    const target = screen.getByTestId('browser-device-factory.instrument2');
    fireEvent.pointerEnter(target, { pointerType: 'mouse' });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1_000);
    });
    expect(sent('preview_on_track')).toHaveLength(1);
    fireEvent.pointerLeave(target, { pointerType: 'mouse' });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10);
    });
    expect(sent('preview_stop')).toHaveLength(1);
    // ⚠ The render answers after the leave: the track had nothing to play.
    await act(async () => {
      renders[0]?.(null);
      await vi.advanceTimersByTimeAsync(10);
    });
    expect(sent('preview_device'), 'the instrument’s own note played after the leave').toEqual([]);
  });

  it('⛔ …and a render answering after the leave is not drawn as playing', async () => {
    vi.useFakeTimers();
    midiTrack();
    const renders: ((answer: unknown) => void)[] = [];
    vi.mocked(callBackend).mockImplementation((command: string) => {
      if (command === 'browser_place') return Promise.resolve([...served]);
      if (command === 'preview_on_track') {
        return new Promise((resolve) => {
          renders.push(resolve);
        });
      }
      return Promise.resolve(undefined);
    });
    at({ kind: 'place', place: 'instruments' });
    render(<Browser />);
    await act(async () => {
      await vi.runOnlyPendingTimersAsync();
    });
    const target = screen.getByTestId('browser-device-factory.instrument2');
    fireEvent.pointerEnter(target, { pointerType: 'mouse' });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1_000);
    });
    fireEvent.pointerLeave(target, { pointerType: 'mouse' });
    await act(async () => {
      renders[0]?.({
        seconds: 2,
        shape: {
          notes: [{ at: 0, width: 0.25, row: 0, velocity: 100 }],
          seconds: 2,
          lowKey: 60,
          highKey: 60,
        },
      });
      await vi.advanceTimersByTimeAsync(10);
    });
    expect(usePreview.getState().loaded, 'the panel took the left row as playing').toBeNull();
  });

  it('⚠ passing over a row on the way somewhere else plays nothing', async () => {
    vi.useFakeTimers();
    at({ kind: 'place', place: 'instruments' });
    render(<Browser />);
    await act(async () => {
      await vi.runOnlyPendingTimersAsync();
    });
    const target = screen.getByTestId('browser-device-factory.instrument1');
    fireEvent.pointerEnter(target, { pointerType: 'mouse' });
    fireEvent.pointerLeave(target, { pointerType: 'mouse' });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(2_000);
    });
    expect(sent('preview_device')).toEqual([]);
    // ⚠ And nothing it did not start is stopped.
    expect(sent('preview_stop')).toEqual([]);
  });
});

describe('⛔ FR-102A — PACK', () => {
  it('⛔ an instrument’s pack key adds a one-shot of it, and the rack shows what Rust holds', async () => {
    vi.mocked(callBackendResult).mockImplementation((command: string, args) => {
      if (command !== 'pack_add') return Promise.resolve({});
      const typeId = (args as { typeId: string }).typeId;
      pack = {
        slots: [{ typeId, name: 'Default Instrument 01', instrument: 'Instrument', seconds: 1.5 }],
        max: 25,
      };
      return Promise.resolve({ value: pack });
    });
    at({ kind: 'place', place: 'instruments' });
    render(
      <>
        <Browser />
        <PackRack />
      </>,
    );
    await settle();
    expect(screen.getByTestId('pack-count')).toHaveTextContent('0');

    fireEvent.click(screen.getByTestId('browser-pack-factory.instrument2'));
    await settle();
    expect(sent('pack_add')).toEqual([{ typeId: 'factory.instrument2' }]);
    expect(screen.getByTestId('pack-slot-0')).toHaveTextContent('Default Instrument 01');
    expect(screen.getByTestId('pack-count')).toHaveTextContent('1');
  });

  it('⛔ a slot is auditioned, swapped, removed — and the pack exported, by position', async () => {
    pack = {
      slots: [
        { typeId: 'factory.cello', name: 'Cello 01', instrument: 'Cello', seconds: 1.2 },
        { typeId: 'factory.flute', name: 'Flute 01', instrument: 'Flute', seconds: 0.8 },
      ],
      max: 25,
    };
    vi.mocked(callBackend).mockImplementation((command: string) => {
      if (command === 'pack_view') return Promise.resolve(pack);
      if (command === 'pack_play') return Promise.resolve(true);
      if (command === 'pack_remove')
        return Promise.resolve({ ...pack, slots: pack.slots.slice(1) });
      return Promise.resolve(undefined);
    });
    vi.mocked(callBackendResult).mockImplementation((command: string) =>
      Promise.resolve(
        command === 'pack_export' ? { value: 2 } : command === 'pack_swap' ? { value: pack } : {},
      ),
    );
    at({ kind: 'place', place: 'instruments' });
    render(<PackRack />);
    await settle();
    await act(async () => {
      const { refreshPack } = await import('../../state/pack');
      await refreshPack();
    });

    fireEvent.click(screen.getByTestId('pack-play-1'));
    await settle();
    expect(sent('pack_play')).toEqual([{ index: 1 }]);

    fireEvent.click(screen.getByTestId('pack-swap-0'));
    await settle();
    expect(sent('pack_swap')).toEqual([{ index: 0 }]);

    fireEvent.click(screen.getByTestId('pack-export'));
    await settle();
    expect(sent('pack_export')).toEqual([{}]);
    expect(screen.getByTestId('pack-exported')).toHaveTextContent('2');

    fireEvent.click(screen.getByTestId('pack-remove-0'));
    await settle();
    expect(sent('pack_remove')).toEqual([{ index: 0 }]);
    expect(screen.queryByTestId('pack-slot-1')).not.toBeInTheDocument();
  });

  it('⚠ a full rack refuses on the key, with the reason on its tooltip', async () => {
    pack = {
      slots: Array.from({ length: 25 }, (_, at) => ({
        typeId: `factory.instrument${at}`,
        name: `Slot ${at}`,
        instrument: 'Instrument',
        seconds: 1,
      })),
      max: 25,
    };
    at({ kind: 'place', place: 'instruments' });
    render(<Browser />);
    await settle();
    const key = screen.getByTestId('browser-pack-factory.instrument0');
    expect(key).toBeDisabled();
    expect(key.getAttribute('data-tip')).toContain('25');
  });
});

describe('⛔ FR-102 — save a sound, and My Sounds', () => {
  const SOUND = {
    id: 's1',
    name: 'Warm Cello',
    category: 'Strings',
    typeId: 'factory.cello',
    instrument: 'Cello',
    recipe: 'wavelyne:1:factory.cello:AAAA',
  };
  const LOOSE = {
    ...SOUND,
    id: 's2',
    name: 'Dry Flute',
    category: '',
    typeId: 'factory.flute',
    instrument: 'Flute',
  };

  it('⛔ saves the selected MIDI track’s instrument under the name and folder typed', async () => {
    midiTrack();
    vi.mocked(callBackendResult).mockImplementation((command: string) => {
      if (command !== 'sound_save') return Promise.resolve({});
      book = { stars: [], sounds: [SOUND] };
      return Promise.resolve({ value: book });
    });
    at({ kind: 'place', place: 'sounds' });
    render(<Browser />);
    await settle();
    expect(screen.getByTestId('sounds-none')).toBeInTheDocument();

    fireEvent.change(screen.getByTestId('sound-name'), { target: { value: 'Warm Cello' } });
    fireEvent.change(screen.getByTestId('sound-category'), { target: { value: 'Strings' } });
    fireEvent.click(screen.getByTestId('sound-save'));
    await settle();
    expect(sent('sound_save')).toEqual([
      { track: 'track-1', name: 'Warm Cello', category: 'Strings' },
    ]);
    expect(screen.getByTestId('sounds-saved')).toHaveTextContent('Warm Cello');
    expect(screen.getByTestId('sounds-folder-Strings')).toHaveTextContent('1');
  });

  it('⚠ with no MIDI track there is nothing to save, and it says so', async () => {
    at({ kind: 'place', place: 'sounds' });
    render(<Browser />);
    await settle();
    fireEvent.change(screen.getByTestId('sound-name'), { target: { value: 'Anything' } });
    expect(screen.getByTestId('sound-save')).toBeDisabled();
    expect(screen.getByTestId('sounds-no-track')).toBeInTheDocument();
  });

  it('⛔ a saved sound is heard through the track, added as one gesture, and filed in its folder', async () => {
    midiTrack();
    book = { stars: [], sounds: [SOUND, LOOSE] };
    vi.mocked(callBackendResult).mockImplementation(() => Promise.resolve({ value: null }));
    at({ kind: 'place', place: 'sounds' });
    render(<Browser />);
    await settle();

    // ⚠ The root lists every sound, as a shelf lists its whole roster, with
    // the folders above it.
    expect(screen.getByTestId('sound-s1')).toBeInTheDocument();
    expect(screen.getByTestId('sound-s2')).toBeInTheDocument();

    fireEvent.click(screen.getByTestId('sound-s1'));
    await settle();
    expect(sent('preview_sound')).toEqual([{ sound: 's1', track: 'track-1' }]);

    fireEvent.click(screen.getByTestId('sound-add-s1'));
    await settle();
    expect(sent('sound_add')).toEqual([{ track: 'track-1', sound: 's1', at: 0 }]);

    fireEvent.click(screen.getByTestId('sounds-folder-Strings'));
    await settle();
    expect(screen.getByTestId('sound-s1')).toBeInTheDocument();
    expect(screen.queryByTestId('sound-s2')).not.toBeInTheDocument();
  });
});
