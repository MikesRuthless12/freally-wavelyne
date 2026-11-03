/**
 * ⛔ **THE PDF'S AND THE PRINT'S CHUNK: LOADED WHEN ONE IS ASKED FOR** — Phase M4, TASK-396.
 *
 * `export.ts` reaches this through its one `import()`; this reaches VexFlow through the sheets'
 * one door (`loadSheets()`, `src/sheets/open.ts`). So a window that never makes a PDF never loads
 * the book, the press, the print's stylesheet or the engraver (`lazy.test.ts`).
 *
 * What it wires: the sheets' data as the project holds it now (one `sheets_get`, whether or not
 * the Sheets panel is open), the Ledger's credits, the engraver, the producer's language and its
 * direction — into the book (`book.ts`), then the press for the PDF or the window's print.
 */

import i18n from '../i18n';
import { directionOf } from '../i18n/locales';
import { callBackendResult, hasBackend } from '../lib/backend';
import { refreshSheets, useSheetsData } from '../sheets/data';
import { loadSheets } from '../sheets/open';
import { bookOf, pressing, type BookSheet, type SheetsBook } from './book';
import { readCredits } from './credits';
import { canvasPress } from './press';
import { printBook } from './print';

/**
 * ⛔ **The book from the project as it stands**, or `null` with nothing to print — each sheet told
 * to `onSheet` as it is engraved.
 */
async function book(onSheet?: (sheet: BookSheet) => void): Promise<SheetsBook | null> {
  const [sheets, credits] = await Promise.all([
    loadSheets(),
    readCredits(),
    // ⚠ Asked now: the panel may be closed, and its data a project ago.
    refreshSheets(),
  ]);
  return bookOf({
    data: useSheetsData.getState(),
    sheets,
    credits,
    t: i18n.t.bind(i18n),
    language: i18n.language,
    rtl: directionOf(i18n.language) === 'rtl',
    font: getComputedStyle(document.body).fontFamily || 'sans-serif',
    blank: canvasPress.blank,
    ...(onSheet === undefined ? {} : { onSheet }),
  });
}

/**
 * ⛔ **The PDF's bytes**, told page by page; `null` with nothing to print. ⚠ Each sheet's pages are
 * pressed while the next sheet engraves (`book.ts`' `pressing`).
 */
export async function makeSheetsPdf(
  onPage: (done: number, total: number) => void,
): Promise<Uint8Array | null> {
  const run = pressing(canvasPress);
  const made = await book(run.sheet);
  return made === null ? null : run.finish(made, onPage);
}

/**
 * ⛔ **Asks the window to print**: the webview's own print through Tauri
 * (`sheets_print` → `Webview::print`: WebView2's and WebKitGTK's print, and on macOS the
 * WKWebView's print operation, which a page's `window.print()` alone does not reach); a
 * browser render with no engine prints itself.
 */
async function askToPrint(): Promise<void> {
  if (!hasBackend()) {
    window.print();
    return;
  }
  const asked = await callBackendResult('sheets_print');
  if (asked.error !== undefined) throw new Error(asked.error);
}

/** ⛔ **Prints the book**: `'nothing'` with nothing to print. */
export async function makePrint(): Promise<'printed' | 'nothing'> {
  const made = await book();
  if (made === null) return 'nothing';
  await printBook(made, askToPrint);
  return 'printed';
}
