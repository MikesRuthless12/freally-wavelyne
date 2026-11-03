/**
 * ⛔ **The PDF writer** (TASK-396) — Freally Handscore's own tests, as they were, and the PDF read
 * back by a structural reader (`test/read.ts`) that checks the parts against each other.
 */

import { describe, expect, it } from 'vitest';

import { A4, pdfText, PRODUCER, writePdf } from './pdf';
import { readPdf } from './test/read';

const latin1 = (bytes: Uint8Array) => Array.from(bytes, (b) => String.fromCharCode(b)).join('');

describe('the PDF writer (Handscore’s)', () => {
  const jpeg = new Uint8Array([0xff, 0xd8, 0xff, 0xe0, 1, 2, 3, 0xff, 0xd9]);
  const doc = writePdf(
    [
      { jpeg, width: 3, height: 4 },
      { jpeg, width: 5, height: 6 },
    ],
    { Title: 'Trap', Author: 'A. Writer, Ö. Sänger', Keywords: 'Label: 自主' },
    new Date('2026-10-15T01:02:03Z'),
  );
  const text = latin1(doc);

  it('is a PDF with its pages, each a picture on A4', () => {
    expect(text.startsWith('%PDF-1.4\n')).toBe(true);
    expect(text.trimEnd().endsWith('%%EOF')).toBe(true);
    expect(text).toContain('/Type /Pages /Count 2 /Kids [4 0 R 7 0 R]');
    expect(text).toContain('/Width 3 /Height 4');
    expect(text).toContain('/Width 5 /Height 6');
    expect(text.match(/\/MediaBox \[0 0 595\.28 841\.89\]/g)).toHaveLength(2);
    expect(text).toContain('/Filter /DCTDecode /Length 9');
  });

  it('finds every object where its cross-reference table says', () => {
    const startxref = Number(/startxref\n(\d+)\n%%EOF/.exec(text)![1]);
    expect(text.slice(startxref, startxref + 4)).toBe('xref');
    const rows = text.slice(startxref).split('\n').slice(3, 12);
    expect(rows).toHaveLength(9);
    rows.forEach((row, i) => {
      const offset = Number(row.slice(0, 10));
      expect(text.slice(offset, offset + `${i + 1} 0 obj`.length)).toBe(`${i + 1} 0 obj`);
    });
  });

  it('carries its information in any script', () => {
    expect(text).toContain(`/Title ${pdfText('Trap')}`);
    expect(text).toContain(`/Author ${pdfText('A. Writer, Ö. Sänger')}`);
    expect(text).toContain(`/Keywords ${pdfText('Label: 自主')}`);
    expect(pdfText('自')).toBe('<FEFF81EA>');
    expect(text).toContain('/CreationDate (D:20261015010203Z)');
  });

  it('⛔ signs itself as Wavelyne, never as Handscore', () => {
    expect(text).toContain(`/Producer ${pdfText('Freally Wavelyne')}`);
    expect(PRODUCER).toBe('Freally Wavelyne');
    expect(readPdf(doc).info.Producer).toBe('Freally Wavelyne');
  });
});

describe('⛔⛔ the PDF parses with every page (the structural reader)', () => {
  /** A JPEG's frame: its start and end markers around `n` bytes. */
  const picture = (n: number, fill: number) =>
    new Uint8Array([0xff, 0xd8, ...Array.from({ length: n }, () => fill), 0xff, 0xd9]);

  it('reads back every page: its A4 box, its picture whole, its size', () => {
    const pages = Array.from({ length: 7 }, (_, i) => ({
      // ⚠ Bytes a careless reader would trip on inside a picture: `endobj`, `stream`, newlines.
      jpeg: new Uint8Array([
        ...picture(i * 40 + 3, i).slice(0, -2),
        ...new TextEncoder().encode('\nendobj\nstream\n%%EOF\n'),
        0xff,
        0xd9,
      ]),
      width: 1654,
      height: 2339 - i,
    }));
    const read = readPdf(writePdf(pages, { Title: 'Night Drive' }));
    expect(read.version).toBe('1.4');
    expect(read.pages).toHaveLength(7);
    read.pages.forEach((page, i) => {
      expect(page.mediaBox).toEqual([0, 0, A4.width, A4.height]);
      expect([page.width, page.height]).toEqual([1654, 2339 - i]);
      expect(page.jpeg).toEqual(pages[i]!.jpeg);
    });
    // 1 + 1 + 1 + three a page, and the free head.
    expect(read.objects.size).toBe(3 + 7 * 3);
    expect(read.info.Title).toBe('Night Drive');
  });

  it('reads a PDF of no pages as one with none, never as a broken file', () => {
    expect(readPdf(writePdf([], {})).pages).toEqual([]);
  });

  it('fails on a file cut short, an offset moved, a stream one byte off (anti-vacuity)', () => {
    const whole = writePdf([{ jpeg: picture(12, 1), width: 2, height: 2 }], { Title: 'x' });
    const text = latin1(whole);
    /** Text back to bytes, one byte a character (never UTF-8: the file holds binary). */
    const bytes = (edited: string) => Uint8Array.from(edited, (c) => c.charCodeAt(0));
    expect(readPdf(bytes(text)).pages).toHaveLength(1);
    expect(() => readPdf(whole.slice(0, -10))).toThrow(/startxref/);
    // Object 2's row moved one byte on: it no longer lands on its object.
    const xref = Number(/startxref\n(\d+)\n%%EOF/.exec(text)![1]);
    const row = xref + 'xref\n0 7\n'.length + 2 * 20;
    const moved = String(Number(text.slice(row, row + 10)) + 1).padStart(10, '0');
    expect(() => readPdf(bytes(text.slice(0, row) + moved + text.slice(row + 10)))).toThrow(
      /row 2 points at/,
    );
    // A stream's length one short.
    expect(() => readPdf(bytes(text.replace('/Length 16 >>', '/Length 15 >>')))).toThrow(
      /stream is not 15 bytes/,
    );
    // A page count that lies.
    expect(() => readPdf(bytes(text.replace('/Count 1', '/Count 2')))).toThrow(/\/Count/);
  });
});
