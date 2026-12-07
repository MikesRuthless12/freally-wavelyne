/**
 * ⛔⛔ **THE SHEETS PANEL LOADS WHEN IT IS FIRST SHOWN, NEVER AT COLD START** — Phase M4 /simplify
 * (EFF#18; the engraver's own rule, `src/sheets/lazy.test.ts`, carried to the panel).
 *
 * The panel is hidden by default, so its whole subtree — the tray, the desk, the reader, the grips,
 * the engravings and its stylesheet — comes through **one `import()`** in `regionContent.tsx` when
 * the Sheets region is first drawn. ⚠ Two light pieces stay with the window: `reader.ts` (the
 * shortcut table's 1–9 and Esc call it, and the Lyric Lane's *Lead sheet* opens the reader) and
 * `entries.ts`' ids, which it names.
 *
 * ⚠ Watched failing first: with `SheetsPanel` imported statically, *never in what main.tsx reaches*
 * went red, naming the panel and everything under it.
 */

import { resolve } from 'node:path';

import { describe, expect, it } from 'vitest';

import { staticGraph } from '../../sheets/test/graph';

const ROOT = resolve(__dirname, '..', '..', '..');

/** The panel's own modules: none of them may load with the window. */
const PANEL = [
  'src/components/sheets/SheetsPanel.tsx',
  'src/components/sheets/SheetTray.tsx',
  'src/components/sheets/SheetDesk.tsx',
  'src/components/sheets/SheetReader.tsx',
  'src/components/sheets/Grip.tsx',
  'src/components/sheets/BalanceSlider.tsx',
  'src/components/sheets/engraving.ts',
  'src/styles/sheets.css',
];

describe('⛔⛔ the Sheets panel at cold start (EFF#18)', () => {
  // ⚠ Each graph walked once, as the test file is collected: walked inside a test, two of them took
  // 5.5 s with a peer's CI sharing the machine and ran past vitest's 5 s (M4's close).
  const main = staticGraph(ROOT, 'src/main.tsx');
  const regions = staticGraph(ROOT, 'src/components/layout/regionContent.tsx');
  const panel = staticGraph(ROOT, 'src/components/sheets/SheetsPanel.tsx');

  it('walks the whole application from main.tsx, and reaches the shortcut keys’ door (the control)', () => {
    expect(main.unresolved).toEqual([]);
    expect(main.files).toContain('src/components/layout/regionContent.tsx');
    expect(main.files).toContain('src/components/sheets/reader.ts');
  });

  it('⛔ is never in what main.tsx reaches statically', () => {
    expect([...main.files].filter((file) => PANEL.includes(file))).toEqual([]);
  });

  it('⛔ is loaded by the region that draws it, through one import()', () => {
    expect([...regions.lazy]).toContain('src/components/sheets/SheetsPanel.tsx');
    // The panel itself reaches every piece of it (anti-vacuity: the list is the panel's).
    for (const file of PANEL) expect(panel.files, file).toContain(file);
  });
});
