/**
 * ⛔⛔ **THE SHEETS' PDF, MADE AND READ BACK** (TASK-396, PRD FR-110: *the PDF parses with every
 * page*).
 *
 * A 4-track, 32-bar project — keys, a bass, a chord pad and a kit, a tempo change and two
 * sections, and a fifth track past the sheets' bound — made into the book (`book.ts`) on the real
 * engraver (`src/sheets/engraver.ts`, VexFlow in jsdom), pressed by a press that records
 * (jsdom has no canvas and no JPEG), written by the real writer, and **read back by the
 * structural reader** (`test/read.ts`):
 *
 * - ⛔ **every page**: the count is the cover's pages + the credits' + every track's sheet's +
 *   the full score's — each sheet engraved again here, through the API, to count its pages — in
 *   that order, each an A4 page holding its picture whole;
 * - **the cover's facts**: the name, the key, the tempo and its change, the time signature, the
 *   bars, the notes and each track's, the track left out said;
 * - ⛔ **the credits only from what the Ledger knows**: its writers and producers, the unnamed
 *   counted — and no vocalists, samples or label, which the log cannot know;
 * - the file's own information; nothing to print is `null`;
 * - ⚠ **a budget** (measured below).
 *
 * ⚠ Watched failing first: with `pdfOf` leaving the credits' pages out, *every page* went red
 * (one page short, the order off); with `creditsSection` printing a Vocalists row from nothing,
 * *the credits* went red.
 */

import { describe, expect, it } from 'vitest';

import i18n from '../i18n';
import type { PlayedNote } from '../bindings/score';
import type { SongMaps, TrackSheet } from '../score/lib/bridge-types';
import type { SheetsData } from '../sheets/data';
import * as engraver from '../sheets/engraver';
import type { SheetsModule } from '../sheets/open';
import {
  bookOf,
  pagesOf,
  pdfOf,
  pressing,
  PRESS_AT_ONCE,
  PRINT_LOOK,
  type BookInput,
  type SheetsBook,
} from './book';
import { PRINT_H, PRINT_W } from './cover';
import type { LedgerCredits } from './credits';
import { A4 } from './pdf';
import type { Press } from './press';
import { readPdf } from './test/read';

const sheets: SheetsModule = engraver;
const t = i18n.t.bind(i18n);
const BAR = 3840;
const BARS = 32;

/** Notes from `[startTick, lenTicks, pitch]`. */
function played(list: [number, number, number][]): PlayedNote[] {
  return list.map(([startTick, lenTicks, pitch], id) => ({
    id,
    startTick,
    lenTicks,
    pitch,
    vel: 90,
    slideTo: null,
    slideMs: null,
  }));
}

const each = <T>(n: number, make: (i: number) => T[]): T[] =>
  Array.from({ length: n }, (_, i) => make(i)).flat();

const sheet = (
  name: string,
  family: TrackSheet['family'],
  notes: PlayedNote[],
  plays: TrackSheet['plays'],
): TrackSheet => ({
  name,
  family,
  plays,
  strings: family === 'bass' ? 4 : 0,
  notes,
  fretted: null,
  frets: [],
  strokes: [],
  kit: null,
  symbols: [],
  lyrics: null,
});

const SCALE = [62, 64, 66, 67, 69, 71, 73, 74];
const TRACKS: TrackSheet[] = [
  sheet(
    'Piano',
    'keys',
    played(
      each(BARS, (bar) =>
        each(4, (beat) => [[bar * BAR + beat * 960, 960, SCALE[(bar + beat) % 8]!]]),
      ),
    ),
    'melody',
  ),
  sheet(
    'Bass',
    'bass',
    played(
      each(BARS, (bar) => [
        [bar * BAR, 1920, 38],
        [bar * BAR + 1920, 1920, 45],
      ]),
    ),
    'bass',
  ),
  sheet(
    'Strings',
    'keys',
    played(
      each(BARS, (bar) => [62, 66, 69].map((p): [number, number, number] => [bar * BAR, BAR, p])),
    ),
    'chords',
  ),
  sheet(
    'Drums',
    'drums',
    played(
      each(BARS, (bar) => [
        ...each(8, (i): [number, number, number][] => [[bar * BAR + i * 480, 480, 42]]),
        [bar * BAR, 960, 36],
        [bar * BAR + 960, 960, 38],
        [bar * BAR + 1920, 960, 36],
        [bar * BAR + 2880, 960, 38],
      ]),
    ),
    null,
  ),
];

const MAPS: SongMaps = {
  ppq: 960,
  title: 'Night Drive',
  tempos: [
    { tick: 0, bpm: 120, curve: 'instant' },
    { tick: 16 * BAR, bpm: 96, curve: 'instant' },
    // ⚠ After the music: changes nothing printed.
    { tick: 40 * BAR, bpm: 60, curve: 'instant' },
  ],
  metres: [{ tick: 0, numerator: 4, denominator: 4 }],
  keys: [{ tick: 0, root: 2, scale: 'major' }],
  markers: [
    { tick: 0, name: 'Verse', color: 0 },
    { tick: 16 * BAR, name: 'Chorus', color: 1 },
  ],
};

const DATA: SheetsData = {
  song: { revision: 'r1', maps: MAPS },
  tracks: [
    ...TRACKS.slice(0, 2).map((s, i) => ({
      trackId: `t${i}`,
      revision: 'a',
      sheet: s,
      tooMany: null,
    })),
    // ⛔ Past the bound: no sheet, and the cover says so.
    { trackId: 'big', revision: 'a', sheet: null, tooMany: { notes: 5000, most: 4096 } },
    ...TRACKS.slice(2).map((s, i) => ({
      trackId: `t${i + 2}`,
      revision: 'a',
      sheet: s,
      tooMany: null,
    })),
  ],
};

const CREDITS: LedgerCredits = { writers: ['Ana Ruiz', 'Bo'], producers: ['Ana Ruiz'], unnamed: 1 };

/** A page context that draws nothing and keeps what was written on it, 15 px a character. */
function recorder(
  written: Map<CanvasRenderingContext2D, string[]>,
): () => CanvasRenderingContext2D {
  return () => {
    const texts: string[] = [];
    const ctx = {
      canvas: {},
      fillStyle: '',
      font: '',
      textBaseline: '',
      textAlign: '',
      direction: '',
      fillRect: () => {},
      fillText: (text: string) => texts.push(text),
      measureText: (text: string) => ({ width: text.length * 15 }),
    } as unknown as CanvasRenderingContext2D;
    written.set(ctx, texts);
    return ctx;
  };
}

/** A JPEG's frame around `label`, so a page read back says what it was. */
const jpegOf = (label: string) =>
  new Uint8Array([0xff, 0xd8, ...new TextEncoder().encode(label), 0xff, 0xd9]);
const labelOf = (jpeg: Uint8Array) => new TextDecoder().decode(jpeg.subarray(2, -2));

/**
 * A press that records: each drawn page by its label (`book` read when it is pressed — the book is
 * made by then), each engraved page's `<svg>`.
 */
function recordingPress(book: () => SheetsBook): Press & { svgs: string[] } {
  const svgs: string[] = [];
  const label = (ctx: CanvasRenderingContext2D) => {
    const cover = book().cover.indexOf(ctx);
    return cover >= 0 ? `cover ${cover}` : `credits ${book().credits.indexOf(ctx)}`;
  };
  return {
    svgs,
    blank: () => {
      throw new Error('the book draws its pages before the press');
    },
    picture: (page) =>
      Promise.resolve({ jpeg: jpegOf(label(page)), width: PRINT_W, height: PRINT_H }),
    engraved: (svg) => {
      svgs.push(svg);
      return Promise.resolve({
        jpeg: jpegOf(`sheet ${svgs.length - 1}`),
        width: PRINT_W,
        height: PRINT_H,
      });
    },
  };
}

function input(
  overrides: Partial<BookInput> = {},
): BookInput & { written: Map<CanvasRenderingContext2D, string[]> } {
  const written = new Map<CanvasRenderingContext2D, string[]>();
  return {
    data: DATA,
    sheets,
    credits: CREDITS,
    t,
    language: 'en',
    rtl: false,
    font: 'sans-serif',
    blank: recorder(written),
    now: new Date('2026-11-02T12:00:00Z'),
    written,
    ...overrides,
  };
}

describe('⛔⛔ the sheets’ PDF parses with every page', () => {
  // ⚠ It engraves and presses every sheet: well under a second alone, past vitest's 5 s default
  // beside a probe or a peer's build (676's runs, 2026-11-23). Its speed is the budget test's.
  it(
    'holds the cover, the credits, every track’s sheet and the full score — in that order',
    {
      timeout: 30_000,
    },
    async () => {
      // ⛔ As the app makes it: each sheet pressed while the next is engraved (`make.ts`).
      const made: SheetsBook[] = [];
      const press = recordingPress(() => made[0]!);
      const run = pressing(press);
      const book = (await bookOf(input({ onSheet: run.sheet })))!;
      made.push(book);
      const read = readPdf(await run.finish(book));

      // ⛔ Counted independently: each sheet engraved again, through the sheets' API.
      const words = sheets.sheetWords(t);
      const tracks = TRACKS.map((s, i) => ({ trackId: `t${i}`, sheet: s }));
      const trackPages = tracks.map(
        (track) =>
          sheets.engraveSvg(sheets.trackInput(track, MAPS, words, PRINT_LOOK)).pages.length,
      );
      const scorePages = sheets.engraveSvg(sheets.scoreInput(tracks, MAPS, words, PRINT_LOOK)).pages
        .length;
      const sheetPages = trackPages.reduce((a, b) => a + b, 0) + scorePages;
      expect(book.cover.length).toBeGreaterThanOrEqual(1);
      expect(book.credits.length).toBe(1);
      expect(trackPages.every((n) => n >= 1)).toBe(true);
      expect(read.pages).toHaveLength(book.cover.length + book.credits.length + sheetPages);
      expect(pagesOf(book)).toBe(read.pages.length);

      // Every page A4, its picture whole and its size the print's.
      for (const page of read.pages) {
        expect(page.mediaBox).toEqual([0, 0, A4.width, A4.height]);
        expect([page.width, page.height]).toEqual([PRINT_W, PRINT_H]);
      }
      // ⛔ The order: the cover, the credits, then the sheets — each track's in the
      // arrangement's order, the full score last.
      const labels = read.pages.map((page) => labelOf(page.jpeg));
      expect(labels).toEqual([
        ...book.cover.map((_, i) => `cover ${i}`),
        'credits 0',
        ...Array.from({ length: sheetPages }, (_, i) => `sheet ${i}`),
      ]);
      expect(book.sheets.map((s) => s.name)).toEqual([
        'Piano',
        'Bass',
        'Strings',
        'Drums',
        'Full score',
      ]);
      expect(book.sheets.map((s) => s.pages.length)).toEqual([...trackPages, scorePages]);
      // Each sheet's pages are its own: its name is printed on them.
      let at = 0;
      for (const s of book.sheets) {
        for (const svg of press.svgs.slice(at, at + s.pages.length)) expect(svg).toContain(s.name);
        at += s.pages.length;
      }
    },
  );

  it('says on the cover what the song is: name, key, tempo, metre, bars, notes, each track', async () => {
    const made = input();
    const book = (await bookOf(made))!;
    const cover = book.cover.flatMap((ctx) => made.written.get(ctx)!);
    expect(cover).toContain('Night Drive');
    expect(cover).toContain(
      'A cover page, then these sheets: Piano, Bass, Strings, Drums, Full score.',
    );
    const row = (label: string) => cover[cover.indexOf(label) + 1];
    expect(row('Key and scale')).toBe('D Major');
    // ⛔ The change at bar 17 said; the one after the music left out.
    expect(row('Tempo')).toBe('120 BPM; 96 BPM from bar 17');
    expect(row('Time signature')).toBe('4/4');
    expect(row('Bars')).toBe('32');
    const counts = TRACKS.map((s) => s.notes.length);
    expect(row('Notes')).toBe(counts.reduce((a, b) => a + b, 0).toLocaleString('en'));
    TRACKS.forEach((s, i) => expect(row(s.name)).toBe(counts[i]!.toLocaleString('en')));
    expect(cover).toContain(
      'A track left out: more notes than a sheet holds (5,000; at most 4,096)',
    );
    expect(cover).toContain('Made with Freally Wavelyne · 11/2/2026');
  });

  it('⛔ credits only what the Ledger knows: writers, producers, the unnamed counted', async () => {
    const made = input();
    const book = (await bookOf(made))!;
    const credits = book.credits.flatMap((ctx) => made.written.get(ctx)!);
    const row = (label: string) => credits[credits.indexOf(label) + 1];
    expect(row('Writers')).toBe('Ana Ruiz, Bo');
    expect(row('Producers')).toBe('Ana Ruiz');
    expect(row('Not named')).toBe('1');
    // ⛔ What the log cannot know is left out, never invented.
    for (const never of ['Vocalists', 'Samples', 'Record label', 'Audio files', 'Instruments'])
      expect(credits).not.toContain(never);
    expect(credits.join(' ')).toContain('Writers wrote notes that are still in the song');
  });

  it('⛔ with nobody named, says why — and with the history unread, says that', async () => {
    const nobody = input({ credits: { writers: [], producers: [], unnamed: 2 } });
    const said = (await bookOf(nobody))!.credits.flatMap((ctx) => nobody.written.get(ctx)!);
    expect(said).not.toContain('Writers');
    expect(said.join(' ')).toContain('Nobody is named yet.');
    const unread = input({ credits: null });
    const why = (await bookOf(unread))!.credits.flatMap((ctx) => unread.written.get(ctx)!);
    expect(why.join(' ')).toContain('could not be read');
  });

  it('tells the file about itself, in any reader', async () => {
    const book = (await bookOf(input()))!;
    const read = readPdf(
      await pdfOf(
        book,
        recordingPress(() => book),
      ),
    );
    expect(read.info).toMatchObject({
      Title: 'Night Drive',
      Author: 'Ana Ruiz, Bo',
      Subject: 'D Major · 120 BPM · 4/4',
      Keywords: 'Producers: Ana Ruiz',
      Creator: 'Freally Wavelyne',
      Producer: 'Freally Wavelyne',
    });
  });

  it('is nothing with nothing to print: no song read, no track holding a note', async () => {
    expect(await bookOf(input({ data: { song: null, tracks: DATA.tracks } }))).toBeNull();
    expect(await bookOf(input({ data: { song: DATA.song, tracks: [] } }))).toBeNull();
    expect(
      await bookOf(input({ data: { song: DATA.song, tracks: [DATA.tracks[2]!] } })),
    ).toBeNull();
  });

  it('reports each page as it is pressed', async () => {
    const book = (await bookOf(input()))!;
    const told: [number, number][] = [];
    await pdfOf(
      book,
      recordingPress(() => book),
      (done, total) => told.push([done, total]),
    );
    const total = pagesOf(book);
    expect(told).toEqual(Array.from({ length: total }, (_, i) => [i + 1, total]));
  });
});

describe('⛔ the press runs beside the engraving, a few pages at a time (EFF#7)', () => {
  /** Lets every job waiting on a microtask or a timer move on. */
  const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

  it('presses a sheet’s pages while the next sheet is engraved', async () => {
    const events: string[] = [];
    const press = recordingPress(() => book);
    const engraved = press.engraved;
    press.engraved = (svg) => {
      events.push('pressed');
      return engraved(svg);
    };
    const run = pressing(press);
    const made = input({
      onSheet: (sheet) => {
        events.push(`engraved ${sheet.name}`);
        run.sheet(sheet);
      },
    });
    const book = (await bookOf(made))!;
    await run.finish(book);
    // ⛔ The first sheet's pages went into the press before the second sheet was engraved.
    expect(events.indexOf('pressed')).toBeGreaterThan(events.indexOf('engraved Piano'));
    expect(events.indexOf('pressed')).toBeLessThan(events.indexOf('engraved Bass'));
  });

  it(`holds at most ${PRESS_AT_ONCE} at once, begins them in order, and slots each where it belongs`, async () => {
    const svgs = Array.from({ length: 7 }, (_, i) => `<svg>page ${i}</svg>`);
    const book: SheetsBook = {
      title: 'Night Drive',
      cover: [],
      credits: [],
      sheets: [
        { name: 'Piano', pages: svgs.slice(0, 4) },
        { name: 'Full score', pages: svgs.slice(4) },
      ],
      info: {},
    };
    const begun: string[] = [];
    const waiting: (() => void)[] = [];
    let inPress = 0;
    let most = 0;
    const press: Press = {
      blank: () => {
        throw new Error('no blank page here');
      },
      picture: () => Promise.reject(new Error('no drawn page here')),
      engraved: (svg) => {
        begun.push(svg);
        most = Math.max(most, ++inPress);
        return new Promise((resolve) =>
          waiting.push(() => {
            inPress -= 1;
            resolve({ jpeg: jpegOf(svg), width: PRINT_W, height: PRINT_H });
          }),
        );
      },
    };
    const told: number[] = [];
    const pdf = pdfOf(book, press, (done) => told.push(done));
    // ⚠ Each batch finished last first: the pages still come out in the book's order.
    for (let finished = 0; finished < svgs.length;) {
      await settle();
      const batch = waiting.splice(0);
      expect(batch.length).toBeGreaterThan(0);
      for (const finish of batch.reverse()) finish();
      finished += batch.length;
    }
    const read = readPdf(await pdf);
    expect(most).toBe(PRESS_AT_ONCE);
    expect(begun).toEqual(svgs);
    expect(read.pages.map((page) => labelOf(page.jpeg))).toEqual(svgs);
    expect(told).toEqual([1, 2, 3, 4, 5, 6, 7]);
  });

  it('⛔ a page failing while the book is made is said by the PDF, never left unhandled', async () => {
    const press: Press = {
      blank: () => {
        throw new Error('no blank page here');
      },
      picture: () => Promise.reject(new Error('no drawn page here')),
      engraved: () => Promise.reject(new Error('a page could not be encoded as JPEG')),
    };
    const run = pressing(press);
    const sheet = { name: 'Piano', pages: ['<svg/>'] };
    run.sheet(sheet);
    // ⚠ Long enough for an unhandled rejection to be reported, were it one.
    await settle();
    const book: SheetsBook = { title: '', cover: [], credits: [], sheets: [sheet], info: {} };
    await expect(run.finish(book)).rejects.toThrow('could not be encoded');
  });
});

/**
 * ⛔ **The budget**: the 4-track, 32-bar project's book made and written — every sheet engraved
 * (VexFlow, in jsdom), the cover and the credits laid out, the PDF written and read back —
 * the fastest of three runs. Measured on the owner's machine (2026-11-02, jsdom): 228–285 ms
 * alone, 227 ms with the sheets' suite beside it, and **1,513 ms in `ci:local`'s whole vitest run
 * with a peer's CI sharing the machine** (M4's close: the first gate, 1.5 s, was set over the
 * sheets' suite alone and went red there). ⛔ **Under [`BOOK_MS`]** (3 s), set as `budget.test.ts`
 * sets its gates: over the slowest measured with the whole suite beside it. ⚠ The press's own
 * cost — each page drawn at 200 dpi and encoded as JPEG — has no canvas here; the release
 * window's app leg times it (`@export.pdf`).
 */
export const BOOK_MS = 3000;

describe('⛔ the PDF within its budget', () => {
  it(
    `makes a 4-track, 32-bar project's book and PDF under ${BOOK_MS} ms`,
    { timeout: 60_000 },
    async () => {
      let best = Infinity;
      for (let run = 0; run < 3; run++) {
        const started = performance.now();
        const book = (await bookOf(input()))!;
        readPdf(
          await pdfOf(
            book,
            recordingPress(() => book),
          ),
        );
        best = Math.min(best, performance.now() - started);
      }
      console.info(`[pdf budget] 4 tracks × 32 bars: ${best.toFixed(0)} ms`);
      expect(best).toBeLessThan(BOOK_MS);
    },
  );
});
