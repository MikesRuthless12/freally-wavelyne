/**
 * ⛔ **THE PRESS: EACH PAGE A PICTURE AT PRINT RESOLUTION** — Phase M4, TASK-396.
 *
 * As Freally Handscore printed its PDF: every page an A4 picture at 200 dots to the inch
 * ([`PRINT_W`] × [`PRINT_H`]), encoded as JPEG. The cover and the credits are drawn on a canvas;
 * each engraved page arrives as its `<svg>` (`engraveSvg`, `src/sheets/API.md` § 4) and is drawn
 * onto one — ⚠ as an image of the SVG, so it is set again at the canvas's size rather than
 * scaled up from the screen's.
 *
 * - **The SVG made a document of its own** ([`printableSvg`], over [`svgOf`], the print's rule
 *   too): parsed in an inert document (no script runs, nothing loads), sized to the page, given
 *   its `viewBox`, written back as XML with its namespace — an `<svg>` as the HTML serialiser
 *   writes it is not a file an image decoder takes.
 * - ⛔ **Nothing fetched** (charter rule 3): the image is a `blob:` URL of bytes already here,
 *   which the shipped CSP's `img-src` allows; the words on a sheet are the system's serif and
 *   sans-serif (`src/sheets/csp.test.ts`), which an image of an SVG can use.
 *
 * ⚠ jsdom has no canvas and decodes no image: the book's tests hand in a press of their own
 * ([`Press`]); this one is driven in the real window (`@export.pdf`).
 */

import { PAGE_H, PAGE_W } from '../sheets/page';
import { PRINT_H, PRINT_PAPER, PRINT_W } from './cover';
import type { PdfPage } from './pdf';

/** JPEG's quality, Handscore's: sharp staff lines at a few hundred kilobytes a page. */
const JPEG_QUALITY = 0.9;

const SVG_NS = 'http://www.w3.org/2000/svg';

/** ⛔ **What turns a page into a picture.** The real one draws; a test's records. */
export interface Press {
  /** A blank page at print size, white, to draw a cover or the credits on. */
  blank: () => CanvasRenderingContext2D;
  /** A drawn page as a picture. */
  picture: (page: CanvasRenderingContext2D) => Promise<PdfPage>;
  /** An engraved page — its `<svg>` markup — as a picture at print size. */
  engraved: (svg: string) => Promise<PdfPage>;
}

/**
 * ⛔ **An engraved page's `<svg>`, ready for paper** — the press's picture and the print's page
 * alike, one rule: parsed in an inert document (no script runs, nothing loads), never the
 * window's; its `viewBox` the engraver's page (`PAGE_W` × `PAGE_H`) where it names none; no
 * inline size or style of the screen's; set top-centre in whatever holds it. Sized `width` ×
 * `height` where `size` is given (the press's picture), else left to its page (the print's).
 */
export function svgOf(markup: string, size?: { width: number; height: number }): SVGSVGElement {
  const svg = new DOMParser().parseFromString(markup, 'text/html').querySelector('svg');
  if (svg === null || svg.namespaceURI !== SVG_NS)
    throw new Error('an engraved page with no <svg>');
  if (!svg.getAttribute('viewBox')) svg.setAttribute('viewBox', `0 0 ${PAGE_W} ${PAGE_H}`);
  if (size === undefined) {
    svg.removeAttribute('width');
    svg.removeAttribute('height');
  } else {
    svg.setAttribute('width', String(size.width));
    svg.setAttribute('height', String(size.height));
  }
  svg.setAttribute('preserveAspectRatio', 'xMidYMin meet');
  svg.removeAttribute('style');
  return svg;
}

/**
 * ⛔ **An engraved page's `<svg>`, made a document of its own** ([`svgOf`]) at `width` ×
 * `height`, written back once as XML with its namespace declared: what an image decoder takes.
 */
export function printableSvg(markup: string, width: number, height: number): string {
  return new XMLSerializer().serializeToString(svgOf(markup, { width, height }));
}

/** A canvas's picture as JPEG bytes. */
async function jpegOf(canvas: HTMLCanvasElement): Promise<PdfPage> {
  const blob = await new Promise<Blob | null>((resolve) => {
    canvas.toBlob(resolve, 'image/jpeg', JPEG_QUALITY);
  });
  if (blob === null) throw new Error('a page could not be encoded as JPEG');
  return {
    jpeg: new Uint8Array(await blob.arrayBuffer()),
    width: canvas.width,
    height: canvas.height,
  };
}

/** A white page at print size. */
function blankPage(): CanvasRenderingContext2D {
  const canvas = document.createElement('canvas');
  canvas.width = PRINT_W;
  canvas.height = PRINT_H;
  const ctx = canvas.getContext('2d');
  if (ctx === null) throw new Error('no canvas to draw a page on');
  ctx.fillStyle = PRINT_PAPER;
  ctx.fillRect(0, 0, PRINT_W, PRINT_H);
  return ctx;
}

/** ⛔ **An engraved page drawn on a white page at print size.** */
export async function drawEngraved(svg: string): Promise<CanvasRenderingContext2D> {
  const ctx = blankPage();
  const url = URL.createObjectURL(
    new Blob([printableSvg(svg, PRINT_W, PRINT_H)], { type: 'image/svg+xml' }),
  );
  try {
    const image = new Image();
    image.src = url;
    await image.decode();
    ctx.drawImage(image, 0, 0, PRINT_W, PRINT_H);
  } finally {
    URL.revokeObjectURL(url);
  }
  return ctx;
}

/** ⛔ **The window's press**: real canvases, real JPEG. */
export const canvasPress: Press = {
  blank: blankPage,
  picture: (page) => jpegOf(page.canvas),
  engraved: async (svg) => jpegOf((await drawEngraved(svg)).canvas),
};
