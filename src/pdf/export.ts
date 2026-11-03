/**
 * ⛔⛔ **THE SHEETS AS A PDF, AND PRINTED** — Phase M4, TASK-396 (PRD FR-110).
 *
 * The seam the Sheets panel's tray (TASK-393) and the File menu call: [`exportSheetsPdf`] makes
 * the PDF — the cover, the credits, every track's sheet, the full score (`book.ts`) — and saves
 * it where the producer chooses; [`printSheets`] prints the same pages.
 *
 * - ⛔ **Lazy**: nothing of the book, the press or VexFlow loads before a PDF or a print is asked
 *   for — this file reaches them through one `import()` (`./make`), and `lazy.test.ts` walks the
 *   static imports from `main.tsx` to hold it.
 * - ⛔ **The page never names a path**: the PDF's bytes are the request's raw body to
 *   `sheets_pdf_save`, and nothing travels with them; Rust asks the operating system's own save
 *   dialog where they go, and names the file from the project (`wavelyne_app::sheetpdf`).
 * - ⛔ **Never silent, never rejecting**: a refusal or a failure is said (`job.ts`, shown by
 *   `PdfStatus`) and answers `'cancelled'` — nothing was saved; the tray awaits these bare.
 *   ⚠ A dialog the producer cancelled is not a failure, and says nothing.
 * - **One at a time**: a second ask of the same kind joins its own, running or waiting its turn;
 *   the other kind waits its turn — two books at once would be twice the engraving, and one busy
 *   line can say only one.
 */

import i18n from '../i18n';
import { callBackendResult, hasBackend } from '../lib/backend';
import { usePdfJob, type PdfBusy } from './job';

/** What an export came to: written where the producer chose, or the dialog cancelled. */
export type PdfOutcome = 'saved' | 'cancelled';

/** ⛔ **The most a PDF may be**: Rust's `sheetpdf::MAX_PDF_BYTES`, checked here first so the
 * producer reads why in their own language. */
export const MAX_PDF_BYTES = 256 * 1024 * 1024;

const MB = 1024 * 1024;

/** The reason a failure carries, as a sentence. */
const reasonOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** Says `key`'s sentence as an alert. */
const alert = (key: string, values?: Record<string, unknown>) =>
  usePdfJob.setState({ said: { tone: 'alert', message: i18n.t(key, values ?? {}) } });

/**
 * ⛔ **Each kind's job, running or waiting its turn** — and the turn the newest holds: one at a
 * time. ⚠ Per kind (398.2 T4): one slot for the newest job hid a PDF still being made behind the
 * print queued after it, so Export → Print → Export made the whole book twice.
 */
const pending = new Map<PdfBusy, Promise<unknown>>();
let turn: Promise<unknown> = Promise.resolve();

/** ⛔ Runs `job` as `busy`, after whatever is running; the same kind asked again joins its own. */
function oneAtATime<T>(busy: PdfBusy, job: () => Promise<T>): Promise<T> {
  const joined = pending.get(busy);
  if (joined !== undefined) return joined as Promise<T>;
  const outcome = turn.then(async () => {
    usePdfJob.setState({ busy, done: 0, total: 0, said: null });
    try {
      return await job();
    } finally {
      usePdfJob.setState({ busy: null });
      // ⚠ Over: the next ask of this kind is a new job.
      if (pending.get(busy) === outcome) pending.delete(busy);
    }
  });
  pending.set(busy, outcome);
  turn = outcome.then(
    () => undefined,
    () => undefined,
  );
  return outcome;
}

/** The pages made so far, for the busy line. */
const progress = (done: number, total: number) => usePdfJob.setState({ done, total });

/**
 * ⛔ **The PDF's bytes to `sheets_pdf_save`, as the raw body** (the one door to Rust,
 * `lib/backend.ts`): the path the producer chose, or `null` for a cancelled dialog. A refusal
 * throws its reason, which the caller says.
 */
async function save(bytes: Uint8Array): Promise<string | null> {
  // ⛔ A `Uint8Array` is sent as the request's body, not as JSON arguments: nothing else rides.
  const saved = await callBackendResult<string | null>('sheets_pdf_save', bytes);
  if (saved.error !== undefined) throw new Error(saved.error);
  return typeof saved.value === 'string' ? saved.value : null;
}

/** ⛔ **Makes the PDF of every sheet** (the cover, the credits, every part, the full score) **and
 * saves it** where the producer chooses. Never rejects. */
export function exportSheetsPdf(): Promise<PdfOutcome> {
  return oneAtATime('pdf', async (): Promise<PdfOutcome> => {
    try {
      // ⚠ Said before any page is made: a window with no engine has nowhere to save it.
      if (!hasBackend()) throw new Error('this window has no engine to save with');
      const { makeSheetsPdf } = await import('./make');
      const bytes = await makeSheetsPdf(progress);
      if (bytes === null) {
        alert('pdf.nothing');
        return 'cancelled';
      }
      if (bytes.length > MAX_PDF_BYTES) {
        alert('pdf.tooBig', {
          size: Math.ceil(bytes.length / MB),
          most: MAX_PDF_BYTES / MB,
        });
        return 'cancelled';
      }
      const path = await save(bytes);
      if (path === null) return 'cancelled';
      usePdfJob.setState({ said: { tone: 'status', message: i18n.t('pdf.saved', { path }) } });
      return 'saved';
    } catch (error) {
      alert('pdf.failed', { reason: reasonOf(error) });
      return 'cancelled';
    }
  });
}

/** ⛔ **Prints the sheets**: the same pages as the PDF, through the window's own print. Never
 * rejects. */
export function printSheets(): Promise<void> {
  return oneAtATime('print', async (): Promise<void> => {
    try {
      const { makePrint } = await import('./make');
      if ((await makePrint()) === 'nothing') alert('pdf.nothing');
    } catch (error) {
      alert('pdf.printFailed', { reason: reasonOf(error) });
    }
  });
}
