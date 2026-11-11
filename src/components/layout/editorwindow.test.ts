/**
 * ⛔⛔ **THE EDITOR'S OWN WINDOW FIRST OPENS TALL ENOUGH FOR ALL OF IT** —
 * TASK-398B (owner, 2026-11-02: *"the Editor's popped-out window FIRST opens
 * tall enough to show the piano roll's toolbar, two octaves of notes, its
 * automation lane and its take lanes all at once. Docked, the editor keeps its
 * 260 px default and scrolls. Measure the height from the real components (not
 * a guess) and pin it in a test."*).
 *
 * ▶ **How it was measured, 2026-11-02.** The real components, in Chromium
 * (WebView2's engine), against `npm run dev`, driven over CDP from a headless
 * Edge: the editor docked with a MIDI clip open on a selected track, its region
 * held at the window's width with nothing squeezing it, and every part read with
 * `getBoundingClientRect` at `--ui-scale: 1` — which is the scale a detached
 * window draws at (`AppFrame` alone writes `--ui-scale`, and a panel's window
 * has no `AppFrame`). ⚠ jsdom lays nothing out, so the numbers are recorded
 * here and the INPUTS they came from are held below: change one and this fails,
 * asking for the measurement again rather than letting the window go short.
 *
 * ⚠ **Width decides the height.** The toolbar's controls are the kit's keys,
 * one width each (`--hard-key-w`), and they wrap: 299 px of toolbar at 960 wide,
 * 287 at 1200, 235 from 1280, 189 from 1650. The automation lane's head wraps
 * too: 197 px below 1350, 149 from it. So the window is 1360 wide.
 *
 * ⚠ **What it does not count: the virtual keyboard.** It shows only for a track
 * with an instrument, open by default, and measured 174.25 px (246.75 with its
 * macro row). The owner's four parts and the keyboard together are 1188 px —
 * taller than his screen's 1019 px work area (2560 × 1600 at 150 %) — so the
 * window is his four, and with the keyboard showing the editor scrolls, or its
 * toggle folds the board away.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { LANE_HEIGHT } from '../editors/comp/layout';
import { ROW_HEIGHT } from '../editors/pianoroll/layout';
import {
  declarationsIn,
  readTokensCss,
  stripComments,
  themeDeclarations,
} from '../../styles/tokens.parse';

const ROOT = join(__dirname, '..', '..', '..');
const WINDOW_RS = readFileSync(join(ROOT, 'crates', 'wavelyne-app', 'src', 'window.rs'), 'utf8');

/** A `pub const NAME: u32 = n;` out of `window.rs`. */
function rustConst(name: string): number {
  const found = new RegExp(`pub const ${name}: u32 = (\\d+);`).exec(WINDOW_RS);
  expect(found, `${name} is gone from window.rs`).not.toBeNull();
  return Number(found?.[1]);
}

/** The width the window opens at, and the measurements taken at it. */
const WIDTH = 1360;

/** ⛔ What the real components measured at 1360 × scale 1 (see the header). */
const MEASURED = {
  /** The detached window's own bar — `.wavelyne-panel-titlebar`, `--ruler-height`. */
  panelTitlebar: 28,
  /** The region's chassis border, top and bottom. */
  regionBorder: 2,
  /** The region's header — glyph and name. */
  regionHeader: 28,
  /**
   * The editor's Clip / Device rack tabs — ⛔ THE LAYOUT PASS (TASK-437D): the kit's tab
   * rail, 28 px tabs in a 3 px well with its border. ⚠ From the stylesheet; the release
   * probe measures it.
   */
  editorTabs: 36,
  /**
   * The piano roll's toolbar — ⛔ TASK-437D/437G: ONE row of icons, 40 px and its rule
   * (it was three rows of keys, 235 px). ⚠ From the stylesheet; the release probe
   * measures it.
   */
  toolbar: 41,
  /** The automation lane: its head on one row (from 1350 wide) and its 96 px surface. */
  automation: 149,
  /** The take lanes' own row, above its lanes. */
  takeLanesHead: 29.5,
  /** The velocity lane, which the roll shows by default under the others. */
  velocityLane: 72,
  /** The window's status bar — `--statusbar-height`. */
  statusBar: 22,
} as const;

/**
 * ⛔ How many take lanes the window shows: a take and its retake, the least a
 * comp is made of. The lanes grow with every take recorded; more than this and
 * the editor scrolls to them.
 */
const TAKE_LANES = 2;

/** ⛔ Two octaves of the roll's rows. */
const TWO_OCTAVES = 24 * ROW_HEIGHT;

/** The owner's work area, in logical pixels: 2560 × 1600 at 150 %, less the taskbar. */
const OWNERS_SCREEN = { width: 1707, height: 1019 };

const sum = (): number =>
  MEASURED.panelTitlebar +
  MEASURED.regionBorder +
  MEASURED.regionHeader +
  MEASURED.editorTabs +
  MEASURED.toolbar +
  TWO_OCTAVES +
  MEASURED.automation +
  MEASURED.takeLanesHead +
  TAKE_LANES * LANE_HEIGHT +
  MEASURED.velocityLane +
  MEASURED.statusBar;

describe('⛔⛔ the editor’s window opens tall enough for all of it (TASK-398B)', () => {
  it('⛔ is the measured sum: toolbar, two octaves, automation lane, take lanes', () => {
    expect(Math.ceil(sum())).toBe(928);
    expect(rustConst('EDITOR_WINDOW_HEIGHT'), 'window.rs opens the editor at another height').toBe(
      Math.ceil(sum()),
    );
    expect(rustConst('EDITOR_WINDOW_WIDTH')).toBe(WIDTH);
  });

  it('⛔ fits the owner’s screen whole', () => {
    expect(rustConst('EDITOR_WINDOW_WIDTH')).toBeLessThanOrEqual(OWNERS_SCREEN.width);
    expect(rustConst('EDITOR_WINDOW_HEIGHT')).toBeLessThanOrEqual(OWNERS_SCREEN.height);
  });

  it('⚠ docked, the editor keeps its 260 px and scrolls', async () => {
    const { DEFAULTS } = await import('../../state/preferences');
    expect(DEFAULTS.panelSizes.editor).toBe(260);
  });

  describe('⛔ the inputs the measurement rests on — change one, measure again', () => {
    const root = declarationsIn(readTokensCss(), ':root');
    const kit = themeDeclarations('dark');
    const arrangement = stripComments(
      readFileSync(join(ROOT, 'src', 'styles', 'arrangement.css'), 'utf8') +
        readFileSync(join(ROOT, 'src', 'styles', 'editor.css'), 'utf8'),
    );

    it('the roll’s rows and the take lanes', () => {
      expect(ROW_HEIGHT).toBe(18);
      expect(LANE_HEIGHT).toBe(44);
    });

    it('the bars: the window’s and the region’s headers, and the status bar', () => {
      expect(root.get('--ruler-height')).toBe(`${MEASURED.panelTitlebar}px`);
      expect(root.get('--ruler-height')).toBe(`${MEASURED.regionHeader}px`);
      expect(root.get('--statusbar-height')).toBe(`${MEASURED.statusBar}px`);
    });

    it('the key width the toolbar and the automation head wrap by', () => {
      expect(kit.get('--hard-key-w')).toBe('260px');
    });

    it('the automation lane’s surface', () => {
      expect(/\.wavelyne-auto-surface\s*\{[^}]*\bheight:\s*96px;/.test(arrangement)).toBe(true);
    });
  });
});
