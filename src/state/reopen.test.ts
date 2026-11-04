/**
 * ⛔⛔ **THE PANEL WINDOWS OPEN AT QUIT COME BACK AT LAUNCH** — TASK-408A.
 *
 * ▶ Owner, 2026-11-04, asked *"Should open windows reopen at launch?"* (since
 * 0.10.0 every launch opened with the Mixer, the Explorer, the Editor and the
 * Room hidden): **reopened as left**. Each that was open when Wavelyne quit
 * comes back where it was; one that was hidden stays hidden.
 *
 * ⚠ Each case is two launches over one preferences file: the first opens and
 * hides windows the way Rust answers them (the panel mask, `usePanels.away`),
 * the second reads the file and is held to what it asks Rust to open. Where a
 * window lands — and that one left on a screen that is gone is brought back
 * onto one — is Rust's (`window.rs`' *a window reopened off every screen is
 * brought back on*); this side only ever names regions.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type * as InterfaceSoundsModule from '../lib/interfaceSounds';

const { disk, asked, callBackend } = vi.hoisted(() => {
  const disk: { text: string | null } = { text: null };
  const asked: { name: string; args: Record<string, unknown> }[] = [];
  return {
    disk,
    asked,
    callBackend: vi.fn((name: string, args: Record<string, unknown> = {}) => {
      asked.push({ name, args });
      if (name === 'preferences_read') return Promise.resolve(disk.text);
      if (name === 'preferences_write') {
        // ⚠ `prefs::merge_patch`'s rule: a key is set, an object into an object
        // one level deep — so the file holds what Rust would.
        const before = JSON.parse(disk.text ?? '{}') as Record<string, unknown>;
        const patch = JSON.parse(String(args.document)) as Record<string, unknown>;
        for (const [key, value] of Object.entries(patch)) {
          const had = before[key];
          before[key] =
            typeof value === 'object' && value !== null && typeof had === 'object' && had !== null
              ? { ...had, ...value }
              : value;
        }
        disk.text = JSON.stringify(before);
      }
      return Promise.resolve(undefined);
    }),
  };
});

vi.mock('../lib/backend', () => ({
  hasBackend: () => true,
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined, error: undefined })),
}));

// ⛔ The interface sounds, watched: a layout restored at start-up moves no hand.
vi.mock('../lib/interfaceSounds', async (importOriginal) => ({
  ...(await importOriginal<typeof InterfaceSoundsModule>()),
  playMove: vi.fn(),
}));

import { playMove } from '../lib/interfaceSounds';

import { EULA_HASH, eulaAccepted } from './eula';
import { resetPanelsForTest, usePanels } from './panels';
import {
  DEFAULTS,
  LAYOUT_VERSION,
  POPPABLE_IDS,
  flushPreferences,
  loadPreferences,
  parsePreferences,
  resetPreferencesForTest,
  usePreferences,
  type DetachableId,
} from './preferences';
import { rememberOpenWindows, resetReopenForTest, windowsToReopen } from './reopen';
import { closeTutorial, openTutorial, resetTutorialForTest } from './tutorial';

/** This machine agreed to the agreement this build ships. */
const AGREED = { versionHash: EULA_HASH, acceptedAt: 1, appVersion: 'test' };

/** A file on the current layout, agreed — the owner's own after M4. */
const AGREED_FILE = { layoutVersion: LAYOUT_VERSION, eula: AGREED, theme: 'dark' };

/** What this launch asked Rust to reopen, one list per ask. */
const reopened = (): unknown[] =>
  asked.filter((call) => call.name === 'panels_reopen').map((call) => call.args.regions);

/** Rust's answer arriving: this region's window is showing, or not. */
function windowShowing(id: DetachableId, on: boolean): void {
  usePanels.setState((state) => ({ away: { ...state.away, [id]: on } }));
}

/** Lets a write go out and land. */
async function written(): Promise<void> {
  flushPreferences();
  await new Promise((resolve) => setTimeout(resolve, 0));
}

let stop: () => void = () => undefined;

/** A launch of the application window: the file read, then the record and the reopen started. */
async function launch(): Promise<void> {
  stop();
  resetPreferencesForTest();
  resetPanelsForTest();
  resetTutorialForTest();
  resetReopenForTest();
  asked.length = 0;
  await loadPreferences();
  stop = rememberOpenWindows();
}

/** The quit: whatever was waiting to be written goes, and the process ends. */
async function quit(): Promise<void> {
  await written();
  stop();
  stop = () => undefined;
}

beforeEach(() => {
  stop();
  stop = () => undefined;
  disk.text = JSON.stringify(AGREED_FILE);
  vi.mocked(playMove).mockClear();
});

describe('⛔⛔ a window open at quit is reopened (TASK-408A)', () => {
  it('⛔⛔ the mixer open at quit comes back at the next launch', async () => {
    await launch();
    expect(reopened(), 'a first launch reopened something').toEqual([]);
    windowShowing('mixer', true);
    await quit();

    await launch();
    expect(reopened()).toEqual([['mixer']]);
  });

  it('⛔⛔ a window hidden at quit stays hidden — its own ✕ is heard, though no page asked', async () => {
    await launch();
    windowShowing('mixer', true);
    windowShowing('room', true);
    // ⚠ The mixer's own ✕ (or Alt+F4): only Rust's answer says so.
    windowShowing('mixer', false);
    await quit();

    await launch();
    expect(reopened()).toEqual([['room']]);
  });

  it('⛔ several come back together, in the titlebar’s order', async () => {
    await launch();
    windowShowing('room', true);
    windowShowing('explorer', true);
    windowShowing('editor', true);
    await quit();

    await launch();
    expect(reopened()).toEqual([['explorer', 'editor', 'room']]);
  });

  it('⛔⛔ a crash keeps the last state: written as the window opens, never only at a clean quit', async () => {
    vi.useFakeTimers();
    try {
      await launch();
      windowShowing('editor', true);
      // ⚠ No quit, no flush: the ordinary write goes out on its own.
      await vi.advanceTimersByTimeAsync(1000);
    } finally {
      vi.useRealTimers();
    }
    const stored = JSON.parse(disk.text ?? '{}') as { openWindows?: Record<string, boolean> };
    expect(stored.openWindows?.editor, '⛔ the open editor reached the disk only at a quit').toBe(
      true,
    );

    // ⚠ The process died there: the next launch has the file as it stood.
    await launch();
    expect(reopened()).toEqual([['editor']]);
  });

  it('⚠ writes only the window that moved — never a stale copy of another’s', async () => {
    await launch();
    windowShowing('mixer', true);
    await written();
    const writes = (): unknown[] =>
      asked
        .filter((call) => call.name === 'preferences_write')
        .map((call) => JSON.parse(String(call.args.document)) as unknown);
    expect(writes().at(-1)).toEqual({ openWindows: { mixer: true } });
    windowShowing('room', true);
    await written();
    expect(writes().at(-1)).toEqual({ openWindows: { room: true } });
  });

  it('⛔ an old preferences file without the record opens with every window hidden, as before', async () => {
    // ⚠ The owner's file from 0.10.0: windows in their own homes, no record.
    disk.text = JSON.stringify({
      ...AGREED_FILE,
      poppedOut: DEFAULTS.poppedOut,
      panelWindows: { mixer: { x: 10, y: 10, width: 900, height: 500, maximized: false } },
    });
    await launch();
    expect(usePreferences.getState().openWindows).toEqual(DEFAULTS.openWindows);
    expect(reopened(), '⛔ an old file reopened a window nobody left open').toEqual([]);
  });

  it('⚠ the record is untrusted input: anything not a boolean is a window left closed', () => {
    const read = parsePreferences({
      layoutVersion: LAYOUT_VERSION,
      openWindows: { mixer: 'yes', room: 1, editor: true, arrangement: true },
    });
    expect(read.openWindows.mixer).toBe(false);
    expect(read.openWindows.room).toBe(false);
    expect(read.openWindows.editor).toBe(true);
    expect(Object.keys(read.openWindows)).not.toContain('arrangement');
  });

  it('⚠ a file the layout move takes over opens clean, whatever it recorded', () => {
    // ⚠ Before `LAYOUT_VERSION` no window lived on its own; nothing to reopen.
    const read = parsePreferences({ openWindows: { mixer: true } });
    expect(read.openWindows).toEqual(DEFAULTS.openWindows);
  });
});

describe('⛔ only what lives in a window, and only the producer’s doing', () => {
  it('⛔ a panel docked in since is not reopened as a window', async () => {
    await launch();
    windowShowing('mixer', true);
    await quit();
    // ⚠ Docked back in by hand in the file (or by a later build): it shows
    // docked, and its window stays shut.
    const stored = JSON.parse(disk.text ?? '{}') as Record<string, unknown>;
    disk.text = JSON.stringify({ ...stored, poppedOut: { ...DEFAULTS.poppedOut, mixer: false } });

    await launch();
    expect(reopened()).toEqual([]);
  });

  it('⛔ one already showing is not asked for again', async () => {
    await launch();
    windowShowing('room', true);
    await quit();
    // ⚠ The application window's page reloaded under a window still open.
    resetReopenForTest();
    windowShowing('room', true);
    expect(windowsToReopen()).toEqual([]);
  });

  it('⛔⛔ the walkthrough’s borrowing is never recorded: a crash mid-tour reopens the window', async () => {
    await launch();
    windowShowing('explorer', true);
    await written();
    // ⚠ The tour docks the Explorer in and hides its window — Rust says so.
    openTutorial();
    expect(asked.some((call) => call.name === 'panel_attach')).toBe(true);
    windowShowing('explorer', false);
    await written();
    expect(
      usePreferences.getState().openWindows.explorer,
      '⛔ the tour’s hiding was recorded',
    ).toBe(true);

    // ⚠ The process dies mid-tour.
    await launch();
    expect(reopened()).toEqual([['explorer']]);
  });

  it('⚠ and when the tour ends, the window it gives back is recorded as it is', async () => {
    await launch();
    windowShowing('explorer', true);
    openTutorial();
    windowShowing('explorer', false);
    closeTutorial();
    windowShowing('explorer', true);
    // ⚠ The producer then closes it with its ✕: that is theirs, and recorded.
    windowShowing('explorer', false);
    await quit();

    await launch();
    expect(reopened()).toEqual([]);
  });

  it('⚠ the arrangement and the prompter detach for the session and are never recorded', async () => {
    await launch();
    windowShowing('arrangement', true);
    windowShowing('prompter', true);
    await quit();
    const stored = JSON.parse(disk.text ?? '{}') as Record<string, unknown>;
    expect(stored.openWindows).toBeUndefined();

    await launch();
    expect(reopened()).toEqual([]);
  });
});

describe('⛔ how the reopen is asked', () => {
  it('⚠ waits by the agreement gate’s own rule: this text agreed, never an older one', async () => {
    // ▶ 425.2: `eulaAccepted()`, the hook's rule read outside a component — no copy of it here.
    await launch();
    expect(eulaAccepted()).toBe(true);
    usePreferences.getState().update({ eula: { ...AGREED, versionHash: 'an-older-text' } });
    expect(eulaAccepted()).toBe(false);
    usePreferences.getState().update({ eula: null });
    expect(eulaAccepted()).toBe(false);
  });

  it('⛔⛔ nothing reopens before the agreement — and it does once it is agreed', async () => {
    await launch();
    windowShowing('mixer', true);
    await quit();
    // ⚠ A materially changed agreement asks again on this launch.
    const stored = JSON.parse(disk.text ?? '{}') as Record<string, unknown>;
    disk.text = JSON.stringify({ ...stored, eula: { ...AGREED, versionHash: 'an-older-text' } });

    await launch();
    expect(reopened(), '⛔ a window reopened behind the agreement').toEqual([]);
    usePreferences.getState().update({ eula: AGREED });
    expect(reopened()).toEqual([['mixer']]);
    // ⚠ Once: another preference arriving asks nothing more.
    usePreferences.getState().update({ theme: 'light' });
    expect(reopened()).toEqual([['mixer']]);
  });

  it('⚠ once per launch, however often it is started', async () => {
    await launch();
    windowShowing('room', true);
    await quit();

    await launch();
    const again = rememberOpenWindows();
    again();
    expect(reopened()).toEqual([['room']]);
  });

  it('⛔ silent: a layout restored at start-up plays no interface sound', async () => {
    await launch();
    windowShowing('mixer', true);
    windowShowing('editor', true);
    windowShowing('mixer', false);
    await quit();

    vi.mocked(playMove).mockClear();
    await launch();
    expect(reopened()).toEqual([['editor']]);
    expect(playMove, '⛔ the reopen played a sound').not.toHaveBeenCalled();
  });

  it('⛔ every panel that can live in a window is remembered — the list, not a copy of it', async () => {
    // ⚠ Data-driven over `POPPABLE_IDS`: the Final check's window too (Phase
    // M6), and whatever joins the list next. Each made a window of its own here.
    disk.text = JSON.stringify({
      ...AGREED_FILE,
      poppedOut: Object.fromEntries(POPPABLE_IDS.map((id) => [id, true])),
    });
    await launch();
    for (const id of POPPABLE_IDS) windowShowing(id, true);
    await quit();

    await launch();
    expect(reopened()).toEqual([[...POPPABLE_IDS]]);
  });
});
