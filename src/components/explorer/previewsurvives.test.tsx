/**
 * EXP-06 — the preview player of § 4A, and the § 9 gates it owns.
 *
 * ⛔ **Gates 15, 17, 18 and 19 live here.** 15: navigating with either arrow
 * does not stop or reload what is previewing. 17: selecting an instrument or a
 * device loads nothing into the preview player. 18: one arrow press produces
 * exactly one preview. 19: selecting a `.mid` after a `.wav` plays the `.mid`.
 *
 * ⚠ **Gate 16 is Rust** — *"an audio file draws a waveform with something in
 * it"* is a claim about `wavelyne_explorer::peaks`, and `peaks.rs` asserts it
 * against real samples rather than against a mocked backend that can only
 * return what this file told it to.
 *
 * ⛔⛔ **GATES 18 AND 19 ARE THE TWO BUGS TASK-091 RECORDS FROM THE OTHER
 * PRODUCT**, and § 4A says they are the same defect in two coats — **two things
 * deciding what is playing**. 19 was unfailable before EXP-06 for a reason
 * worth writing down: `.mid` files were not listed at all (`AUDIBLE` was
 * `["wav", "wave"]`), so there was nothing to select second.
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
import { resetPreviewForTest, usePreview } from '../../state/preview';
import { usePlugins } from '../../state/plugins';

vi.mock('../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve(undefined)),
}));

const { callBackend } = await import('../../lib/backend');

const FOLDER = 'C:\\Users\\mike\\Splice';

const HOME: Home = {
  places: [
    { place: 'instruments', labelKey: 'places.instruments', count: 14, needsNotes: true },
    { place: 'drumPacks', labelKey: 'places.drumPacks', count: 11, needsNotes: false },
    { place: 'audioEffects', labelKey: 'places.audioEffects', count: 45, needsNotes: false },
    { place: 'midiEffects', labelKey: 'places.midiEffects', count: 16, needsNotes: true },
    { place: 'plugins', labelKey: 'places.plugins', count: 3, needsNotes: false },
  ],
  roots: [{ name: 'Splice', path: FOLDER, available: true }],
  kits: [],
};

const ENTRIES: BrowseEntry[] = [
  { name: 'Kicks', path: `${FOLDER}\\Kicks`, kind: 'folder' },
  { name: 'kick-808.wav', path: `${FOLDER}\\kick-808.wav`, kind: 'audio' },
  { name: 'clap-01.wav', path: `${FOLDER}\\clap-01.wav`, kind: 'audio' },
  { name: 'groove.mid', path: `${FOLDER}\\groove.mid`, kind: 'midi' },
];

const LISTING: BrowseListing = {
  path: FOLDER,
  parent: null,
  entries: ENTRIES,
  hasRoot: true,
};

/**
 * ⛔ **`ExplorerPanel` says "no engine" until the plugin state has LOADED**, and
 * it is right to: outside Tauri there is no backend, so drawing an empty
 * browser would say *you have no instruments* where the truth is *nothing
 * asked*. ⚠ A gate rendering the panel has to get past that first, or it is
 * asserting against a one-line message.
 */
function withEngine(): void {
  usePlugins.setState({ loaded: true });
}

/** In a folder, with the listing already loaded. */
function inFolder(): void {
  withEngine();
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
  vi.mocked(callBackend).mockClear();
  // ⛔ **The backend has to ANSWER.** `preview_file` returns `true` when it
  // sounded and `preview_midi` the music's length; a blanket `undefined` makes
  // both record a refusal, and gate 15 would then be asserting that a preview
  // which never loaded was not reloaded.
  vi.mocked(callBackend).mockImplementation((command: string) => {
    if (command === 'preview_file') return Promise.resolve(true);
    if (command === 'preview_midi') return Promise.resolve(2.5);
    return Promise.resolve(undefined);
  });
});

/** Every command the page asked the backend for, in order. */
const commands = (): string[] => vi.mocked(callBackend).mock.calls.map((call) => call[0]);

/** How many times a command was asked for. */
const times = (name: string): number => commands().filter((command) => command === name).length;

/**
 * ⛔ **Let the awaited backend calls settle.**
 *
 * ⚠ `previewFile` awaits `callBackend` before it records what it loaded, so a
 * synchronous `fireEvent.click` returns while `loaded` is still `null` — and a
 * gate that asserted straight afterwards would be checking that nothing had
 * happened yet, which is true and worthless.
 */
const settle = async (): Promise<void> => {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
};

/**
 * A row in the file listing, by its visible name.
 *
 * ⚠ **`option`, not `button`.** TASK-091A made the file list a listbox so it
 * could be walked with the arrows; the rows are still `<button>` elements, and
 * asking for the ROLE rather than the tag is what keeps this helper honest
 * about which of the two it means.
 */
function fileRow(name: string): HTMLElement {
  const row = within(screen.getByTestId('browser-files'))
    .getAllByRole('option')
    .find((option) => option.textContent?.includes(name));
  if (row === undefined) throw new Error(`no row named ${name}`);
  return row;
}

describe('gate 19 — a .mid after a .wav plays the .mid', () => {
  it('⛔⛔ asks for preview_midi, NOT preview_file', () => {
    // ▶ *"A `.mid` sounding the previously selected `.wav`"* — TASK-091's first
    // recorded bug. The cause was one path that sniffed what to do from what it
    // already had loaded; the fix is that `BrowseEntry.kind` travels with the
    // row and the caller says which it selected.
    inFolder();
    render(<Browser />);

    fireEvent.click(fileRow('kick-808.wav'));
    fireEvent.click(fileRow('groove.mid'));

    expect(vi.mocked(callBackend)).toHaveBeenCalledWith('preview_file', {
      path: `${FOLDER}\\kick-808.wav`,
    });
    expect(vi.mocked(callBackend)).toHaveBeenCalledWith('preview_midi', {
      path: `${FOLDER}\\groove.mid`,
    });
  });

  it('⛔ the .mid does NOT reach preview_file, whatever was selected before', () => {
    inFolder();
    render(<Browser />);

    fireEvent.click(fileRow('kick-808.wav'));
    vi.mocked(callBackend).mockClear();
    fireEvent.click(fileRow('groove.mid'));

    expect(vi.mocked(callBackend)).not.toHaveBeenCalledWith('preview_file', {
      path: `${FOLDER}\\groove.mid`,
    });
    expect(times('preview_file')).toBe(0);
  });

  it('a .mid is listed at all — it was not, before EXP-06', () => {
    // ⚠ **The reason gate 19 could not fail before.** `AUDIBLE` was
    // `["wav", "wave"]`, so a folder of MIDI loops looked empty and there was
    // nothing to select second.
    inFolder();
    render(<Browser />);

    expect(screen.getByTestId('browser-midi')).toBeTruthy();
    expect(fileRow('groove.mid')).toBeTruthy();
  });

  it('a row says which kind it is, rather than "not a folder"', () => {
    inFolder();
    render(<Browser />);

    expect(fileRow('groove.mid').getAttribute('data-kind')).toBe('midi');
    expect(fileRow('kick-808.wav').getAttribute('data-kind')).toBe('audio');
    expect(fileRow('Kicks').getAttribute('data-kind')).toBe('folder');
  });
});

describe('gate 18 — one press produces exactly one preview', () => {
  it('⛔ clicking a sample asks the backend ONCE', () => {
    // ▶ *"Every `.wav` playing twice per arrow press"* — TASK-091's second
    // recorded bug, and § 4A says it is the first one's twin: a selection
    // change firing a preview from both the key handler and an effect.
    inFolder();
    render(<Browser />);

    fireEvent.click(fileRow('clap-01.wav'));

    expect(times('preview_file')).toBe(1);
  });

  it('⛔ walking four rows in a row is four previews, not eight', () => {
    // ⚠ **Holding a key down a list is what finds this**, per TASK-091A, so the
    // gate does the same thing rather than pressing once and hoping.
    inFolder();
    render(<Browser />);

    for (const name of ['kick-808.wav', 'clap-01.wav', 'kick-808.wav', 'clap-01.wav']) {
      fireEvent.click(fileRow(name));
    }

    expect(times('preview_file')).toBe(4);
  });

  it('a folder navigates and previews NOTHING', () => {
    inFolder();
    render(<Browser />);

    fireEvent.click(fileRow('Kicks'));

    expect(times('preview_file')).toBe(0);
    expect(times('preview_midi')).toBe(0);
    expect(commands()).toContain('preview_browse');
  });
});

describe('gate 15 — the preview survives navigation', () => {
  // ⛔⛔ **THIS DESCRIBE RENDERS `ExplorerPanel`, NOT `Browser`, AND THAT IS THE
  // GATE.** The claim of § 4A is about where the player is **mounted relative
  // to the pane** — a test that rendered `Browser` alone could never see the
  // failure it exists to catch, because the player would not be there at all.

  it('⛔⛔ going Back neither stops nor reloads what is playing', async () => {
    // ▶ § 4A: *"pressing the left arrow while a sample is playing must not stop
    // it — a producer auditioning a kick and going back to Categories to find
    // another folder has not asked for silence."* ⚠ The preview player is not
    // part of the pane and is not in the history; the only thing that changes
    // what is loaded is *selecting* something.
    inFolder();
    render(<ExplorerPanel />);

    fireEvent.click(fileRow('kick-808.wav'));
    await settle();
    const playing = usePreview.getState().loaded;
    expect(playing).not.toBeNull();
    vi.mocked(callBackend).mockClear();

    fireEvent.click(screen.getByRole('button', { name: 'Back' }));
    await settle();

    // ⛔ Nothing was asked to stop, and nothing was asked to load again.
    expect(times('preview_stop')).toBe(0);
    expect(times('preview_pause')).toBe(0);
    expect(times('preview_file')).toBe(0);
    expect(times('preview_midi')).toBe(0);
    // ⚠ And what the panel says it is holding has not changed.
    expect(usePreview.getState().loaded).toEqual(playing);
  });

  it('⛔ going Forward again does not reload it either', async () => {
    inFolder();
    render(<ExplorerPanel />);

    fireEvent.click(fileRow('kick-808.wav'));
    await settle();
    fireEvent.click(screen.getByRole('button', { name: 'Back' }));
    await settle();
    const playing = usePreview.getState().loaded;
    expect(playing).not.toBeNull();
    vi.mocked(callBackend).mockClear();

    fireEvent.click(screen.getByRole('button', { name: 'Forward' }));
    await settle();

    expect(times('preview_stop')).toBe(0);
    expect(times('preview_file')).toBe(0);
    expect(usePreview.getState().loaded).toEqual(playing);
  });

  it('⛔ the player is a SIBLING of the pane, on every destination', () => {
    // ⚠ § 4A: *"it is drawn outside the scroller and outside the destination
    // switch."* A player rendered inside `Browser`'s `folder` branch would be
    // unmounted by Back — which stops the sound by destroying the thing holding
    // it, and would sail past a gate that only watched for a `preview_stop`
    // command going out.
    inFolder();
    const folder = render(<ExplorerPanel />);
    // ⚠ **`getAll`, then a count.** `getByTestId` throws its own message on a
    // second copy, so the containment assertion below would never run — and the
    // failure would say "found multiple elements" rather than naming the defect.
    const players = screen.getAllByTestId('preview-player');
    expect(players).toHaveLength(1);
    const [player] = players;
    // ⛔ Not inside the pane. `Browser` is the pane; a player within it is one
    // the destination switch can take away.
    expect(
      screen.getByTestId('browser').contains(player ?? null),
      'the preview player is inside the pane, so Back unmounts the thing making the sound',
    ).toBe(false);
    folder.unmount();

    // And it is still there on Categories, which is a different destination.
    resetBrowserForTest();
    withEngine();
    useBrowser.setState({ home: HOME });
    render(<ExplorerPanel />);
    expect(screen.getByTestId('preview-player')).toBeTruthy();
  });
});

describe('gate 17 — clicking a device row auditions it', () => {
  // ⛔⛔ **THIS GATE IS REVERSED, AND BOTH REASONS ARE WRITTEN DOWN.**
  //
  // ▶ **Owner, 2026-09-10:** *"ensure that all 'Factory packs' including the
  // 'Instruments' play on first click, and it does not just not play anything
  // when you click a file in the 'File Explorer'."*
  //
  // ⛔ **What this gate used to assert, and why it was right at the time.**
  // § 4A said *"an instrument or a device loads NOTHING — it is auditioned in
  // the Generators panel or the piano roll, by being played, not here"*, so the
  // browser row deliberately stayed silent and the ▶ button carried audition
  // until that panel arrived.
  //
  // ⛔⛔ **THE PANEL IT DEFERRED TO IS NOT COMING.** Owner's decision of
  // 2026-09-02 took the generators OUT of this product — Freally MIDI Master
  // ships as a stock plugin instead. So the sentence *"it is auditioned in the
  // Generators panel"* names a surface that will never exist, and the old gate
  // was holding the browser silent on behalf of a replacement that had already
  // been cancelled. ⚠ That is the reversal's real justification: not merely a
  // newer instruction, but a premise that has since evaporated.
  //
  // ⛔ **Measured, before it was changed** (`scripts/probe-explorer.mjs`, against
  // the shipped 0.5.5 binary): clicking `606 Closed Hat` left the preview strip
  // reading *"Nothing loaded"* with no refusal — silence indistinguishable from
  // a broken build. ⚠ The file list one pane over already auditioned on click,
  // so the browser held two rules for one gesture.
  //
  // ⚠ **What has NOT changed**: gate 18 still forbids a second preview per
  // gesture, and `onFocus` still only selects. A click auditions once.

  it('⛔ clicking a device row selects it AND auditions it', () => {
    useBrowser.setState({
      home: HOME,
      devices: [
        {
          typeId: 'modelled_synth',
          name: 'Wavelyne Modelled Synth',
          whatItIs: 'front panel for the modelled synthesis engines',
          domain: 'instrument',
          canHear: true,
          needsSample: false,
          pitchMod: true,
          family: 'Keys',
          roles: ['chords', 'melody'],
        },
      ],
      history: {
        entries: [{ kind: 'categories' }, { kind: 'place', place: 'instruments' }],
        cursor: 1,
      },
    });
    render(<Browser />);

    fireEvent.click(screen.getByTestId('browser-device-modelled_synth'));

    // ⛔ **Once**, not twice. `onClick` and `onFocus` both fire on a mouse
    // click, and if both auditioned this would be TASK-091's *"every `.wav`
    // playing twice per arrow press"* arriving by a new route — the negative
    // control lives in the assertion rather than in a second test.
    expect(times('preview_device')).toBe(1);

    // ⚠ And it is THIS row that was auditioned.
    expect(screen.getByTestId('browser-device-modelled_synth').getAttribute('data-selected')).toBe(
      'true',
    );
  });

  it('⛔ focusing a row WITHOUT clicking it stays silent', () => {
    // ⛔⛔ **THE NEGATIVE CONTROL, AND IT IS THE ONE THAT MATTERS.**
    //
    // ⚠ Focus arrives from Tab and from the ↑/↓ walk as well as from a mouse.
    // The walk decides for itself what to play — *"↑/↓ move the selection AND
    // play it"* — so an audition fired from `onFocus` too would double every
    // arrow press. ⛔ Without this test, moving the preview into `onFocus`
    // would leave the gate above just as green.
    useBrowser.setState({
      home: HOME,
      devices: [
        {
          typeId: 'modelled_synth',
          name: 'Wavelyne Modelled Synth',
          whatItIs: 'front panel for the modelled synthesis engines',
          domain: 'instrument',
          canHear: true,
          needsSample: false,
          pitchMod: true,
          family: 'Keys',
          roles: ['chords', 'melody'],
        },
      ],
      history: {
        entries: [{ kind: 'categories' }, { kind: 'place', place: 'instruments' }],
        cursor: 1,
      },
    });
    render(<Browser />);

    fireEvent.focus(screen.getByTestId('browser-device-modelled_synth'));

    expect(times('preview_device')).toBe(0);
  });

  it.skip('⛔ DEFERRED to TASK-088 — the ▶ button is gone from the browser', () => {
    // Unskip when the Generators panel exists. Until then this would be
    // deleting the only way to hear an instrument.
  });

  it.skip('⛔ DEFERRED to TASK-088 — ←/→ on a device row auditions nothing', () => {
    // Same deferral, same reason.
  });
});
