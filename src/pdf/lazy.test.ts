/**
 * ⛔⛔ **THE PDF LOADS WHEN ONE IS ASKED FOR, NEVER AT COLD START** — Phase M4, TASK-396 (the
 * sheets' own rule, `src/sheets/lazy.test.ts`, TASK-391/397, carried to `src/pdf`).
 *
 * The File menu and the Sheets panel's tray reach the PDF through its seam (`export.ts`), and
 * the seam is light: its store and the window's i18n. Everything else — the book, the press, the
 * writer, the print and its stylesheet, the Ledger's reading, and the engraver behind them —
 * comes through **one `import()`** (`./make`) when a PDF or a print is asked for; the engraver
 * through the sheets' own door (`loadSheets()`).
 */

import { readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { describe, expect, it } from 'vitest';

import { staticGraph } from '../sheets/test/graph';

const ROOT = resolve(__dirname, '..', '..');

/** The PDF's own modules, not their tests. */
const PDF = readdirSync(join(ROOT, 'src', 'pdf'))
  .filter((file) => /\.(ts|tsx)$/.test(file) && !file.includes('.test.'))
  .map((file) => `src/pdf/${file}`);

/** What may load with the window: the seam, its store, its status line. */
const LIGHT = ['src/pdf/export.ts', 'src/pdf/job.ts', 'src/pdf/PdfStatus.tsx'];

describe('⛔⛔ the PDF at cold start (TASK-396)', () => {
  const main = staticGraph(ROOT, 'src/main.tsx');

  it('walks the whole application from main.tsx, and reaches the seam (the control)', () => {
    expect(main.unresolved).toEqual([]);
    expect(main.files).toContain('src/pdf/export.ts');
    expect(main.files).toContain('src/pdf/PdfStatus.tsx');
  });

  it('⛔ reaches nothing of the PDF but the seam, its store and its status line', () => {
    expect(PDF.length).toBeGreaterThan(LIGHT.length);
    expect([...main.files].filter((file) => file.startsWith('src/pdf/')).sort()).toEqual(
      [...LIGHT].sort(),
    );
    expect(main.packages).not.toContain('vexflow');
  });

  it('⛔ the seam is light, and its one way in is `./make`', () => {
    const seam = staticGraph(ROOT, 'src/pdf/export.ts');
    expect(seam.packages).not.toContain('vexflow');
    expect([...seam.files].filter((file) => file.startsWith('src/pdf/')).sort()).toEqual([
      'src/pdf/export.ts',
      'src/pdf/job.ts',
    ]);
    expect([...seam.lazy]).toContain('src/pdf/make.ts');
  });

  it('⛔ the chunk behind it reaches VexFlow only through the sheets’ door', () => {
    const chunk = staticGraph(ROOT, 'src/pdf/make.ts');
    for (const file of [
      'src/pdf/book.ts',
      'src/pdf/pdf.ts',
      'src/pdf/press.ts',
      'src/pdf/print.ts',
    ])
      expect(chunk.files, file).toContain(file);
    // ⚠ Statically, no engraver: it comes through `open.ts`' own `import()`.
    expect(chunk.packages).not.toContain('vexflow');
    expect(chunk.files).toContain('src/sheets/open.ts');
    expect(chunk.files).not.toContain('src/sheets/engraver.ts');
    expect([...chunk.lazy]).toContain('src/sheets/engraver.ts');
  });
});
