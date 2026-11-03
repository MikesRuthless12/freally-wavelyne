/**
 * ⛔ **A PDF READ BACK, STRUCTURE FIRST** — Phase M4, TASK-396's test reader (*"the PDF parses
 * with every page"*).
 *
 * Not a renderer: the structure a reader leans on, each part checked against the others rather
 * than against the writer's own text —
 *
 * - the header (`%PDF-1.x`) and the end (`startxref n` then `%%EOF`);
 * - the cross-reference table at `startxref`: one row per object, each in-use row's offset
 *   landing exactly on `id 0 obj`, the free row 0 first;
 * - every object read to its `endobj`, a stream by its `/Length` — the bytes after it exactly
 *   `\nendstream`, so a length one off fails;
 * - the trailer: `/Size` the table's rows, `/Root` the catalogue, `/Info` the information;
 * - the page tree from the catalogue: `/Count` its kids, each kid a `/Page` with its A4
 *   `/MediaBox`, its content stream and its picture — a JPEG (`/DCTDecode`) from `FFD8` to `FFD9`.
 *
 * Throws, naming what is wrong, at the first thing that does not hold.
 */

/** One object as read: its dictionary's text and its stream's bytes (a stream object's). */
export interface ReadObject {
  offset: number;
  dict: string;
  stream: Uint8Array | null;
}

/** A page as read: its box, its picture's size and its picture. */
export interface ReadPage {
  id: number;
  mediaBox: number[];
  width: number;
  height: number;
  jpeg: Uint8Array;
}

/** What a PDF holds, read back. */
export interface ReadPdf {
  version: string;
  objects: Map<number, ReadObject>;
  pages: ReadPage[];
  /** The information dictionary's text strings, decoded. */
  info: Record<string, string>;
}

/** Bytes as text, one character a byte: offsets in the text are offsets in the file. */
const latin1 = (bytes: Uint8Array) => {
  let out = '';
  for (let i = 0; i < bytes.length; i += 8192)
    out += String.fromCharCode(...bytes.subarray(i, i + 8192));
  return out;
};

const fail = (why: string): never => {
  throw new Error(`not a whole PDF: ${why}`);
};

/** The `n 0 R` a dictionary names under `key`. */
function ref(dict: string, key: string): number {
  const hit = new RegExp(`/${key} (\\d+) 0 R`).exec(dict);
  return hit ? Number(hit[1]) : fail(`no /${key} reference in ${dict.slice(0, 80)}`);
}

/** The number a dictionary names under `key`. */
function num(dict: string, key: string): number {
  const hit = new RegExp(`/${key} (-?[\\d.]+)`).exec(dict);
  return hit ? Number(hit[1]) : fail(`no /${key} in ${dict.slice(0, 80)}`);
}

/** A `<FEFF…>` text string, decoded. */
function text(hex: string): string {
  if (!hex.startsWith('FEFF')) return fail(`a text string without its mark: ${hex}`);
  let out = '';
  for (let i = 4; i < hex.length; i += 4)
    out += String.fromCharCode(parseInt(hex.slice(i, i + 4), 16));
  return out;
}

/** ⛔ **Reads `bytes` as a PDF**, every part checked against the others. */
export function readPdf(bytes: Uint8Array): ReadPdf {
  const file = latin1(bytes);
  const header = /^%PDF-(1\.\d)\n/.exec(file);
  if (!header) fail('no %PDF-1.x header');
  const end = /startxref\n(\d+)\n%%EOF\n?$/.exec(file);
  if (!end) fail('no startxref and %%EOF at its end');
  const xref = Number(end![1]);
  if (file.slice(xref, xref + 5) !== 'xref\n') fail(`startxref ${xref} is not the table`);

  // The table: `0 N`, then N rows of exactly 20 bytes.
  const section = /^xref\n0 (\d+)\n/.exec(file.slice(xref));
  if (!section) fail('the table has no section');
  const size = Number(section![1]);
  const rowsAt = xref + section![0].length;
  const objects = new Map<number, ReadObject>();
  for (let id = 0; id < size; id++) {
    const row = file.slice(rowsAt + id * 20, rowsAt + id * 20 + 20);
    const parsed = /^(\d{10}) (\d{5}) ([nf]) \n$/.exec(row);
    if (!parsed) fail(`row ${id} of the table is not 20 bytes of offset, generation, kind`);
    if (id === 0) {
      if (parsed![3] !== 'f' || parsed![2] !== '65535') fail('row 0 is not the free head');
      continue;
    }
    if (parsed![3] !== 'n') fail(`object ${id} is not in use`);
    const offset = Number(parsed![1]);
    const head = `${id} 0 obj\n`;
    if (file.slice(offset, offset + head.length) !== head)
      fail(`row ${id} points at ${offset}, where "${head.trim()}" is not`);
    // The object: a dictionary, then perhaps a stream of exactly its /Length.
    const bodyAt = offset + head.length;
    const streamAt = file.indexOf('\nstream\n', bodyAt);
    const endAt = file.indexOf('\nendobj\n', bodyAt);
    if (endAt === -1) fail(`object ${id} never ends`);
    if (streamAt !== -1 && streamAt < endAt) {
      const dict = file.slice(bodyAt, streamAt);
      const length = num(dict, 'Length');
      const from = streamAt + '\nstream\n'.length;
      if (file.slice(from + length, from + length + 11) !== '\nendstream\n')
        fail(`object ${id}'s stream is not ${length} bytes`);
      const close = from + length + '\nendstream'.length;
      if (file.slice(close, close + 8) !== '\nendobj\n')
        fail(`object ${id} does not end after its stream`);
      objects.set(id, { offset, dict, stream: bytes.slice(from, from + length) });
    } else {
      objects.set(id, { offset, dict: file.slice(bodyAt, endAt), stream: null });
    }
  }
  const table = `xref\n0 ${size}\n`.length + size * 20;
  const trailer = /^trailer\n<< (.*) >>\nstartxref\n/.exec(file.slice(xref + table));
  const tail = trailer?.[1] ?? fail('no trailer after the table');
  if (num(tail, 'Size') !== size) fail('/Size is not the table');
  const get = (id: number) => objects.get(id) ?? fail(`object ${id} is not in the table`);

  // The page tree, from the catalogue.
  const catalogue = get(ref(tail, 'Root'));
  if (!catalogue.dict.includes('/Type /Catalog')) fail('/Root is not a catalogue');
  const tree = get(ref(catalogue.dict, 'Pages'));
  if (!tree.dict.includes('/Type /Pages')) fail("the catalogue's /Pages is not a page tree");
  const kids = /\/Kids \[([^\]]*)\]/.exec(tree.dict)?.[1] ?? fail('the page tree has no kids');
  const ids = [...kids.matchAll(/(\d+) 0 R/g)].map((hit) => Number(hit[1]));
  if (num(tree.dict, 'Count') !== ids.length) fail('/Count is not the number of kids');
  const pages = ids.map((id): ReadPage => {
    const page = get(id);
    if (!page.dict.includes('/Type /Page ')) fail(`kid ${id} is not a page`);
    const box = /\/MediaBox \[([^\]]*)\]/.exec(page.dict)?.[1] ?? fail(`page ${id} has no box`);
    const contents = get(ref(page.dict, 'Contents'));
    if (!contents.stream) fail(`page ${id}'s contents are not a stream`);
    const draws = latin1(contents.stream!);
    const name = /\/(\w+) Do/.exec(draws)?.[1] ?? fail(`page ${id} draws nothing`);
    const image = get(ref(page.dict, name));
    if (!image.dict.includes('/Subtype /Image') || !image.dict.includes('/Filter /DCTDecode'))
      fail(`page ${id}'s picture is not a JPEG image`);
    const jpeg = image.stream ?? fail(`page ${id}'s picture has no stream`);
    const n = jpeg.length;
    if (jpeg[0] !== 0xff || jpeg[1] !== 0xd8 || jpeg[n - 2] !== 0xff || jpeg[n - 1] !== 0xd9)
      fail(`page ${id}'s picture is not FFD8 … FFD9`);
    return {
      id,
      mediaBox: box.trim().split(/\s+/).map(Number),
      width: num(image.dict, 'Width'),
      height: num(image.dict, 'Height'),
      jpeg,
    };
  });

  const info: Record<string, string> = {};
  for (const hit of get(ref(tail, 'Info')).dict.matchAll(/\/(\w+) <([0-9A-F]+)>/g))
    info[hit[1]!] = text(hit[2]!);
  return { version: header![1]!, objects, pages, info };
}
