/**
 * ⛔⛔ **THE PICK IS NEVER LOST** — TASK-901 (the owner, 2026-11-16: *"ensure that when you
 * add a pattern, that when you click it in the history, that you can always click to draw it
 * in the arrangement view when the drawing tool is selected"*; *the history* is the pattern
 * list, his answer of the same night).
 *
 * ▶ What it was (the release build over CDP): a pattern added in the Pattern Rack, or pressed
 * in its list, was never the picker's — only a press in the arrangement's own list picked — so
 * the Draw and Paint tools placed nothing, and said nothing. And a pick that was made could be
 * dropped by a read of the list that had not caught up.
 *
 * One case per way the pick was lost. Coverage id: `@arrange.paint-picked-pattern`.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { PaletteItem } from '../bindings/PaletteItem';
import { idleSnapshot } from '../test/snapshot';

/** What Rust holds: the list, and the pick kept for every window. */
const rust = {
  items: [] as PaletteItem[],
  paint: { picked: 0, key: null as string | null },
  /** Reads of the list held back until a test lets them go. */
  held: [] as (() => void)[],
  hold: false,
  asks: [] as { name: string; args: Record<string, unknown> | undefined }[],
};

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn((name: string, args?: Record<string, unknown>) => {
    rust.asks.push({ name, args });
    if (name === 'arrangement_palette') {
      const answer = { items: [...rust.items] };
      if (!rust.hold) return Promise.resolve(answer);
      return new Promise((settle) => {
        rust.held.push(() => {
          settle(answer);
        });
      });
    }
    if (name === 'paint_pick') {
      rust.paint = { picked: rust.paint.picked + 1, key: (args?.key as string | null) ?? null };
      return Promise.resolve(rust.paint.picked);
    }
    if (name === 'attention') {
      return Promise.resolve({
        selected: null,
        clip: null,
        lyricLane: { asked: 0, flow: false },
        paint: { ...rust.paint },
      });
    }
    return Promise.resolve(undefined);
  }),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => true),
}));

const { resetArrangementForTest, setTool, useArrangement } = await import('./arrangement');
const { publishSnapshot, resetMetersForTest } = await import('./meters');
const picker = await import('./picker');
const { currentItem, pick, refreshPalette, resetPickerForTest, usePicker } = picker;

function rack(id: string, tracks: string[] = ['keys']): PaletteItem {
  return {
    kind: 'rack',
    id,
    name: id,
    lengthTicks: 3840,
    tracks,
    sources: [`${id}-part`],
    placements: 0,
  };
}

/** Every promise in flight settled. */
async function settled(): Promise<void> {
  for (let round = 0; round < 6; round += 1) await Promise.resolve();
}

const asked = (name: string): Record<string, unknown>[] =>
  rust.asks.filter((ask) => ask.name === name).map((ask) => ask.args ?? {});

beforeEach(() => {
  resetArrangementForTest();
  resetMetersForTest();
  resetPickerForTest();
  rust.items = [];
  rust.paint = { picked: 0, key: null };
  rust.held = [];
  rust.hold = false;
  rust.asks = [];
});

afterEach(() => {
  resetPickerForTest();
  resetMetersForTest();
  resetArrangementForTest();
});

describe('⛔ a pattern opened or added in the Pattern Rack is the pick', () => {
  it('⛔ the pattern the producer opens becomes what the tools paint', async () => {
    rust.items = [rack('verse'), rack('chorus')];
    picker.pickPattern('chorus');
    await settled();
    expect(usePicker.getState().current).toBe('rack:chorus');
    expect(currentItem()?.id).toBe('chorus');
  });

  it('⚠ and the tool is left as it is: opening a pattern is not choosing a tool', async () => {
    rust.items = [rack('verse')];
    setTool('draw');
    picker.pickPattern('verse');
    await settled();
    expect(useArrangement.getState().tool).toBe('draw');
  });

  it('⚠ a rack with nothing open picks nothing, and keeps the pick there was', async () => {
    rust.items = [rack('verse')];
    picker.pickPattern('verse');
    picker.pickPattern(null);
    await settled();
    expect(usePicker.getState().current).toBe('rack:verse');
  });

  it('⛔ reads the list again, so a pattern just made is known before the first press', async () => {
    // The list this window last read is from before the pattern existed.
    usePicker.setState({ items: [rack('verse')] });
    rust.items = [rack('verse'), rack('new')];
    picker.pickPattern('new');
    await settled();
    expect(currentItem()?.id).toBe('new');
  });
});

describe('⛔ a read of the list never takes the pick away', () => {
  it('⛔ a read that had not caught up with a pattern just made keeps it picked', async () => {
    // ▶ The read was asked before the pattern existed and answers after the pick.
    rust.items = [rack('verse')];
    rust.hold = true;
    const stale = refreshPalette();
    rust.items = [rack('verse'), rack('new')];
    usePicker.setState({ current: 'rack:new' });
    rust.hold = false;
    for (const release of rust.held.splice(0)) release();
    await stale;
    await settled();
    expect(usePicker.getState().current, 'the stale read dropped the pick').toBe('rack:new');
    // ⚠ And the newer list is the one kept: a read asked for meanwhile is not lost.
    await refreshPalette();
    expect(currentItem()?.id).toBe('new');
  });

  it('⛔ undo takes the pattern away and redo brings it back: it is still the pick', async () => {
    rust.items = [rack('verse'), rack('new')];
    picker.pickPattern('new');
    await settled();
    // Undo: the pattern is not in the project, and nothing of it can be painted.
    rust.items = [rack('verse')];
    await refreshPalette();
    expect(currentItem(), 'a pattern that is gone must not be painted').toBeUndefined();
    // Redo: it is back, and it is what the tools paint again.
    rust.items = [rack('verse'), rack('new')];
    await refreshPalette();
    expect(currentItem()?.id).toBe('new');
  });

  it('⛔ changing the tool and coming back keeps it', async () => {
    rust.items = [rack('verse')];
    picker.pickPattern('verse');
    await settled();
    for (const tool of ['pointer', 'erase', 'blade', 'draw'] as const) setTool(tool);
    expect(currentItem()?.id).toBe('verse');
  });

  it('⚠ reads asked for together are one read at a time, and the last answer is kept', async () => {
    rust.items = [rack('verse')];
    rust.hold = true;
    const first = refreshPalette();
    const second = refreshPalette();
    const third = refreshPalette();
    rust.items = [rack('verse'), rack('late')];
    rust.hold = false;
    for (const release of rust.held.splice(0)) release();
    await Promise.all([first, second, third]);
    expect(usePicker.getState().items.map((item) => item.id)).toEqual(['verse', 'late']);
    // ⚠ Three asks, two reads: the one in flight, and one more for whatever came after.
    expect(asked('arrangement_palette')).toHaveLength(2);
  });
});

describe('⛔ the pick is every window’s', () => {
  it('⛔ a pick is told to Rust, which keeps it for the other windows', async () => {
    rust.items = [rack('verse')];
    picker.pickPattern('verse');
    await settled();
    expect(asked('paint_pick')).toEqual([{ key: 'rack:verse' }]);
    // ⚠ The arrangement's own list tells it too.
    pick('rack:verse');
    await settled();
    expect(asked('paint_pick')).toHaveLength(2);
  });

  it('⛔ a pick made in another window is taken when the attention moves', async () => {
    rust.items = [rack('verse'), rack('chorus')];
    const stop = picker.followPicks();
    publishSnapshot(idleSnapshot({ attention: 1 }));
    await settled();
    expect(usePicker.getState().current).toBeNull();
    // The rack, in a window of its own, opens Chorus.
    rust.paint = { picked: 1, key: 'rack:chorus' };
    publishSnapshot(idleSnapshot({ attention: 2 }));
    await settled();
    expect(usePicker.getState().current).toBe('rack:chorus');
    expect(currentItem()?.id, 'the list was not read for the pick').toBe('chorus');
    stop();
  });

  it('⛔ a window that starts following later takes the pick already made', async () => {
    rust.items = [rack('verse')];
    rust.paint = { picked: 3, key: 'rack:verse' };
    const stop = picker.followPicks();
    publishSnapshot(idleSnapshot({ attention: 7 }));
    await settled();
    expect(usePicker.getState().current).toBe('rack:verse');
    stop();
  });

  it('⚠ an attention that moved for something else changes no pick', async () => {
    rust.items = [rack('verse'), rack('chorus')];
    const stop = picker.followPicks();
    picker.pickPattern('chorus');
    await settled();
    publishSnapshot(idleSnapshot({ attention: 1 }));
    await settled();
    // ⚠ A track selected somewhere: the counter moves, the pick count does not.
    usePicker.setState({ current: 'rack:verse' });
    publishSnapshot(idleSnapshot({ attention: 2 }));
    await settled();
    expect(usePicker.getState().current).toBe('rack:verse');
    stop();
  });

  it('⚠ nothing is taken once the follow has stopped', async () => {
    rust.items = [rack('verse')];
    const stop = picker.followPicks();
    stop();
    rust.paint = { picked: 1, key: 'rack:verse' };
    publishSnapshot(idleSnapshot({ attention: 1 }));
    await settled();
    expect(usePicker.getState().current).toBeNull();
  });
});
