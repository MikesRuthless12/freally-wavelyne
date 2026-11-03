/**
 * ⛔⛔ **HOW FAR A STAFF'S INK REACHES** — Phase M4 (TASK-391, TASK-392; the PDF's eye check,
 * 2026-11-02: a drum staff's hi-hats climbed into the staff above, their beams drawn over it).
 *
 * A 2D context that paints nothing and tells every height its drawing reaches: each path's points
 * (a curve's control points too, which hold the curve), each rectangle's edges, each word from its
 * ascent to its descent at its font's size. VexFlow's canvas context over it is the engraver's
 * measuring pass (`engrave.ts`' `measure`): the music drawn once where nothing is kept, so the
 * staves are spaced by what they hold — notes, stems, beams, ledger lines, ties, marks, the TAB's
 * strums, a guitar's chord diagrams, the drums' sticking — before anything is drawn for real.
 *
 * ⚠ Heights only, and generous: a word's box is its font's, never its letters', and a curve's
 * reach its control points'. It measures; it is never painted from.
 */

/** A word's ascent and descent, as fractions of its font's size in pixels. */
export const ASCENT = 0.8;
export const DESCENT = 0.25;

/** A CSS font's size in pixels (`bold 12pt serif`: 16); `fallback` without one. */
export function fontPx(font: string, fallback: number): number {
  const match = /([\d.]+)(pt|px)/.exec(font);
  if (!match) return fallback;
  return Number(match[1]) * (match[2] === 'pt' ? 4 / 3 : 1);
}

/**
 * ⛔ **A context that tells `reach` every height it is drawn at**, and paints nothing. Wrap it in
 * VexFlow's `CanvasContext`.
 *
 * ⚠ **A plain object** (M4's `/simplify`, EFF#5): every call VexFlow's canvas context makes on a
 * 2D context is one of its own methods — never a `Proxy` trap run for every point of every glyph.
 */
export function inkContext(reach: (y: number) => void): CanvasRenderingContext2D {
  let px = 16;
  let font = '';
  const fonts: number[] = [];
  const at = (y: number) => {
    if (Number.isFinite(y)) reach(y);
  };
  const box = (_x: number, y: number, _w: number, h: number) => {
    at(y);
    at(y + h);
  };
  const word = (_text: string, _x: number, y: number) => {
    at(y - ASCENT * px);
    at(y + DESCENT * px);
  };
  // Every other call (a path begun or closed, filled, stroked, clipped; a scale) paints nothing.
  const nothing = () => undefined;
  const context = {
    // ⚠ No canvas behind it (VexFlow's context then keeps its own size).
    canvas: undefined,
    get font(): string {
      return font;
    },
    set font(value: string) {
      font = value;
      px = fontPx(String(value), px);
    },
    moveTo: (_x: number, y: number) => at(y),
    lineTo: (_x: number, y: number) => at(y),
    bezierCurveTo: (_a: number, b: number, _c: number, d: number, _x: number, y: number) => {
      at(b);
      at(d);
      at(y);
    },
    quadraticCurveTo: (_a: number, b: number, _x: number, y: number) => {
      at(b);
      at(y);
    },
    arc: (_x: number, y: number, r: number) => {
      at(y - r);
      at(y + r);
    },
    rect: box,
    fillRect: box,
    strokeRect: box,
    fillText: word,
    strokeText: word,
    measureText: (text: string) => ({
      width: String(text).length * 0.6 * px,
      fontBoundingBoxAscent: ASCENT * px,
      fontBoundingBoxDescent: DESCENT * px,
    }),
    save: () => {
      fonts.push(px);
    },
    restore: () => {
      px = fonts.pop() ?? px;
    },
    beginPath: nothing,
    closePath: nothing,
    fill: nothing,
    stroke: nothing,
    clip: nothing,
    clearRect: nothing,
    scale: nothing,
    translate: nothing,
    rotate: nothing,
    setLineDash: nothing,
    // A shadow's blur is scaled by it (VexFlow's `setShadowBlur`): no scale here.
    getTransform: () => ({ a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }),
  };
  return context as unknown as CanvasRenderingContext2D;
}
