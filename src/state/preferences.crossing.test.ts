/**
 * ⛔⛔ **A RE-READ THAT CROSSES THIS WINDOW'S OWN WRITE DOES NOT UNDO IT** — fix-dock, M4's release
 * window (2026-11-02).
 *
 * ▶ Found checking TASK-398B's dock and pop-out: where a panel lives (`poppedOut`) is a preference,
 * written by whichever window's button was pressed and re-read by the others on the `prefs`
 * counter (`state/windows.ts`) and on focus. Rust answers `preferences_read` and
 * `preferences_write` in the order they were asked. So a re-read asked while this window's write
 * was still reading is answered with the document from BEFORE the write — and `write()` forgot its
 * patch (`landing`) the moment it sent it, not when Rust had it. The re-read then laid nothing over
 * that old document, and the window's own pop-out went back to docked until the next counter.
 *
 * ⚠ The mock below is that main thread: every call is queued, and answered one at a time in the
 * order it was asked, when the test says so.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const { rust, callBackend } = vi.hoisted(() => {
  const rust: { text: string | null; held: boolean; queue: (() => void)[] } = {
    text: null,
    held: false,
    queue: [],
  };
  const isObject = (value: unknown): value is Record<string, unknown> =>
    typeof value === 'object' && value !== null && !Array.isArray(value);
  return {
    rust,
    callBackend: vi.fn(
      (command: string, args?: Record<string, unknown>) =>
        new Promise((resolve) => {
          const answer = (): void => {
            if (command === 'preferences_read') {
              resolve(rust.text);
              return;
            }
            if (command === 'preferences_write') {
              // ⚠ `prefs::merge_patch`: a key is set; an object into an object one level deep.
              const merged = JSON.parse(rust.text ?? '{}') as Record<string, unknown>;
              const patch = JSON.parse(String(args?.document)) as Record<string, unknown>;
              for (const [key, value] of Object.entries(patch)) {
                const had = merged[key];
                merged[key] = isObject(value) && isObject(had) ? { ...had, ...value } : value;
              }
              rust.text = JSON.stringify(merged);
            }
            resolve(undefined);
          };
          if (rust.held) rust.queue.push(answer);
          else answer();
        }),
    ),
  };
});

vi.mock('../lib/backend', () => ({
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: () => true,
}));

import {
  DEFAULTS,
  LAYOUT_VERSION,
  loadPreferences,
  rereadPreferences,
  resetPreferencesForTest,
  usePreferences,
} from './preferences';

/** Rust answers the oldest call it holds, and the page runs what that answer lets it. */
async function answerNext(): Promise<void> {
  rust.queue.shift()?.();
  await vi.advanceTimersByTimeAsync(0);
}

beforeEach(async () => {
  resetPreferencesForTest();
  rust.held = false;
  rust.queue = [];
  // ⚠ The main window, with the Mixer docked: its own window's ⇲ wrote that (TASK-398B).
  rust.text = JSON.stringify({
    layoutVersion: LAYOUT_VERSION,
    poppedOut: { ...DEFAULTS.poppedOut, mixer: false },
    panels: { ...DEFAULTS.panels, mixer: true },
  });
  await loadPreferences();
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe('⛔ a re-read crossing this window’s own write', () => {
  it('⛔⛔ the main window’s ⇱ stays popped out while Rust answers a re-read asked before it stored', async () => {
    rust.held = true;
    // ⚠ The ⇱ on the docked Mixer: `popOutPanel` writes the new home (the debounce runs out).
    const { poppedOut, update } = usePreferences.getState();
    update({ poppedOut: { ...poppedOut, mixer: true } });
    await vi.advanceTimersByTimeAsync(250);
    expect(rust.queue, 'the write’s own read').toHaveLength(1);

    // ⚠ Another window wrote, or this one was focused: a re-read, asked while the write reads.
    void rereadPreferences();
    expect(rust.queue).toHaveLength(2);

    // Rust answers the write's read; the page sends the patch, queued behind the re-read.
    await answerNext();
    expect(rust.queue, 'the re-read, then the write').toHaveLength(2);

    // Rust answers the re-read — from the document as it stood before the write.
    await answerNext();
    expect(
      usePreferences.getState().poppedOut.mixer,
      '⛔⛔ a re-read answered before the write landed put the Mixer back in the main window',
    ).toBe(true);

    // And the write lands: on disk, and still in the window.
    await answerNext();
    expect((JSON.parse(rust.text ?? '{}') as typeof DEFAULTS).poppedOut.mixer).toBe(true);
    expect(usePreferences.getState().poppedOut.mixer).toBe(true);
  });

  it('⚠ once Rust has the write, a re-read takes the disk as it is — nothing of this window’s lingers', async () => {
    const { poppedOut, update } = usePreferences.getState();
    update({ poppedOut: { ...poppedOut, mixer: true } });
    await vi.advanceTimersByTimeAsync(250);

    // ⚠ Another window docks it again after this one's write landed: that is the newer word.
    rust.text = JSON.stringify({
      ...(JSON.parse(rust.text ?? '{}') as object),
      poppedOut: { ...DEFAULTS.poppedOut, mixer: false },
    });
    await rereadPreferences();
    expect(usePreferences.getState().poppedOut.mixer).toBe(false);
  });
});
