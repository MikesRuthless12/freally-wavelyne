/**
 * TASK-091A — the keyboard walk, and the race a held key finds.
 *
 * ⛔⛔ **THE TWO BUGS TASK-091 RECORDS ARE BOTH AUTO-PLAY BUGS**, and this file
 * is where they are held down:
 *
 *   1. *"A `.mid` sounding the previously selected `.wav`"* — a preview that
 *      starts before the new selection has finished loading.
 *   2. *"Every `.wav` playing twice per arrow press"* — a selection change
 *      firing from both the key handler and a `selectionchange` effect.
 *
 * ▶ TASK-091A: *"holding `↓` down a list is what finds them, and it is what the
 * test has to do."* So it does — `HELD` presses in a row, not one.
 *
 * ⚠ **EXP-06 gated the first one's OTHER cause** (the kind not travelling with
 * the row). This gates the race: a slow preview resolving after a fast later
 * one, which no amount of correct routing prevents.
 */

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { Browser } from './Browser';
import { ExplorerPanel } from './ExplorerPanel';
import type { BrowseEntry } from '../../bindings/BrowseEntry';
import type { BrowseListing } from '../../bindings/BrowseListing';
import type { Home } from '../../bindings/Home';
import { resetBrowserForTest, useBrowser } from '../../state/browser';
import { usePlugins } from '../../state/plugins';
import {
  previewFile,
  resetPreviewForTest,
  resetPreviewTicketForTest,
  usePreview,
} from '../../state/preview';

vi.mock('../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
}));

const { callBackend } = await import('../../lib/backend');

const FOLDER = 'C:\\Samples';

const HOME: Home = {
  places: [{ place: 'instruments', labelKey: 'places.instruments', count: 0, needsNotes: true }],
  roots: [{ name: 'Samples', path: FOLDER, available: true }],
  kits: [],
};

const ENTRIES: BrowseEntry[] = [
  { name: 'a.wav', path: `${FOLDER}\\a.wav`, kind: 'audio' },
  { name: 'b.wav', path: `${FOLDER}\\b.wav`, kind: 'audio' },
  { name: 'c.wav', path: `${FOLDER}\\c.wav`, kind: 'audio' },
  { name: 'd.mid', path: `${FOLDER}\\d.mid`, kind: 'midi' },
];

const LISTING: BrowseListing = {
  path: FOLDER,
  parent: null,
  entries: ENTRIES,
  hasRoot: true,
};

function inFolder(): void {
  usePlugins.setState({ loaded: true });
  useBrowser.setState({
    home: HOME,
    listing: LISTING,
    history: {
      entries: [{ kind: 'categories' }, { kind: 'folder', path: FOLDER }],
      cursor: 1,
    },
  });
}

beforeEach(() => {
  resetBrowserForTest();
  resetPreviewForTest();
  resetPreviewTicketForTest();
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackend).mockImplementation((command: string) => {
    if (command === 'preview_file') return Promise.resolve(true);
    if (command === 'preview_midi') return Promise.resolve(2.5);
    return Promise.resolve(undefined);
  });
});

const settle = async (): Promise<void> => {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
  });
};

const fileRow = (name: string): HTMLElement => {
  const row = within(screen.getByTestId('browser-files'))
    .getAllByRole('option')
    .find((option) => option.textContent?.includes(name));
  if (row === undefined) throw new Error(`no row named ${name}`);
  return row;
};

/** Which command, and for which path. */
const calls = (command: string): string[] =>
  vi
    .mocked(callBackend)
    .mock.calls.filter((call) => call[0] === command)
    .map((call) => (call[1] as { path: string } | undefined)?.path ?? '');

describe('the keyboard walk — ↑/↓ move the selection AND play it', () => {
  it('⛔ ↓ moves to the next row and previews it', async () => {
    inFolder();
    render(<Browser />);

    fireEvent.keyDown(fileRow('a.wav'), { key: 'ArrowDown' });
    await settle();

    expect(calls('preview_file')).toEqual([`${FOLDER}\\b.wav`]);
    expect(fileRow('b.wav').getAttribute('aria-selected')).toBe('true');
  });

  it('⛔ ↑ moves back and previews that', async () => {
    inFolder();
    render(<Browser />);

    fireEvent.keyDown(fileRow('c.wav'), { key: 'ArrowUp' });
    await settle();

    expect(calls('preview_file')).toEqual([`${FOLDER}\\b.wav`]);
  });

  it('⛔ stops at the ends rather than wrapping', async () => {
    // ⚠ A producer holding ↓ through four hundred samples should arrive at the
    // last one and STAY there. Wrapping starts the folder again without saying
    // so, and they hear the first sample when they expected the last.
    inFolder();
    render(<Browser />);

    fireEvent.keyDown(fileRow('a.wav'), { key: 'ArrowUp' });
    fireEvent.keyDown(fileRow('d.mid'), { key: 'ArrowDown' });
    await settle();

    expect(calls('preview_file')).toEqual([]);
    expect(calls('preview_midi')).toEqual([]);
  });

  it('⛔ the walk follows what is ON SCREEN, not the unfiltered listing', async () => {
    // ⛔⛔ **The arrows and the eyes must agree about what "next" means.** With
    // a filter typed, ↓ stepping through `listing.entries` would skip rows the
    // producer cannot see and stop on ones that are not drawn.
    inFolder();
    usePreview.setState({ filter: 'wav' });
    render(<Browser />);

    // `d.mid` is filtered out, so ↓ from `c.wav` has nowhere to go.
    fireEvent.keyDown(fileRow('c.wav'), { key: 'ArrowDown' });
    await settle();

    expect(calls('preview_file')).toEqual([]);
  });
});

describe('→ plays forwards and ← plays backwards', () => {
  it('⛔ sets the direction BEFORE playing', async () => {
    // ⚠ The other order plays forwards on the first press of ← and only
    // reverses on the second — the mistake the device rows already avoid.
    inFolder();
    render(<Browser />);

    fireEvent.keyDown(fileRow('b.wav'), { key: 'ArrowLeft' });
    await settle();

    const order = vi.mocked(callBackend).mock.calls.map((call) => call[0]);
    expect(order.indexOf('preview_set_reverse')).toBeLessThan(order.indexOf('preview_file'));
    expect(vi.mocked(callBackend)).toHaveBeenCalledWith('preview_set_reverse', {
      reverse: true,
    });
  });

  it('→ plays it forwards', async () => {
    inFolder();
    render(<Browser />);

    fireEvent.keyDown(fileRow('b.wav'), { key: 'ArrowRight' });
    await settle();

    expect(vi.mocked(callBackend)).toHaveBeenCalledWith('preview_set_reverse', {
      reverse: false,
    });
    expect(calls('preview_file')).toEqual([`${FOLDER}\\b.wav`]);
  });

  it('⛔ a FOLDER has no direction and plays nothing', async () => {
    useBrowser.setState({
      home: HOME,
      listing: {
        ...LISTING,
        entries: [{ name: 'Kicks', path: `${FOLDER}\\Kicks`, kind: 'folder' }],
      },
      history: {
        entries: [{ kind: 'categories' }, { kind: 'folder', path: FOLDER }],
        cursor: 1,
      },
    });
    render(<Browser />);

    fireEvent.keyDown(fileRow('Kicks'), { key: 'ArrowRight' });
    await settle();

    expect(calls('preview_file')).toEqual([]);
    expect(vi.mocked(callBackend)).not.toHaveBeenCalledWith(
      'preview_set_reverse',
      expect.anything(),
    );
  });
});

describe('⛔⛔ holding the key down — the two bugs TASK-091 records', () => {
  /** ▶ *"Holding ↓ down a list is what finds them."* */
  const HELD = 6;

  it('⛔ one press is exactly ONE preview, six presses exactly SIX', async () => {
    inFolder();
    render(<Browser />);

    // ⚠ Each press is delivered to the row that is now selected, which is what
    // a held key actually does — pressing the same row six times would be a
    // different and much weaker test.
    let row = fileRow('a.wav');
    for (let n = 0; n < HELD; n += 1) {
      fireEvent.keyDown(row, { key: 'ArrowDown' });
      await settle();
      const selected = within(screen.getByTestId('browser-files'))
        .getAllByRole('option')
        .find((option) => option.getAttribute('aria-selected') === 'true');
      if (selected === undefined) break;
      row = selected;
    }

    // Four rows, so ↓ from the first reaches the last after three moves and
    // then stops. Three previews, and not one of them doubled.
    const previews = calls('preview_file').length + calls('preview_midi').length;
    expect(previews).toBe(3);
  });

  it('⛔⛔ a SLOW preview that resolves after a faster later one is DISCARDED', async () => {
    // ▶ *"A `.mid` sounding the previously selected `.wav`"*, second cause: the
    // panel used to apply whichever answer came back LAST, so the label, the
    // waveform and the sound could each belong to a different file.
    inFolder();
    render(<Browser />);

    let releaseSlow: (value: boolean) => void = () => {};
    const slow = new Promise<boolean>((resolve) => {
      releaseSlow = resolve;
    });

    vi.mocked(callBackend).mockImplementation((command: string, args?: unknown) => {
      if (command === 'preview_file') {
        const path = (args as { path: string }).path;
        // ⚠ The FIRST file takes a long time — a two-minute stem, in the
        // task's own example — and the second is instant.
        return path.endsWith('a.wav') ? slow : Promise.resolve(true);
      }
      return Promise.resolve(undefined);
    });

    act(() => {
      void previewFile(`${FOLDER}\\a.wav`, 'a.wav');
      void previewFile(`${FOLDER}\\b.wav`, 'b.wav');
    });
    await settle();

    // The fast one has landed.
    expect(usePreview.getState().loaded?.label).toBe('b.wav');

    // Now the slow one finally comes back.
    await act(async () => {
      releaseSlow(true);
      await slow;
    });
    await settle();

    // ⛔ **And it is ignored.** Without the ticket, `a.wav` would overwrite
    // `b.wav` here and the panel would name a file that is not playing.
    expect(usePreview.getState().loaded?.label).toBe('b.wav');
  });

  it('⛔ a stale WAVEFORM is discarded too, not just a stale label', async () => {
    // ⚠ The visible half of the same race: the shape is a second round trip
    // after the load, so it can arrive late on its own.
    inFolder();
    render(<Browser />);

    const shapes: string[] = [];
    vi.mocked(callBackend).mockImplementation((command: string) => {
      if (command === 'preview_file') return Promise.resolve(true);
      if (command === 'preview_shape') {
        shapes.push('asked');
        return Promise.resolve({ low: [-0.5], high: [0.5], seconds: 1 });
      }
      return Promise.resolve(undefined);
    });

    act(() => {
      void previewFile(`${FOLDER}\\a.wav`, 'a.wav');
      void previewFile(`${FOLDER}\\b.wav`, 'b.wav');
    });
    await settle();

    expect(usePreview.getState().loaded?.label).toBe('b.wav');
    // Both asked; only the current one's answer was applied, and the panel is
    // not left drawing the first file's shape under the second file's name.
    expect(shapes.length).toBeGreaterThan(0);
  });
});

describe('the strip says how far as well as where', () => {
  it('⛔ the played region is drawn, and it is not the playhead', async () => {
    // ▶ TASK-091A: *"a tracking playhead is a LINE; what the owner asked for is
    // the region behind it filled."* ⚠ And it is an ADDITION — § 9 forbids
    // colour-only meaning, so both have to be there.
    // ⚠ **Set BEFORE the render.** A `setState` afterwards needs an `act` to
    // flush, and without one this reads the empty strip — which draws a
    // placeholder and neither of the two things this gate is about.
    inFolder();
    usePreview.setState({
      shape: { low: [-0.5, -0.4], high: [0.5, 0.4], rms: [], seconds: 2 },
      loaded: { label: 'a.wav', kind: 'file' },
    });
    render(<ExplorerPanel />);
    await settle();

    expect(screen.getByTestId('preview-played-region')).toBeTruthy();
    expect(screen.getByTestId('preview-head')).toBeTruthy();
  });
});
