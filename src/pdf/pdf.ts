/**
 * ⛔ **THE PDF WRITER: OUR OWN, NOTHING BORROWED** — Phase M4, TASK-396 (PRD FR-110). Freally
 * Handscore's (`src/pdf/pdf.ts` at `7949472`, its TASK-310), byte for byte but for the name it
 * signs the file with.
 *
 * Each page is one picture — the cover, the credits, then each sheet as the engraver set it, at
 * print resolution — on an A4 page; the song's facts and credits also travel in the document's
 * own information (title, author, subject, keywords), readable in any language.
 *
 * PDF 1.4: a catalogue, a page tree, a page per picture (JPEG, `DCTDecode`), and the
 * cross-reference table that finds them. ⚠ No library: a PDF of pictures is a few dozen lines,
 * and a library would be a dependency (charter rule 4) for what this file already does.
 */

/** A4, in points. */
export const A4 = { width: 595.28, height: 841.89 };

/** A page: its JPEG and the picture's size in pixels. */
export interface PdfPage {
  jpeg: Uint8Array;
  width: number;
  height: number;
}

/** The document's information: title, author, subject, keywords, creator. */
export type PdfInfo = Partial<
  Record<'Title' | 'Author' | 'Subject' | 'Keywords' | 'Creator', string>
>;

/** The name the file is signed with, as its producer. */
export const PRODUCER = 'Freally Wavelyne';

const ascii = (text: string) => new TextEncoder().encode(text);

/** A text string any reader shows in any script: UTF-16BE with its mark, as hex. */
export function pdfText(text: string): string {
  let hex = 'FEFF';
  for (let i = 0; i < text.length; i++) hex += text.charCodeAt(i).toString(16).padStart(4, '0');
  return `<${hex.toUpperCase()}>`;
}

/** A PDF date: `D:YYYYMMDDHHmmSSZ`. */
const pdfDate = (date: Date) => `(D:${date.toISOString().replace(/[-:T]/g, '').slice(0, 14)}Z)`;

/** The document, as bytes. */
export function writePdf(pages: PdfPage[], info: PdfInfo, made = new Date()): Uint8Array {
  const chunks: Uint8Array[] = [];
  const offsets: number[] = [];
  let length = 0;
  const push = (bytes: Uint8Array) => {
    chunks.push(bytes);
    length += bytes.length;
  };
  const object = (id: number, ...body: (string | Uint8Array)[]) => {
    offsets[id] = length;
    push(ascii(`${id} 0 obj\n`));
    for (const part of body) push(typeof part === 'string' ? ascii(part) : part);
    push(ascii('\nendobj\n'));
  };

  push(ascii('%PDF-1.4\n'));
  // Binary bytes in a comment: transfer programs treat the file as binary.
  push(new Uint8Array([0x25, 0xe2, 0xe3, 0xcf, 0xd3, 0x0a]));
  // 1 the catalogue, 2 the page tree, 3 the information, then 3 per page.
  const pageId = (i: number) => 4 + i * 3;
  object(1, '<< /Type /Catalog /Pages 2 0 R >>');
  object(
    2,
    `<< /Type /Pages /Count ${pages.length} /Kids [${pages.map((_, i) => `${pageId(i)} 0 R`).join(' ')}] >>`,
  );
  const fields = Object.entries(info)
    .filter(([, v]) => v)
    .map(([k, v]) => `/${k} ${pdfText(v)}`)
    .join(' ');
  object(3, `<< ${fields} /Producer ${pdfText(PRODUCER)} /CreationDate ${pdfDate(made)} >>`);
  pages.forEach((page, i) => {
    const id = pageId(i);
    const draw = `q ${A4.width} 0 0 ${A4.height} 0 0 cm /Im0 Do Q`;
    object(
      id,
      `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${A4.width} ${A4.height}] ` +
        `/Resources << /XObject << /Im0 ${id + 2} 0 R >> >> /Contents ${id + 1} 0 R >>`,
    );
    object(id + 1, `<< /Length ${draw.length} >>\nstream\n${draw}\nendstream`);
    object(
      id + 2,
      `<< /Type /XObject /Subtype /Image /Width ${page.width} /Height ${page.height} ` +
        `/ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length ${page.jpeg.length} >>\nstream\n`,
      page.jpeg,
      '\nendstream',
    );
  });

  const count = 4 + pages.length * 3;
  const xref = length;
  let table = `xref\n0 ${count}\n0000000000 65535 f \n`;
  for (let id = 1; id < count; id++) table += `${String(offsets[id]).padStart(10, '0')} 00000 n \n`;
  push(ascii(table));
  push(ascii(`trailer\n<< /Size ${count} /Root 1 0 R /Info 3 0 R >>\nstartxref\n${xref}\n%%EOF\n`));

  const out = new Uint8Array(length);
  let at = 0;
  for (const chunk of chunks) {
    out.set(chunk, at);
    at += chunk.length;
  }
  return out;
}
