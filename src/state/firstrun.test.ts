/**
 * ⛔⛔ **THE FIRST-RUN LAYOUT, AND THE ONE MOVE AN OLD INSTALL MAKES TO IT** —
 * TASK-398B (owner, 2026-10-31: *"right now it looks too packed in and
 * atrocious"*; answered 2026-11-02).
 *
 * ▶ His answers: the Mixer, the Explorer, the Editor and the Room start as
 * windows of their own, **hidden until toggled** — the main window opens clean.
 * Docked: the arrangement, the transport, and the Pattern Rack above the
 * arrangement. The Stage (and the Sheets) stay docked panels, hidden. Remembered
 * per machine.
 *
 * ⚠ **His own install already has a document with everything docked and
 * shown**, and a stored value beats a default — so without the move he would
 * never see the layout he asked for. The move is keyed on `layoutVersion`, runs
 * once, and touches where each panel lives and whether it shows: never a size,
 * never a theme.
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
        // ⚠ `prefs::merge_patch`'s rule: a key is set, an object into an object one level deep.
        const before = JSON.parse(disk.text ?? '{}') as Record<string, unknown>;
        const patch = JSON.parse(text) as Record<string, unknown>;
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
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: () => true,
}));

import {
  DEFAULTS,
  DETACHABLE_IDS,
  LAYOUT_VERSION,
  PANEL_IDS,
  POPPABLE_IDS,
  flushPreferences,
  loadPreferences,
  parsePreferences,
  resetPreferencesForTest,
  usePreferences,
} from './preferences';

/** Lets a debounced write go out and its read-then-write finish. */
async function written(): Promise<void> {
  flushPreferences();
  await new Promise((resolve) => setTimeout(resolve, 0));
}

/** The owner's own document before M4: every region docked and showing, his sizes. */
const BEFORE_M4 = {
  theme: 'dark',
  locale: 'en',
  centreView: 'patterns',
  panels: { explorer: true, patterns: true, editor: true, mixer: true, room: true, stage: true },
  panelSizes: { explorer: 360, room: 310, editor: 300, mixer: 200, stage: 280 },
  window: { x: 1, y: 2, width: 2560, height: 1600, maximized: true },
};

beforeEach(() => {
  resetPreferencesForTest();
  callBackend.mockClear();
  disk.written = [];
  disk.text = null;
});

describe('⛔ the first-run layout (TASK-398B)', () => {
  it('⛔ opens clean: the rack docked and shown, every other panel hidden', () => {
    expect(DEFAULTS.panels).toEqual({
      explorer: false,
      patterns: true,
      editor: false,
      mixer: false,
      room: false,
      stage: false,
      sheets: false,
      // ⛔ TASK-401: hidden by default, by the owner's word (TASK-400).
      lessons: false,
      // ⛔ Phase M6: its home is a window of its own; docked in, it shows.
      finalcheck: false,
    });
  });

  it('⛔ the Mixer, the Explorer, the Editor and the Room live in windows of their own', () => {
    expect(DEFAULTS.poppedOut).toEqual({
      explorer: true,
      patterns: false,
      editor: true,
      mixer: true,
      room: true,
      // ⛔ Phase M6: the Final check window, like the Mixer (TASK-410's answer).
      finalcheck: true,
    });
  });

  it('⚠ only a panel that can be a window can live in one: never the stage, the sheets or the lessons', () => {
    // ⛔ The three that follow the application window's clock (`DETACHABLE_IDS`).
    expect([...POPPABLE_IDS]).toEqual(
      PANEL_IDS.filter((id) => (DETACHABLE_IDS as readonly string[]).includes(id)),
    );
    expect(POPPABLE_IDS as readonly string[]).not.toContain('stage');
    expect(POPPABLE_IDS as readonly string[]).not.toContain('sheets');
    expect(POPPABLE_IDS as readonly string[]).not.toContain('lessons');
  });

  it('⛔ the Sheets and the Lessons panels are registered, appended, so Mod+1…6 keep their regions', () => {
    expect([...PANEL_IDS]).toEqual([
      'explorer',
      'patterns',
      'editor',
      'mixer',
      'room',
      'stage',
      'sheets',
      // ⛔ TASK-401: the eighth, `Mod+8`.
      'lessons',
      // ⛔ Phase M6: the ninth, `Mod+9` — the Final check window.
      'finalcheck',
    ]);
  });

  it('⚠ a document from before the Lessons panel reads with it hidden, at its opening width', () => {
    // ⚠ `readFlags` and `readSizes` default a key they do not find: an M4 file
    // (the current layout version, no `lessons` anywhere) keeps its own layout
    // and gains the panel hidden.
    const m4 = parsePreferences({
      layoutVersion: LAYOUT_VERSION,
      panels: { ...DEFAULTS.panels, lessons: undefined, stage: true },
      panelSizes: { ...DEFAULTS.panelSizes, lessons: undefined, room: 410 },
    });
    expect(m4.panels.lessons).toBe(false);
    expect(m4.panels.stage, 'the rest of the document is still read').toBe(true);
    expect(m4.panelSizes.lessons).toBe(DEFAULTS.panelSizes.lessons);
    expect(m4.panelSizes.room).toBe(410);
  });

  it('⚠ the rack opens compact above the arrangement, with a size of its own', () => {
    expect(DEFAULTS.panelSizes.patterns).toBeGreaterThanOrEqual(160);
    expect(DEFAULTS.panelSizes.patterns).toBeLessThanOrEqual(260);
  });

  it('a document with nothing in it is the first-run layout', () => {
    expect(parsePreferences({})).toEqual(DEFAULTS);
  });
});

describe('⛔⛔ the one-time move to the new layout', () => {
  it('⛔ a document from before M4 opens on the new layout', () => {
    const read = parsePreferences(BEFORE_M4);
    expect(read.panels, '⛔⛔ the old docked layout beat the one the owner asked for').toEqual(
      DEFAULTS.panels,
    );
    expect(read.poppedOut).toEqual(DEFAULTS.poppedOut);
  });

  it('⛔ and keeps everything that is not where a panel lives or whether it shows', () => {
    const read = parsePreferences(BEFORE_M4);
    expect(read.theme).toBe('dark');
    expect(read.panelSizes).toMatchObject(BEFORE_M4.panelSizes);
    // ⚠ The rack's own height is new: it opens at its default.
    expect(read.panelSizes.patterns).toBe(DEFAULTS.panelSizes.patterns);
  });

  it('⛔ once moved, the producer’s own layout is kept: it runs ONCE', () => {
    const mine = {
      layoutVersion: LAYOUT_VERSION,
      panels: { ...DEFAULTS.panels, mixer: true, patterns: false },
      poppedOut: { ...DEFAULTS.poppedOut, mixer: false },
    };
    const read = parsePreferences(mine);
    expect(read.panels.mixer).toBe(true);
    expect(read.panels.patterns).toBe(false);
    expect(read.poppedOut.mixer, 'a mixer docked back in was popped out again').toBe(false);
  });

  it('⚠ a document a later build wrote is not moved backwards', () => {
    const read = parsePreferences({
      layoutVersion: LAYOUT_VERSION + 1,
      panels: { ...DEFAULTS.panels, room: true },
      poppedOut: { ...DEFAULTS.poppedOut, room: false },
    });
    expect(read.panels.room).toBe(true);
    expect(read.poppedOut.room).toBe(false);
  });

  it('⚠ a hand-edited version that is not a number is a document to move', () => {
    for (const rubbish of ['2', null, true, Number.NaN]) {
      const read = parsePreferences({ ...BEFORE_M4, layoutVersion: rubbish });
      expect(read.panels, String(rubbish)).toEqual(DEFAULTS.panels);
    }
  });

  it('⛔⛔ the move is WRITTEN on the launch that makes it, so it never runs again', async () => {
    disk.text = JSON.stringify(BEFORE_M4);
    await loadPreferences();
    expect(usePreferences.getState().panels).toEqual(DEFAULTS.panels);
    await written();

    const stored = JSON.parse(disk.text ?? '{}') as Record<string, unknown>;
    expect(stored.layoutVersion, '⛔ the move was never recorded').toBe(LAYOUT_VERSION);
    expect(stored.panels).toMatchObject(DEFAULTS.panels);
    expect(stored.poppedOut).toEqual(DEFAULTS.poppedOut);
    // ⚠ Nothing else was rewritten: the sizes and the theme are the producer's.
    expect(stored.panelSizes).toEqual(BEFORE_M4.panelSizes);
    expect(stored.theme).toBe('dark');

    // ⛔ The next launch, after the producer docked the mixer back in: kept.
    resetPreferencesForTest();
    disk.written = [];
    usePreferences.getState().update({
      poppedOut: { ...DEFAULTS.poppedOut, mixer: false },
      panels: { ...DEFAULTS.panels, mixer: true },
    });
    await written();
    resetPreferencesForTest();
    disk.written = [];
    await loadPreferences();
    await written();
    expect(usePreferences.getState().poppedOut.mixer).toBe(false);
    expect(usePreferences.getState().panels.mixer).toBe(true);
    expect(disk.written, 'a launch on the current layout rewrote it').toEqual([]);
  });

  it('⚠ a first run records the version too, so its first change is never moved away', async () => {
    disk.text = null;
    await loadPreferences();
    await written();
    const stored = JSON.parse(disk.text ?? '{}') as Record<string, unknown>;
    expect(stored.layoutVersion).toBe(LAYOUT_VERSION);
  });
});
