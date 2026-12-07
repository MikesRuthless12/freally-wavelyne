/**
 * ⛔ **THE PDF'S OWN PAGES: THE COVER AND THE CREDITS, DRAWN** — Phase M4, TASK-396 (PRD FR-110).
 *
 * Freally Handscore's `drawCover` (`src/pdf/song.ts` at `7949472`, its TASK-310/312): a title,
 * then each section's heading and `label: value` rows, long values wrapping under their label,
 * over as many pages as it takes — a line that would pass the foot starts the next page, so
 * nothing is cut off, and a heading never stands alone at a page's foot. Wavelyne's changes:
 *
 * - **right to left** where the language reads so (Arabic): the label at the right margin, the
 *   value inside it, both set from the right;
 * - a section with no heading is rows alone (the credits' closing sentence), and a head with no
 *   second line skips it.
 *
 * ⚠ **No VexFlow here**, and no canvas made here either: the caller hands each page's context
 * (`page()`), so the tests draw on a context that records what was written.
 */

/** A page's picture: A4 at 200 dots to the inch, Handscore's. */
export const PRINT_W = 1654;
export const PRINT_H = 2339;

/** The printed page's paper and toner: printed paper is paper, the same in both themes. */
/* eslint-disable no-restricted-syntax -- the printed page's white and its near-black toner, as
   Handscore's PDF printed them; a page on paper wears no theme */
export const PRINT_PAPER = '#ffffff';
export const PRINT_INK = '#111111';
/* eslint-enable no-restricted-syntax */

/** A section of a cover page: its heading (none: rows alone) and its `label: value` rows. */
export interface CoverSection {
  heading: string;
  rows: [string, string][];
}

/** What heads every page of it, and its foot. */
export interface CoverHead {
  title: string;
  /** The line under the title; none when empty. */
  origin: string;
  /** The foot: what made it and when. */
  made: string;
}

/** The margin, and where a value starts from its margin. */
const MARGIN = 140;
const INDENT = 360;
const ROW = 30;
/** Where a further page's text starts, and the last baseline above its foot. */
const TOP = 200;
const BOTTOM = PRINT_H - 170;

/**
 * ⛔ **`value` in lines no wider than `room`**: broken between words, and a word wider than the
 * room alone broken between its characters — ⚠ Japanese and Chinese write a sentence with no
 * spaces, and Handscore's word wrap ran such a line off the page.
 */
export function wrap(value: string, room: number, width: (text: string) => number): string[] {
  const lines: string[] = [];
  let line = '';
  const words = value.split(' ').flatMap((word) => {
    if (width(word) <= room) return [word];
    const pieces: string[] = [];
    let piece = '';
    for (const character of word) {
      if (piece && width(piece + character) > room) {
        pieces.push(piece);
        piece = character;
      } else piece += character;
    }
    return [...pieces, piece];
  });
  for (const word of words) {
    const joined = line ? `${line} ${word}` : word;
    if (width(joined) > room && line) {
      lines.push(line);
      line = word;
    } else line = joined;
  }
  lines.push(line);
  return lines;
}

/**
 * ⛔ **Draws the head and the sections**, over as many pages as they take; returns each page's
 * context, in order. `page()` gives a fresh context each time it is called.
 */
export function drawCover(
  page: () => CanvasRenderingContext2D,
  head: CoverHead,
  sections: readonly CoverSection[],
  font: string,
  rtl = false,
): CanvasRenderingContext2D[] {
  const width = PRINT_W - 2 * MARGIN;
  // ⚠ Right to left: every x mirrored, and text set from its right end.
  const at = (x: number) => (rtl ? PRINT_W - x : x);
  const pages: CanvasRenderingContext2D[] = [];
  let ctx!: CanvasRenderingContext2D;
  let y = TOP;
  const next = () => {
    ctx = page();
    pages.push(ctx);
    ctx.fillStyle = PRINT_PAPER;
    ctx.fillRect(0, 0, PRINT_W, PRINT_H);
    ctx.fillStyle = PRINT_INK;
    ctx.textBaseline = 'alphabetic';
    ctx.textAlign = rtl ? 'right' : 'left';
    ctx.direction = rtl ? 'rtl' : 'ltr';
    ctx.font = `400 24px ${font}`;
    ctx.fillText(head.made, at(MARGIN), PRINT_H - 110);
    y = TOP;
  };
  next();
  ctx.font = `700 76px ${font}`;
  ctx.fillText(head.title, at(MARGIN), 250);
  if (head.origin) {
    ctx.font = `400 34px ${font}`;
    ctx.fillText(head.origin, at(MARGIN), 310);
  }
  y = 420;
  sections.forEach((section, i) => {
    if (i > 0) y += 30;
    if (section.heading) {
      if (y + 66 > BOTTOM) next();
      ctx.font = `700 38px ${font}`;
      ctx.fillText(section.heading, at(MARGIN), y);
      ctx.fillRect(MARGIN, y + 14, width, 3);
      y += 66;
    }
    for (const [label, value] of section.rows) {
      // Long values wrap under their label; a row with no label runs the page's width.
      const room = label ? width - INDENT : width;
      const indent = label ? INDENT : 0;
      ctx.font = `400 ${ROW}px ${font}`;
      const wrapped = wrap(value, room, (text) => ctx.measureText(text).width);
      wrapped.forEach((text, j) => {
        if (j > 0) y += ROW * 1.3;
        if (y > BOTTOM) next();
        if (j === 0 && label) {
          ctx.font = `600 ${ROW}px ${font}`;
          ctx.fillText(label, at(MARGIN), y);
          ctx.font = `400 ${ROW}px ${font}`;
        }
        ctx.fillText(text, at(MARGIN + indent), y);
      });
      y += ROW * 1.55;
    }
  });
  return pages;
}
