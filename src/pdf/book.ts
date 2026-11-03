/**
 * ⛔⛔ **THE SHEETS AS ONE BOOK: THE COVER, THE CREDITS, EVERY TRACK'S SHEET, THE FULL SCORE** —
 * Phase M4, TASK-396 (PRD FR-110). What the PDF and the print are both made from, so the paper
 * and the file hold the same pages in the same order:
 *
 * 1. **the cover** — the project's name, its key, tempo, time signature, bars, its notes and each
 *    track's (`facts.ts`);
 * 2. **the credits** — from the Ledger, where it knows them (`credits.ts`);
 * 3. **every track's sheet** — ⛔ every MIDI track that holds a note, in the arrangement's order,
 *    no cap (the owner, 2026-11-02, TASK-390) — each as the Sheets panel shows it
 *    (`trackInput`);
 * 4. **the full score** — all of them (`scoreInput`).
 *
 * Built only on what `src/sheets/API.md` documents: `useSheetsData`'s song and tracks, the
 * engraver through `loadSheets()` (here as its module, handed in), `trackInput` / `scoreInput`,
 * `engraveSvg` for each page's `<svg>`. Printed in toner on white ([`PRINT_LOOK`]), never the
 * screen's warm paper and green highlight.
 *
 * ⚠ The engraving is page work and takes its time on a big project: the book yields between
 * sheets, so the window keeps drawing (the busy line, a cancel of the dialog behind it).
 */

import type { TFunction } from 'i18next';

import type { SheetsData } from '../sheets/data';
import type { SheetsModule } from '../sheets/open';
import type { TrackOf } from '../sheets/track';
import { drawCover, PRINT_INK, PRINT_PAPER } from './cover';
import { creditsSection, type LedgerCredits } from './credits';
import { coverSections, factsOf, keyName, type CountedTrack } from './facts';
import { PRODUCER, writePdf, type PdfInfo, type PdfPage } from './pdf';
import type { Press } from './press';

/** ⛔ The printed sheet's look: toner on white, the lit note never lit. */
export const PRINT_LOOK = { paper: PRINT_PAPER, ink: PRINT_INK };

/** One sheet of the book: its name and its engraved pages (each page's `<svg>`). */
export interface BookSheet {
  name: string;
  pages: string[];
}

/** ⛔ **The book**: its pages in order, and what the file says about itself. */
export interface SheetsBook {
  title: string;
  /** The cover's pages, drawn. */
  cover: CanvasRenderingContext2D[];
  /** The credits' pages, drawn. */
  credits: CanvasRenderingContext2D[];
  /** Every track's sheet in the arrangement's order, then the full score. */
  sheets: BookSheet[];
  info: PdfInfo;
}

/** What a book is made from. */
export interface BookInput {
  /** `useSheetsData`'s state: the song's maps and every MIDI track that holds a note. */
  data: SheetsData;
  /** The engraver (`loadSheets()`). */
  sheets: SheetsModule;
  /** The Ledger's credits; `null` when the history could not be read. */
  credits: LedgerCredits | null;
  t: TFunction;
  /** The producer's language (`i18n.language`): numbers and the date as it writes them. */
  language: string;
  /** Whether that language reads right to left. */
  rtl: boolean;
  /** The font the cover is set in. */
  font: string;
  /** A blank page to draw the cover and the credits on. */
  blank: () => CanvasRenderingContext2D;
  now?: Date;
  /**
   * Told each sheet the moment it is engraved, before the next is begun: the PDF presses its
   * pages meanwhile ([`pressing`]).
   */
  onSheet?: (sheet: BookSheet) => void;
}

/** Lets the window draw between two long pieces of work. */
const pause = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

/** The book's pages, counted. */
export const pagesOf = (book: SheetsBook) =>
  book.cover.length +
  book.credits.length +
  book.sheets.reduce((sum, sheet) => sum + sheet.pages.length, 0);

/**
 * ⛔ **The book, or `null` when there is nothing to print**: no song read yet, or no MIDI track
 * holding a note.
 */
export async function bookOf(input: BookInput): Promise<SheetsBook | null> {
  const { data, sheets, t, language } = input;
  const maps = data.song?.maps;
  if (!maps) return null;
  const tracks: TrackOf[] = sheets.withNotes(
    data.tracks.flatMap((track) =>
      track.sheet ? [{ trackId: track.trackId, sheet: track.sheet }] : [],
    ),
  );
  if (tracks.length === 0) return null;

  const words = sheets.sheetWords(t);
  const book: BookSheet[] = [];
  const engraved = (sheet: BookSheet) => {
    book.push(sheet);
    input.onSheet?.(sheet);
  };
  for (const track of tracks) {
    engraved({
      name: track.sheet.name,
      pages: sheets.engraveSvg(sheets.trackInput(track, maps, words, PRINT_LOOK)).pages,
    });
    await pause();
  }
  const scoreIn = sheets.scoreInput(tracks, maps, words, PRINT_LOOK);
  engraved({ name: words.score, pages: sheets.engraveSvg(scoreIn).pages });

  // ⛔ What the cover counts: every track the sheets hold, in the same order — one past the
  // bound said, never dropped.
  const counted: CountedTrack[] = data.tracks.flatMap((track): CountedTrack[] =>
    track.sheet && track.sheet.notes.length > 0
      ? [{ name: track.sheet.name, notes: track.sheet.notes.length }]
      : track.tooMany
        ? [{ tooMany: track.tooMany }]
        : [],
  );
  const facts = factsOf(maps, counted, scoreIn.music?.time.bars ?? []);
  const numbers = new Intl.NumberFormat(language);
  const count = (n: number) => numbers.format(n);
  const title = maps.title.trim() || t('score:sheets.untitledSong');
  const made = t('score:pdf.made', {
    date: (input.now ?? new Date()).toLocaleDateString(language),
  });

  const cover = drawCover(
    input.blank,
    { title, origin: t('score:pdf.holds', { sheets: book.map((s) => s.name).join(', ') }), made },
    coverSections(facts, t, count),
    input.font,
    input.rtl,
  );
  const credits = drawCover(
    input.blank,
    { title, origin: '', made },
    creditsSection(input.credits, t, count),
    input.font,
    input.rtl,
  );

  const key = facts.keys[0]?.value;
  const metre = facts.metres[0]?.value;
  return {
    title,
    cover,
    credits,
    sheets: book,
    info: {
      Title: title,
      ...(input.credits && input.credits.writers.length > 0
        ? { Author: input.credits.writers.join(', ') }
        : {}),
      Subject: [
        key ? keyName(t, key) : '',
        facts.tempos[0] ? `${count(facts.tempos[0].value)} BPM` : '',
        metre ? `${metre[0]}/${metre[1]}` : '',
      ]
        .filter(Boolean)
        .join(' · '),
      ...(input.credits && input.credits.producers.length > 0
        ? { Keywords: `${t('score:pdf.producers')}: ${input.credits.producers.join(', ')}` }
        : {}),
      Creator: PRODUCER,
    },
  };
}

/**
 * ⛔ **How many pages are in the press at once.** A page's picture is decoded and encoded off the
 * page's thread; with a few in at once, one's decode and encode overlap the next one's setting.
 * ⚠ Each is a print-sized canvas (≈15 MB): a few, never the book.
 */
export const PRESS_AT_ONCE = 3;

/** At most `most` jobs running at once, each begun in the order asked. */
function inTurn(most: number): <T>(job: () => Promise<T>) => Promise<T> {
  let running = 0;
  const waiting: (() => void)[] = [];
  return async <T>(job: () => Promise<T>): Promise<T> => {
    // ⚠ A free place is taken at once; a full press hands a leaving job's place straight to the
    // next in line, so nothing asked for meanwhile slips in past the limit.
    if (running < most) running += 1;
    else await new Promise<void>((go) => waiting.push(go));
    try {
      return await job();
    } finally {
      const next = waiting.shift();
      if (next) next();
      else running -= 1;
    }
  };
}

/**
 * ⛔ **A PDF being pressed while its book is made** (EFF#7): each sheet's pages go into the press
 * the moment the sheet is engraved ([`BookInput.onSheet`]) — their decodes and encodes running
 * while the next sheet engraves — at most [`PRESS_AT_ONCE`] at a time, begun in order, each slotted
 * where it belongs.
 */
export interface Pressing {
  /** A sheet engraved: its pages into the press now. */
  readonly sheet: (sheet: BookSheet) => void;
  /**
   * The book made: the cover and the credits pressed, every page awaited — the cover, the
   * credits, every sheet's pages, in that order — and the PDF written. Told page by page to
   * `onPage` (done, of how many) once how many is known.
   */
  readonly finish: (
    book: SheetsBook,
    onPage?: (done: number, total: number) => void,
    made?: Date,
  ) => Promise<Uint8Array>;
}

/** ⛔ **A press run** ([`Pressing`]) through `press`. */
export function pressing(press: Press): Pressing {
  const turn = inTurn(PRESS_AT_ONCE);
  const sheets: Promise<PdfPage>[] = [];
  let done = 0;
  /** Says the pages pressed so far: nothing until the book, and so how many, is known. */
  let tell = () => {};
  const pressed = (job: () => Promise<PdfPage>): Promise<PdfPage> => {
    const page = turn(job).then((made) => {
      done += 1;
      tell();
      return made;
    });
    // ⛔ Awaited by `finish`, and said there: a page failing while the book is still being made
    // is not left an unhandled rejection meanwhile.
    page.catch(() => undefined);
    return page;
  };
  return {
    sheet: (sheet) => {
      for (const svg of sheet.pages) sheets.push(pressed(() => press.engraved(svg)));
    },
    finish: async (book, onPage = () => {}, made = new Date()) => {
      const drawn = [...book.cover, ...book.credits].map((page) =>
        pressed(() => press.picture(page)),
      );
      const total = pagesOf(book);
      let said = 0;
      tell = () => {
        while (said < done) onPage(++said, total);
      };
      tell();
      return writePdf(await Promise.all([...drawn, ...sheets]), book.info, made);
    },
  };
}

/**
 * ⛔ **A book made already, as a PDF's bytes** ([`pressing`] over its every sheet): the cover, the
 * credits, every sheet's pages, in order — told page by page to `onPage` (done, of how many).
 */
export function pdfOf(
  book: SheetsBook,
  press: Press,
  onPage?: (done: number, total: number) => void,
  made?: Date,
): Promise<Uint8Array> {
  const run = pressing(press);
  for (const sheet of book.sheets) run.sheet(sheet);
  return run.finish(book, onPage, made);
}
