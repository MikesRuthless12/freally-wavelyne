/**
 * ⛔⛔ **THE SHEETS PRINTED: THE SAME PAGES, AND NOTHING ELSE OF THE WINDOW** — Phase M4, TASK-396
 * (PRD FR-110: *every part and the full score; and print*).
 *
 * The book (`book.ts`) is laid out as paper in a print-only holder at the end of the page —
 * one A4 page per page: the cover's and the credits' canvases as drawn, each engraved page as
 * its own `<svg>`, ⚠ vector, so a printer sets the staves at its own resolution — and the
 * window's own print is asked for. `print.css` hides the holder on screen and, while printing,
 * every other child of `<body>`: the producer's arrangement, its panels, the cursor's ring never
 * reach the paper.
 *
 * ⚠ The holder stays until the print is over: Chromium's print preview lays the document out
 * again whenever its settings change, and the pages must still be there. ⛔⛔ **Over is whichever
 * sign comes first** (398.2 T2): the native print of WKWebView and WebKitGTK may never send
 * `afterprint`, and the whole book — every canvas, every SVG — stayed in the page. So the holder
 * goes on `afterprint`; on the print media turning off (`matchMedia('print')`); on the window's
 * focus coming back after it went (the native print dialog took it) — never while the print media
 * is still on; and, a print that answered none of these, before the next one. One holder at a
 * time, and each print's listeners go with its holder.
 */

import './print.css';

import type { SheetsBook } from './book';
import { svgOf } from './press';

/** The holder while a print is up. */
let holder: HTMLElement | null = null;
/** Takes the holder away once the print is over. */
let cleanup: (() => void) | null = null;

/** ⛔ Takes the print's pages away, and the window's printing state with them. */
export function unmountPrint(): void {
  cleanup?.();
  cleanup = null;
  holder?.remove();
  holder = null;
  document.documentElement.classList.remove('wavelyne-printing');
}

/** One A4 page of the holder. */
function paper(): HTMLElement {
  const page = document.createElement('section');
  page.classList.add('wavelyne-print-page');
  return page;
}

/** ⛔ An engraved page's `<svg>` ready for paper (the press's own rule, `svgOf`), adopted, sized
 * by its page. */
function engravedPage(markup: string): HTMLElement {
  const page = paper();
  page.append(document.importNode(svgOf(markup), true));
  return page;
}

/**
 * ⛔ **Listens for the print being over** — `afterprint`, the print media off, or the focus back
 * after the print dialog took it, whichever comes first — and takes `root` away then. Hands back
 * what takes the listeners away.
 */
function whenOver(root: HTMLElement): () => void {
  // ⚠ jsdom and an old engine may have no `matchMedia`; `afterprint` and the focus still hold.
  const media = typeof window.matchMedia === 'function' ? window.matchMedia('print') : null;
  let away = false;
  const over = () => {
    if (holder === root) unmountPrint();
  };
  const mediaChanged = (event: MediaQueryListEvent) => {
    if (!event.matches) over();
  };
  const blurred = () => {
    away = true;
  };
  const focused = () => {
    // ⛔ Never while the pages are being laid out for paper: Chromium lays them out again.
    if (away && media?.matches !== true) over();
  };
  window.addEventListener('afterprint', over);
  window.addEventListener('blur', blurred);
  window.addEventListener('focus', focused);
  media?.addEventListener('change', mediaChanged);
  return () => {
    window.removeEventListener('afterprint', over);
    window.removeEventListener('blur', blurred);
    window.removeEventListener('focus', focused);
    media?.removeEventListener('change', mediaChanged);
  };
}

/**
 * ⛔ **Lays the book out as paper and asks for the print** (`print`): the cover, the credits,
 * then every sheet's pages, in order. Resolves once the print was asked for.
 */
export async function printBook(book: SheetsBook, print: () => Promise<void>): Promise<void> {
  unmountPrint();
  const root = document.createElement('div');
  root.classList.add('wavelyne-print-sheets');
  root.setAttribute('aria-hidden', 'true');
  for (const drawn of [...book.cover, ...book.credits]) {
    const page = paper();
    page.append(drawn.canvas);
    root.append(page);
  }
  for (const sheet of book.sheets) for (const svg of sheet.pages) root.append(engravedPage(svg));
  document.body.append(root);
  document.documentElement.classList.add('wavelyne-printing');
  holder = root;
  cleanup = whenOver(root);
  try {
    await print();
  } catch (error) {
    unmountPrint();
    throw error;
  }
}

/** ⚠ For the tests: the holder as it stands. */
export const printHolder = (): HTMLElement | null => holder;
