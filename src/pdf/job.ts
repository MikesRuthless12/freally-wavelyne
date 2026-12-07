/**
 * ⛔ **WHAT THE PDF AND THE PRINT ARE DOING, AND WHAT THEY CAME TO** — Phase M4, TASK-396.
 *
 * One store for both, so a second ask while one is running is seen (the menu's items are
 * disabled, the tray's button too) and its outcome is said where the producer looks
 * (`PdfStatus`): the busy line while the pages are made, then *saved*, or why not — ⛔ a refusal
 * or a failure is never silent, and a dialog the producer cancelled is not a failure.
 *
 * ⚠ **Light**: zustand alone. The book, the press and VexFlow load when a PDF is asked for
 * (`export.ts`' `import()`), never with the window.
 */

import { create } from 'zustand';

/** What is running. */
export type PdfBusy = 'pdf' | 'print';

/** What the last one came to, as the producer reads it. */
export interface PdfSaid {
  /** `alert` for a refusal or a failure; `status` for news. */
  tone: 'status' | 'alert';
  /** The sentence, translated. */
  message: string;
}

export interface PdfJob {
  busy: PdfBusy | null;
  /** Pages made, of how many (0 of 0 while the sheets are engraved). */
  done: number;
  total: number;
  said: PdfSaid | null;
}

export const usePdfJob = create<PdfJob>(() => ({ busy: null, done: 0, total: 0, said: null }));

/** Puts the last outcome away. */
export function dismissPdfSaid(): void {
  usePdfJob.setState({ said: null });
}
