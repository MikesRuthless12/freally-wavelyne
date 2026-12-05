/**
 * ⛔⛔ **A WINDOW WRITES WHAT IT CHANGED — NOT WHAT IT REMEMBERS** — CRS4/CRB3,
 * code review 2026-09-24.
 *
 * ▶ `update()` wrote EVERY key of `DEFAULTS`, from this window's own copy. Each
 * detached panel is its own webview with its own copy, read once at startup —
 * so a producer who changed the theme in the main window and then dragged a
 * splitter in the detached mixer got the OLD theme back: the mixer's write
 * carried the theme it had read at launch. Locale, shortcuts, sizes, the
 * prompter's size — every setting, lost to whichever window wrote last.
 *
 * ⛔ What is asserted is the DOCUMENT that reaches disk, and the store of a
 * window that comes back to the front.
 *
 * ⚠ **Since CRS4's Rust half, the page sends a PATCH** — only the keys it
 * changed — and `preferences_write` merges it into the file per key under one
 * lock, keeping Rust's own `window` key (`prefs::merge_patch`). The mock below
 * does exactly that merge, so "what reaches disk" is still what is asserted.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

const { disk, callBackend } = vi.hoisted(() => {
  const disk: { text: string | null; written: string[] } = { text: null, written: [] };
  return {
    disk,
    callBackend: vi.fn((command: string, args?: Record<string, unknown>) => {
      if (command === 'preferences_read') return Promise.resolve(disk.text);
      if (command === 'preferences_write') {
        const text = String(args?.document);
        disk.written.push(text);
        // ⚠ What Rust does with it (`prefs::merge_patch`): every key the patch
        // names is set, every other key stays, and Rust's own `window` is
        // Rust's. ⛔ #15: an object merged into an object goes ONE level
        // deeper — each part it names is set, a `null` part is taken away, and
        // every part it does not name stays.
        const isObject = (value: unknown): value is Record<string, unknown> =>
          typeof value === 'object' && value !== null && !Array.isArray(value);
        const before = JSON.parse(disk.text ?? '{}') as Record<string, unknown>;
        const patch = JSON.parse(text) as Record<string, unknown>;
        const merged: Record<string, unknown> = { ...before };
        for (const [key, value] of Object.entries(patch)) {
          const had = merged[key];
          if (isObject(value) && isObject(had)) {
            const parts: Record<string, unknown> = { ...had };
            for (const [part, next] of Object.entries(value)) {
              if (next === null) delete parts[part];
              else parts[part] = next;
            }
            merged[key] = parts;
          } else {
            merged[key] = value;
          }
        }
        if ('window' in before) merged.window = before.window;
        disk.text = JSON.stringify(merged);
      }
      return Promise.resolve(undefined);
    }),
  };
});

vi.mock('../lib/backend', () => ({
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: () => true,
}));

import {
  LAYOUT_VERSION,
  flushPreferences,
  loadPreferences,
  resetPreferencesForTest,
  usePreferences,
} from './preferences';
import './theme';

/** Lets the read-then-write finish. */
const settle = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 0));

/** What the file holds after the last write. */
function lastWritten(): Record<string, unknown> {
  expect(disk.written.at(-1), 'nothing was written').toBeDefined();
  return JSON.parse(disk.text ?? '{}') as Record<string, unknown>;
}

/** What the last write SENT — the patch. */
function lastSent(): Record<string, unknown> {
  const text = disk.written.at(-1);
  expect(text, 'nothing was written').toBeDefined();
  return JSON.parse(text ?? '{}') as Record<string, unknown>;
}

beforeEach(async () => {
  resetPreferencesForTest();
  callBackend.mockClear();
  disk.written = [];
  // ⚠ What this window read at startup: the light theme, English — ⚠ on the
  // current layout (TASK-398B), so loading it writes nothing of its own: a
  // document from before it is moved once, and `firstrun.test.ts` holds that.
  disk.text = JSON.stringify({
    theme: 'light',
    locale: 'en',
    window: { x: 1 },
    layoutVersion: LAYOUT_VERSION,
  });
  await loadPreferences();
});

describe('⛔ update() persists only what it changed', () => {
  it('⛔⛔ does not put back a setting another window changed since this one started', async () => {
    vi.useFakeTimers();
    try {
      // ⚠ The main window switches to dark and French, and writes.
      disk.text = JSON.stringify({ theme: 'dark', locale: 'fr', window: { x: 1 } });

      // ⚠ This — a detached mixer — then changes something else entirely, and
      // its ordinary debounced write goes out.
      usePreferences.getState().update({ keyboardOpen: false });
      await vi.advanceTimersByTimeAsync(1000);
    } finally {
      vi.useRealTimers();
    }

    const written = lastWritten();
    expect(written.keyboardOpen).toBe(false);
    expect(written.theme, '⛔⛔ a stale window wrote its old theme over the new one').toBe('dark');
    expect(written.locale).toBe('fr');
    // ⚠ And Rust's own key is carried through untouched.
    expect(written.window).toEqual({ x: 1 });
  });

  it('⛔ a flush — which cannot wait for a read — writes onto what focus last read', async () => {
    // ⚠ Another window chose dark; this one is brought to the front, then
    // changes something and is closed inside the debounce.
    disk.text = JSON.stringify({ theme: 'dark', locale: 'fr', window: { x: 1 } });
    window.dispatchEvent(new Event('focus'));
    await settle();

    usePreferences.getState().update({ interfaceSounds: false });
    flushPreferences();

    const written = lastWritten();
    expect(written.interfaceSounds).toBe(false);
    expect(written.theme).toBe('dark');
  });

  it('⚠ writes nothing it was not asked to — no DEFAULTS filled in', async () => {
    usePreferences.getState().update({ interfaceSounds: false });
    flushPreferences();
    await settle();

    const written = lastWritten();
    expect(Object.keys(written).sort()).toEqual([
      'interfaceSounds',
      'layoutVersion',
      'locale',
      'theme',
      'window',
    ]);
  });

  it('⛔⛔ sends ONLY the keys it changed — Rust merges them per key (CRS4)', async () => {
    // ▶ The whole document went, so two windows writing in the same instant
    // each wrote the file as it stood before the other — and one lost. ⚠ A
    // patch cannot carry another window's key, stale or otherwise.
    usePreferences.getState().update({ interfaceSounds: false });
    flushPreferences();
    await settle();

    expect(lastSent()).toEqual({ interfaceSounds: false });
  });

  it('⛔ a window that never re-read cannot put back what another wrote', async () => {
    // ⚠ The other window writes the theme; this one has not been focused since,
    // so its own copy still says light — the race a whole-document write could
    // only narrow: a flush cannot wait for a read.
    const other = JSON.stringify({ theme: 'dark' });
    await callBackend('preferences_write', { document: other });

    usePreferences.getState().update({ interfaceSounds: false });
    flushPreferences();

    const written = lastWritten();
    expect(written.interfaceSounds).toBe(false);
    expect(written.theme, '⛔⛔ a stale window put its old theme back').toBe('dark');
  });
});

describe('⛔ a window that comes to the front reads what the others changed', () => {
  it('⛔ takes the theme another window chose', async () => {
    disk.text = JSON.stringify({ theme: 'dark', locale: 'en' });

    window.dispatchEvent(new Event('focus'));
    await settle();

    expect(usePreferences.getState().theme).toBe('dark');
  });

  it('⛔ and puts that theme on the page, not only in the store', async () => {
    // ⚠ The theme is applied imperatively where it is chosen, so a store that
    // changed under a window would otherwise draw the old colours for ever.
    disk.text = JSON.stringify({ theme: 'dark', locale: 'en' });

    window.dispatchEvent(new Event('focus'));
    await settle();

    expect(window.document.documentElement.getAttribute('data-theme')).toBe('dark');
  });

  it('⚠ keeps a change of its own that has not reached the disk yet', async () => {
    usePreferences.getState().update({ keyboardOpen: false });
    disk.text = JSON.stringify({ theme: 'dark', keyboardOpen: true });

    window.dispatchEvent(new Event('focus'));
    await settle();

    expect(usePreferences.getState().keyboardOpen).toBe(false);
    expect(usePreferences.getState().theme).toBe('dark');
  });
});

describe('⛔ #15 — a window writes the PART of a setting it changed', () => {
  /** What every window read at startup: two splits, two shortcuts. */
  async function started(): Promise<void> {
    resetPreferencesForTest();
    disk.written = [];
    disk.text = JSON.stringify({
      panelSizes: { explorer: 300, room: 300, editor: 300, mixer: 200 },
      shortcuts: { 'project.undo': 'Mod+U', 'project.redo': 'Mod+R' },
      window: { x: 1 },
      layoutVersion: LAYOUT_VERSION,
    });
    await loadPreferences();
  }

  it('⛔⛔ does not put back the split another window moved since this one started', async () => {
    await started();
    // ⚠ The main window widens the explorer, and writes.
    const other = JSON.stringify({ panelSizes: { explorer: 500 } });
    await callBackend('preferences_write', { document: other });

    // ⚠ This window — a detached mixer that has not re-read — drags its own
    // split. Its copy of the explorer is still 300.
    const mine = usePreferences.getState().panelSizes;
    usePreferences.getState().update({ panelSizes: { ...mine, mixer: 420 } });
    flushPreferences();

    expect(lastSent(), 'the patch carried more than the split that moved').toEqual({
      panelSizes: { mixer: 420 },
    });
    const sizes = lastWritten().panelSizes as Record<string, number>;
    expect(sizes.mixer).toBe(420);
    expect(sizes.explorer, '⛔⛔ a stale window put its old split back').toBe(500);
  });

  it('⛔ a shortcut put back to its default goes, and another window’s stays', async () => {
    await started();
    await callBackend('preferences_write', {
      document: JSON.stringify({ shortcuts: { 'project.redo': 'Mod+Y' } }),
    });

    // ⚠ This window resets Undo: its copy, minus that one.
    usePreferences.getState().update({ shortcuts: { 'project.redo': 'Mod+R' } });
    flushPreferences();

    expect(lastSent()).toEqual({ shortcuts: { 'project.undo': null } });
    expect(lastWritten().shortcuts, '⛔ another window’s shortcut was lost').toEqual({
      'project.redo': 'Mod+Y',
    });
  });

  it('⚠ a re-read keeps its own unwritten part over the other window’s whole', async () => {
    await started();
    const mine = usePreferences.getState().panelSizes;
    usePreferences.getState().update({ panelSizes: { ...mine, mixer: 420 } });
    disk.text = JSON.stringify({
      panelSizes: { explorer: 500, room: 300, editor: 300, mixer: 200 },
    });

    window.dispatchEvent(new Event('focus'));
    await settle();

    expect(usePreferences.getState().panelSizes.mixer).toBe(420);
    expect(
      usePreferences.getState().panelSizes.explorer,
      '⛔ the re-read put this window’s stale copy of the other split back',
    ).toBe(500);
  });
});
