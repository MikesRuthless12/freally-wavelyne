/**
 * ⛔ **The cover and the credits, drawn** (TASK-396) — Freally Handscore's own cover tests
 * (`src/pdf/song.test.ts` at `7949472`), and Wavelyne's: a sentence with no spaces wraps, a
 * right-to-left page is set from the right.
 */

import { describe, expect, it } from 'vitest';

import { drawCover, PRINT_H, PRINT_W, wrap, type CoverSection } from './cover';

/** What a cover page had written on it: each text, where, and how it was aligned. */
type Written = { text: string; x: number; y: number; align: string }[];

/** A context that writes nothing but keeps what was written, 15 px a character. */
function page(written: Written[]): () => CanvasRenderingContext2D {
  return () => {
    const texts: Written = [];
    written.push(texts);
    const ctx = {
      fillStyle: '',
      font: '',
      textBaseline: '',
      textAlign: 'left',
      direction: '',
      fillRect: () => {},
      fillText: (text: string, x: number, y: number) =>
        texts.push({ text, x, y, align: ctx.textAlign }),
      measureText: (text: string) => ({ width: [...text].length * 15 }),
    };
    return ctx as unknown as CanvasRenderingContext2D;
  };
}

const FOOT = 'Made 15/10/2026';

describe('the PDF cover (Handscore’s)', () => {
  it('runs on to more pages, nothing past the foot, every row the producer filled in on one', () => {
    const names = (who: string) => Array.from({ length: 32 }, (_, i) => `${who} ${i + 1}`);
    const samples = Array.from({ length: 32 }, (_, i): [string, string] => [
      i === 0 ? 'Samples' : '',
      `sample-${i + 1}.wav — A Sample Company — Royalty-free licence number ${i + 1}`,
    ]);
    const sections: CoverSection[] = [
      { heading: 'Song', rows: [['Tempo', '120 BPM']] },
      {
        heading: 'Credits',
        rows: [
          ['Writers', names('Writer').join(', ')],
          ['Vocalists', names('Vocalist').join(', ')],
          ['Producers', names('Producer').join(', ')],
          ...samples,
          ['Label', 'A Record Label'],
        ],
      },
    ];
    const written: Written[] = [];
    const pages = drawCover(page(written), { title: 'T', origin: 'O', made: FOOT }, sections, 'f');
    expect(pages.length).toBeGreaterThan(1);
    expect(written.length).toBe(pages.length);
    for (const texts of written) {
      for (const { text, y } of texts) {
        if (text !== FOOT) expect(y, text).toBeLessThan(PRINT_H - 160);
      }
    }
    const all = written.flat().map((w) => w.text);
    for (const [, value] of samples) expect(all).toContain(value);
    for (const who of ['Writer 32', 'Vocalist 32', 'Producer 32'])
      expect(all.some((text) => text.includes(who))).toBe(true);
    expect(all).toContain('A Record Label');
  });

  it('is one page when it fits', () => {
    const written: Written[] = [];
    const pages = drawCover(
      page(written),
      { title: 'T', origin: 'O', made: FOOT },
      [{ heading: 'Song', rows: [['Tempo', '120 BPM']] }],
      'f',
    );
    expect(pages.length).toBe(1);
  });
});

describe('the PDF cover (Wavelyne’s)', () => {
  it('⚠ wraps a sentence with no spaces between its characters, never off the page', () => {
    const width = (text: string) => [...text].length * 15;
    const sentence =
      'このプロジェクトの履歴から読み取り名前は各プロデューサーが自分で付けたもので誰も確認していません'.repeat(
        3,
      );
    const lines = wrap(sentence, 300, width);
    expect(lines.length).toBeGreaterThan(1);
    for (const line of lines) expect(width(line)).toBeLessThanOrEqual(300);
    expect(lines.join('')).toBe(sentence);
    // Words still break between words, never inside one that fits.
    expect(wrap('alpha beta gamma delta', 170, width)).toEqual(['alpha beta', 'gamma delta']);
  });

  it('sets a right-to-left page from the right: the label at the margin, the value inside it', () => {
    const written: Written[] = [];
    drawCover(
      page(written),
      { title: 'عنوان', origin: '', made: FOOT },
      [{ heading: 'الأغنية', rows: [['الإيقاع', '120 BPM']] }],
      'f',
      true,
    );
    const texts = written[0]!;
    const at = (text: string) => texts.find((w) => w.text === text)!;
    expect(at('عنوان')).toMatchObject({ x: PRINT_W - 140, align: 'right' });
    expect(at('الإيقاع')).toMatchObject({ x: PRINT_W - 140, align: 'right' });
    expect(at('120 BPM').x).toBe(PRINT_W - 140 - 360);
  });

  it('a head with no second line, and a section with no heading, draw neither', () => {
    const written: Written[] = [];
    drawCover(
      page(written),
      { title: 'T', origin: '', made: FOOT },
      [{ heading: '', rows: [['', 'A closing sentence.']] }],
      'f',
    );
    expect(written[0]!.map((w) => w.text)).toEqual([FOOT, 'T', 'A closing sentence.']);
  });
});
