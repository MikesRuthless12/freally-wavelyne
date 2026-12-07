/**
 * ⛔⛔ **THE ENGRAVER, BEHIND ITS DOOR** — Phase M4, TASK-391, TASK-392, TASK-397.
 *
 * Everything that engraves — VexFlow (its Bravura entry: `vexflow/bravura`) and the sheets' own
 * modules — is reached from here, and this module only through `open.ts`' dynamic `import()`:
 * Wavelyne's cold start pays nothing for a sheet nobody opened (`lazy.test.ts` holds it).
 * `API.md` beside this file says what each export is for — ⚠ only what the app calls is exported
 * (M4's `/simplify`, SIMP#20); the tests reach the modules behind it directly.
 *
 * A sheet comes out of here two ways: **as canvas pages** ([`sheetView`]: each page recorded once
 * and painted when it is wanted — the stage's desk, the Sheets panel's desk and reader) and **as
 * SVG pages** ([`engraveSvg`]: the PDF's and the print's).
 *
 * ⛔ **Page work, never the audio thread's**: engraving runs in the page (the Sheets panel's, the
 * stage's), on data the score command answered on its own thread (`sheets_get`); the audio
 * engine's callback never calls, waits on or shares a lock with any of it (`budget.test.ts`).
 */

import { Flow } from 'vexflow/bravura';

import { engrave, engraving, type Engraved, type SheetInput } from './engrave';
import { SheetView, type HighlightColours } from './highlight';
import { PAGE_H, PAGE_W } from './page';

export { deskInput, deskKey, deskSheet } from './desk';
export { paperLook } from './look';
export { leadInput, scoreInput, sheetWords, trackInput, withNotes } from './track';

/** The 2D calls a page is drawn with (VexFlow's canvas context's and the header's). */
const DRAWS = new Set([
  'arc',
  'beginPath',
  'bezierCurveTo',
  'clearRect',
  'clip',
  'closePath',
  'fill',
  'fillRect',
  'fillText',
  'lineTo',
  'moveTo',
  'quadraticCurveTo',
  'rect',
  'restore',
  'save',
  'scale',
  'setLineDash',
  'stroke',
  'translate',
]);

/**
 * A page engraved once and painted when it is wanted: every call its
 * engraving made on a 2D context, kept in order and made again on a canvas's
 * — the same calls, so the same page. (Exported for the tests.)
 */
export class RecordedPage {
  private readonly calls: [key: string, args: unknown[] | null, value: unknown][] = [];
  /** What the engraving draws on (wrapped in VexFlow's canvas context). */
  readonly context: CanvasRenderingContext2D;

  constructor() {
    const calls = this.calls;
    const kept: Record<string, unknown> = {};
    this.context = new Proxy(kept, {
      get(target, key) {
        if (typeof key !== 'string') return undefined;
        if (DRAWS.has(key)) return (...args: unknown[]) => void calls.push([key, args, null]);
        // Nothing a page draws measures its words on the context; a width all the same.
        if (key === 'measureText') return (text: string) => ({ width: String(text).length * 6 });
        return target[key];
      },
      set(target, key, value) {
        if (typeof key !== 'string') return false;
        target[key] = value;
        calls.push([key, null, value]);
        return true;
      },
    }) as unknown as CanvasRenderingContext2D;
  }

  /** The page on `ctx`. */
  paint(ctx: CanvasRenderingContext2D): void {
    const into = ctx as unknown as Record<string, unknown>;
    for (const [key, args, value] of this.calls) {
      if (args) (into[key] as (...a: unknown[]) => void).apply(ctx, args);
      else into[key] = value;
    }
  }
}

/** A small seeded stream: a reprint of the same page is the same paper. */
function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Freally Flipcopy's toner on paper: a faint speckle over the page. */
function toner(canvas: HTMLCanvasElement, ink: string, seed: number): void {
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const rand = rng(seed);
  const dot = Math.max(1, canvas.width / 1100);
  ctx.save();
  ctx.fillStyle = ink;
  ctx.globalAlpha = 0.35;
  for (let i = 0; i < (canvas.width * canvas.height) / 9000; i++) {
    ctx.fillRect(rand() * canvas.width, rand() * canvas.height, dot, dot);
  }
  ctx.restore();
}

/**
 * ⛔ **One sheet engraved into pages `width` pixels wide, a step at a time** (`engrave.ts`'
 * `engraving`: its setting out, its measuring, each page), each page recorded once and painted
 * when it is wanted, and the [`SheetView`] that lights it. The Sheets panel's desk runs the steps
 * at idle moments (`components/sheets/engraving.ts`, EFF#6).
 */
export function* sheetViewSteps(
  input: SheetInput,
  width: number,
  look: HighlightColours & { ink: string },
): Generator<void, SheetView> {
  const height = Math.round((width * PAGE_H) / PAGE_W);
  const recorded: RecordedPage[] = [];
  const engraved = yield* engraving(input, (page) => {
    recorded[page] = new RecordedPage();
    return new Flow.CanvasContext(recorded[page].context);
  });
  // The recorded page replayed at any width: the stand's, or the sheet reader's (TASK-378).
  const paintAt = (page: number, w: number) => {
    const canvas = document.createElement('canvas');
    canvas.width = w;
    canvas.height = w === width ? height : Math.round((w * PAGE_H) / PAGE_W);
    // Kept where the live sheet's are (`SheetView`): put back from it a strip at a time and
    // read back for the stage's texture, never a whole page brought down from the GPU per strip.
    const ctx = canvas.getContext('2d', { willReadFrequently: true });
    // ⚠ No 2D context (a test's DOM): the page stays blank, and the map is still the map.
    if (ctx) {
      ctx.scale(w / PAGE_W, w / PAGE_W);
      recorded[page]!.paint(ctx);
      toner(canvas, look.ink, 7 + page);
    }
    return canvas;
  };
  return new SheetView(paintAt, width, engraved, look);
}

/**
 * ⛔ **One sheet engraved into pages `width` pixels wide**, at once: any sheet's input — a
 * track's, a full score's, a lead sheet's (Wavelyne's TASK-391; Handscore's `buildSheets` per
 * part) — and the [`SheetView`] that lights it.
 */
export function sheetView(
  input: SheetInput,
  width: number,
  look: HighlightColours & { ink: string },
): SheetView {
  const steps = sheetViewSteps(input, width, look);
  for (;;) {
    const step = steps.next();
    if (step.done) return step.value;
  }
}

/**
 * ⛔ **A sheet as SVG pages** — the PDF's and the print's (TASK-396): each page's `<svg>`, sized
 * `PAGE_W × PAGE_H` units, and the element map. The DOM it is drawn in is never attached.
 *
 * ⚠ Each page is VexFlow's own `<svg>` serialised once, as XML (M4's `/simplify`, EFF#7): a
 * document of its own (its namespace on it), never its holder's HTML read back and parsed again.
 */
export function engraveSvg(input: SheetInput): { pages: string[]; engraved: Engraved } {
  const holders: HTMLDivElement[] = [];
  const engraved = engrave(input, (page) => {
    const div = document.createElement('div');
    holders[page] = div;
    const renderer = new Flow.Renderer(div, Flow.Renderer.Backends.SVG);
    renderer.resize(PAGE_W, PAGE_H);
    return renderer.getContext();
  });
  const xml = new XMLSerializer();
  return {
    pages: holders.map((div) => xml.serializeToString(div.querySelector('svg')!)),
    engraved,
  };
}
