/**
 * ⛔⛔ **THE SEAM: `exportSheetsPdf` AND `printSheets`** (TASK-396) — what the Sheets panel's tray
 * and the File menu call.
 *
 * - the PDF's bytes go to `sheets_pdf_save` **as the raw body and nothing else** — no path, no
 *   name, no argument a path could ride in; the Rust side asks where (its own test,
 *   `crates/wavelyne-app/tests/the_sheets_pdf_is_saved.rs`);
 * - **cancel is not a failure**: the dialog closed with nothing chosen answers `'cancelled'` and
 *   says nothing;
 * - ⛔ **a refusal or a failure is said, never silent**, and the seam never rejects (the tray
 *   awaits it bare): nothing to print, too big, the save refused, the book failing;
 * - **a busy state while it builds**, page by page, and a second ask joins the first.
 *
 * ⚠ Watched failing first against the seam as it stood (doing nothing, always `'cancelled'`):
 * every case but *cancel* went red.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../i18n';

import { exportSheetsPdf, MAX_PDF_BYTES, printSheets } from './export';
import { usePdfJob } from './job';

const { invoke, makeSheetsPdf, makePrint } = vi.hoisted(() => ({
  invoke: vi.fn<(command: string, args?: unknown) => Promise<unknown>>(),
  makeSheetsPdf:
    vi.fn<(onPage: (done: number, total: number) => void) => Promise<Uint8Array | null>>(),
  makePrint: vi.fn<() => Promise<'printed' | 'nothing'>>(),
}));

vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('./make', () => ({ makeSheetsPdf, makePrint }));

const PDF = new TextEncoder().encode('%PDF-1.4\n…\n%%EOF\n');

beforeEach(() => {
  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  usePdfJob.setState({ busy: null, done: 0, total: 0, said: null });
  invoke.mockReset();
  makeSheetsPdf.mockReset();
  makePrint.mockReset();
});
afterEach(() => {
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
});

describe('⛔⛔ exportSheetsPdf', () => {
  it('saves the bytes as the raw body — nothing a path could ride in — and says where', async () => {
    makeSheetsPdf.mockResolvedValue(PDF);
    invoke.mockResolvedValue('C:\\Users\\me\\Night Drive.pdf');
    expect(await exportSheetsPdf()).toBe('saved');
    expect(invoke).toHaveBeenCalledTimes(1);
    const [command, body] = invoke.mock.calls[0]!;
    expect(command).toBe('sheets_pdf_save');
    // ⛔ The body is the PDF itself: a Uint8Array, not an object of arguments.
    expect(ArrayBuffer.isView(body)).toBe(true);
    expect(body).toBe(PDF);
    expect(usePdfJob.getState().said).toEqual({
      tone: 'status',
      message: expect.stringContaining('Night Drive.pdf') as string,
    });
    expect(usePdfJob.getState().busy).toBeNull();
  });

  it('a cancelled dialog is not a failure: cancelled, and nothing said', async () => {
    makeSheetsPdf.mockResolvedValue(PDF);
    invoke.mockResolvedValue(null);
    expect(await exportSheetsPdf()).toBe('cancelled');
    expect(usePdfJob.getState().said).toBeNull();
    expect(usePdfJob.getState().busy).toBeNull();
  });

  it('⛔ nothing to print is said, and no dialog opens', async () => {
    makeSheetsPdf.mockResolvedValue(null);
    expect(await exportSheetsPdf()).toBe('cancelled');
    expect(invoke).not.toHaveBeenCalled();
    expect(usePdfJob.getState().said).toEqual({
      tone: 'alert',
      message: expect.stringMatching(/no MIDI track/i) as string,
    });
  });

  it('⛔ a PDF past the bound is refused before it is sent, and said', async () => {
    const huge = new Uint8Array(4);
    Object.defineProperty(huge, 'length', { value: MAX_PDF_BYTES + 1 });
    makeSheetsPdf.mockResolvedValue(huge);
    expect(await exportSheetsPdf()).toBe('cancelled');
    expect(invoke).not.toHaveBeenCalled();
    expect(usePdfJob.getState().said?.tone).toBe('alert');
    expect(usePdfJob.getState().said?.message).toMatch(/257 MB/);
    // ⚠ The same bound as Rust's `sheetpdf::MAX_PDF_BYTES`.
    expect(MAX_PDF_BYTES).toBe(256 * 1024 * 1024);
  });

  it('⛔ the save refused is said with its reason, and never rejects', async () => {
    makeSheetsPdf.mockResolvedValue(PDF);
    invoke.mockRejectedValue('What arrived is not a whole PDF, so nothing was written.');
    await expect(exportSheetsPdf()).resolves.toBe('cancelled');
    expect(usePdfJob.getState().said).toEqual({
      tone: 'alert',
      message: expect.stringContaining('not a whole PDF') as string,
    });
  });

  it('⛔ the book failing is said, and never rejects', async () => {
    makeSheetsPdf.mockRejectedValue(new Error('a page could not be encoded as JPEG'));
    await expect(exportSheetsPdf()).resolves.toBe('cancelled');
    expect(invoke).not.toHaveBeenCalled();
    expect(usePdfJob.getState().said?.tone).toBe('alert');
    expect(usePdfJob.getState().said?.message).toContain('could not be encoded');
  });

  it('is busy while it builds, page by page, and a second ask joins the first', async () => {
    let finish!: (bytes: Uint8Array) => void;
    makeSheetsPdf.mockImplementation((onPage) => {
      onPage(3, 12);
      return new Promise((resolve) => (finish = resolve));
    });
    invoke.mockResolvedValue('C:\\x.pdf');
    const first = exportSheetsPdf();
    const second = exportSheetsPdf();
    await vi.waitFor(() => expect(makeSheetsPdf).toHaveBeenCalled());
    expect(usePdfJob.getState()).toMatchObject({ busy: 'pdf', done: 3, total: 12 });
    finish(PDF);
    expect(await first).toBe('saved');
    expect(await second).toBe('saved');
    expect(makeSheetsPdf).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(usePdfJob.getState().busy).toBeNull();
  });

  it('⛔ a window with no engine behind it says so rather than pretending', async () => {
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
    makeSheetsPdf.mockResolvedValue(PDF);
    expect(await exportSheetsPdf()).toBe('cancelled');
    expect(invoke).not.toHaveBeenCalled();
    // ⚠ Said before any page is made: nowhere to save it, so nothing is engraved for nothing.
    expect(makeSheetsPdf).not.toHaveBeenCalled();
    expect(usePdfJob.getState().said?.tone).toBe('alert');
  });
});

describe('⛔⛔ printSheets', () => {
  it('prints through the book, busy while it builds, nothing said when it printed', async () => {
    let finish!: (outcome: 'printed') => void;
    makePrint.mockImplementation(() => new Promise((resolve) => (finish = resolve)));
    const printing = printSheets();
    await vi.waitFor(() => expect(makePrint).toHaveBeenCalled());
    expect(usePdfJob.getState().busy).toBe('print');
    finish('printed');
    await printing;
    expect(usePdfJob.getState()).toMatchObject({ busy: null, said: null });
  });

  it('⛔ nothing to print is said', async () => {
    makePrint.mockResolvedValue('nothing');
    await printSheets();
    expect(usePdfJob.getState().said?.message).toMatch(/no MIDI track/i);
  });

  it('⛔ a failure is said, and never rejects', async () => {
    makePrint.mockRejectedValue(new Error('no canvas to draw a page on'));
    await expect(printSheets()).resolves.toBeUndefined();
    expect(usePdfJob.getState().said).toEqual({
      tone: 'alert',
      message: expect.stringContaining('no canvas') as string,
    });
  });

  it('one at a time: a PDF asked for while the print is made waits its turn, then runs', async () => {
    let finish!: (outcome: 'printed') => void;
    makePrint.mockImplementation(() => new Promise((resolve) => (finish = resolve)));
    makeSheetsPdf.mockResolvedValue(PDF);
    invoke.mockResolvedValue('C:\\x.pdf');
    const printing = printSheets();
    await vi.waitFor(() => expect(makePrint).toHaveBeenCalled());
    const exporting = exportSheetsPdf();
    await new Promise((resolve) => setTimeout(resolve, 10));
    // ⚠ Not started beside it: two books at once would be twice the engraving, and the busy
    // line could say only one of them.
    expect(makeSheetsPdf).not.toHaveBeenCalled();
    finish('printed');
    await printing;
    expect(await exporting).toBe('saved');
    expect(makeSheetsPdf).toHaveBeenCalledTimes(1);
  });

  /**
   * ⛔⛔ **398.2 T4 — Export → Print → Export made the whole PDF twice.** ▶ `running` held only
   * the newest job, so the print queued behind the first PDF hid it from the second Export, which
   * queued a second whole book. ⚠ Watched failing: the PDF was made twice, and saved twice.
   */
  it('⛔ Export → Print → Export: the second Export joins the first, each kind its own', async () => {
    let finish!: (bytes: Uint8Array) => void;
    // ⚠ Only the first PDF waits: a second one, if it were made, would be made at once.
    makeSheetsPdf
      .mockImplementationOnce(() => new Promise((resolve) => (finish = resolve)))
      .mockResolvedValue(PDF);
    makePrint.mockResolvedValue('printed');
    invoke.mockResolvedValue('C:\\x.pdf');
    const first = exportSheetsPdf();
    await vi.waitFor(() => expect(makeSheetsPdf).toHaveBeenCalled());
    const printing = printSheets();
    const second = exportSheetsPdf();
    // ⚠ And a second Print joins the queued one, not a third job behind it.
    const printingAgain = printSheets();
    finish(PDF);
    expect(await first).toBe('saved');
    expect(await second).toBe('saved');
    await printing;
    await printingAgain;
    expect(makeSheetsPdf, 'a second whole PDF was made').toHaveBeenCalledTimes(1);
    expect(invoke, 'the PDF was saved twice').toHaveBeenCalledTimes(1);
    expect(makePrint).toHaveBeenCalledTimes(1);
    expect(usePdfJob.getState().busy).toBeNull();
  });

  it('⚠ once a kind is over, asking it again makes it again', async () => {
    makeSheetsPdf.mockResolvedValue(PDF);
    makePrint.mockResolvedValue('printed');
    invoke.mockResolvedValue('C:\\x.pdf');
    expect(await exportSheetsPdf()).toBe('saved');
    await printSheets();
    expect(await exportSheetsPdf()).toBe('saved');
    expect(makeSheetsPdf).toHaveBeenCalledTimes(2);
  });
});
