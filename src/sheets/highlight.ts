/**
 * The playhead and the lit note heads (PRD FR-027; owner instruction 91): on
 * a sheet's live canvas — the texture the paper on the stage shows — each
 * note head whose note is sounding re-coloured in `--paper-highlight` with a
 * `--paper-halo` glow, and a 2 px line in `--playhead` moving through the
 * measure by its beats. A part longer than a page turns its page when the
 * playhead reaches the next one (FR-074). Its words (owner instruction 92):
 * each syllable lit while its notes sound, and the ones already sung this
 * time round dimmed.
 *
 * The half-page turn (FR-116): once the playhead is in a page's bottom half,
 * the top half already shows the next page; reaching it, the bottom half
 * turns too. A half turns down the paper over `setTurnMs`'s time (a cut at
 * Reduce motion), on the paper itself, so it is seen in every view; it reads
 * the playhead and the clock's time, and touches neither. Pages are painted
 * when first wanted, and only those near the playhead are kept.
 *
 * ⛔ **Only what changed is redrawn.** Each frame the regions of the heads
 * that went on or off and the playhead's old and new strips are put back from
 * the engraved page and drawn again; a frame with nothing new touches nothing,
 * so the texture is uploaded at most once a frame per sheet, and only when it
 * changed.
 */

import type { Engraved, HeadBox, MeasureBox, SyllableBox } from './engrave';
import { measureAt, playheadX } from './measures';
import { PAGE_W } from './page';

export interface HighlightColours {
  highlight: string;
  halo: string;
  playhead: string;
  /** The paper, laid thin over a syllable already sung. */
  paper?: string;
}

/** A syllable now: still to come, being sung, or sung this time round. */
type Sung = 'ahead' | 'lit' | 'sung';

export type Rect = { x: number; y: number; w: number; h: number };

/** How long half a page takes to turn at the normal pace (PRD FR-116): `pace.ts`'. */
export { TURN_MS } from './pace';

/** More changed rectangles than this waiting, and the whole canvas goes up instead. */
const MAX_CHANGED = 64;

/** A band of the paper — all of it, or its top or bottom half — and the page it shows. */
interface Band {
  /** Its rows, in canvas pixels. */
  top: number;
  bottom: number;
  page: number;
  /** The page it is turning from, and since when (the clock's ms); `null` when still. */
  from: number | null;
  since: number;
  /** Where its turn's edge was last drawn (canvas rows). */
  drawn: number;
}

/** A turning edge's shadow, this deep down the page still to turn (page units). */
const SHADE = 8;

/** One sheet as the stage shows it: its engraved pages and its live canvas. */
export class SheetView {
  readonly live: HTMLCanvasElement;
  private readonly ctx: CanvasRenderingContext2D | null;
  /** Page units to canvas pixels. */
  private readonly unit: number;
  private readonly bands: Band[];
  /** The pages painted so far and kept. */
  private readonly painted = new Map<number, HTMLCanvasElement>();
  private turnMs = 0;
  /** The time of the frame being drawn. */
  private now = 0;
  private lit = new Set<number>();
  /** The syllables on this page not still to come, by their place in the map. */
  private words = new Map<number, Sung>();
  private playhead: Rect | null = null;
  /**
   * The live canvas's pixels changed since the stage last took them (`takeChanged`): the
   * rectangles put back and drawn again — or `'all'`, the whole canvas (a new one, or more
   * changes than are worth sending one by one).
   */
  private changed: Rect[] | 'all' = 'all';
  /** Whether the playhead is painted on the canvas (the sheet reader's), or left to the stage. */
  private paints = true;
  /** Where the playhead stands, while it is on the paper (page units). */
  private line: Rect | null = null;

  constructor(
    /**
     * Page `n` painted `width` pixels wide (once at this view's width: kept while it is near
     * the playhead; at another, a pinned view's).
     */
    private readonly paintAt: (page: number, width: number) => HTMLCanvasElement,
    /** This view's width, in pixels. */
    private readonly width: number,
    readonly engraved: Engraved,
    private readonly colours: HighlightColours,
    /**
     * The one page this view shows (the sheet reader's, TASK-378): it never turns, and its
     * notes, words and playhead are drawn only while the playhead is on it.
     */
    private readonly pin?: number,
  ) {
    const shown = pin ?? 0;
    const first = paintAt(shown, width);
    this.painted.set(shown, first);
    this.live = document.createElement('canvas');
    this.live.width = first.width;
    this.live.height = first.height;
    // Read back a rectangle at a time for the stage's texture (`uploadRects`): kept where a read
    // is cheap, never copied whole for one.
    this.ctx = this.live.getContext('2d', { willReadFrequently: true });
    this.unit = first.width / PAGE_W;
    const split = Math.round(engraved.split * this.unit);
    const band = (top: number, bottom: number): Band => ({
      top,
      bottom,
      page: shown,
      from: null,
      since: 0,
      drawn: bottom,
    });
    this.bands =
      pin === undefined && split > 0 && split < first.height
        ? [band(0, split), band(split, first.height)]
        : [band(0, first.height)];
    this.ctx?.drawImage(first, 0, 0);
  }

  /**
   * Page `page` on its own, `width` pixels wide (the sheet reader, TASK-378): lit by the same
   * rules as the stand's (FR-027) from the same engraving, never engraved again.
   */
  pinned(page: number, width: number): SheetView {
    return new SheetView(this.paintAt, width, this.engraved, this.colours, page);
  }

  /** How long half a page takes to turn; 0 cuts. */
  setTurnMs(ms: number): void {
    this.turnMs = ms;
  }

  /** Whether a half of the page is turning now (the stage draws on until it lands). */
  get turning(): boolean {
    return this.bands.some((band) => band.from !== null);
  }

  /** The page each band shows, top to bottom (the test hook `window.__handscore.sheetPages`). */
  shown(): number[] {
    return this.bands.map((band) => band.page);
  }

  /**
   * Page `n` as engraved, painted when first wanted; a page more than one from
   * it, and not on the paper, is let go.
   */
  page(n: number): HTMLCanvasElement {
    let canvas = this.painted.get(n);
    if (!canvas) {
      canvas = this.paintAt(n, this.width);
      this.painted.set(n, canvas);
      for (const kept of this.painted.keys()) {
        const showing = this.bands.some((band) => band.page === kept || band.from === kept);
        if (Math.abs(kept - n) > 1 && !showing) this.painted.delete(kept);
      }
    }
    return canvas;
  }

  /**
   * The playhead painted on the canvas (the sheet reader's, as it always was), or not — ⛔ the
   * stage's sheets leave it to the stage, which draws it over the paper (`playheadAt`), so their
   * canvas changes only as notes light (a moving line repainted into six pages each frame held
   * the stage's frame over its 4 ms, PRD § 7).
   */
  paintsPlayhead(on: boolean): void {
    this.paints = on;
  }

  /** Where the playhead stands now (page units, a page unit wide), while it is on the paper. */
  playheadAt(): Rect | null {
    return this.line;
  }

  /** The playhead's colour (the theme's `--playhead`). */
  get playheadColour(): string {
    return this.colours.playhead;
  }

  /**
   * The canvas pixels changed since the last call (`'all'` for the whole canvas), and none from
   * here: ⛔ only these go up to the stage's texture — a playhead's two pixels, never the page.
   */
  takeChanged(): Rect[] | 'all' {
    const changed = this.changed;
    this.changed = [];
    return changed;
  }

  /** `rect` (page units) changed on the canvas, within its bounds. */
  private mark(rect: Rect): void {
    if (this.changed === 'all') return;
    // Many at once, or nobody taking them (the sheet reader paints its own): the whole canvas.
    if (this.changed.length >= MAX_CHANGED) {
      this.changed = 'all';
      return;
    }
    const { x, y, w, h } = this.pixels(rect);
    const right = Math.min(this.live.width, x + w);
    const bottom = Math.min(this.live.height, y + h);
    if (right > x && bottom > y) this.changed.push({ x, y, w: right - x, h: bottom - y });
  }

  /** The note ids lit now (the test hook `window.__handscore.highlighted`). */
  highlighted(): number[] {
    return [...this.lit].sort((a, b) => a - b);
  }

  /** The syllables lit now, in order (the test hook `window.__handscore.litWords`). */
  litWords(): string[] {
    return [...this.words]
      .filter(([, state]) => state === 'lit')
      .sort(([a], [b]) => a - b)
      .map(([i]) => this.engraved.syllables[i]!.text);
  }

  /** `rect` (page units) in canvas pixels, a pixel's margin around it. */
  private pixels(rect: Rect): Rect {
    const u = this.unit;
    const x = Math.max(0, Math.floor(rect.x * u) - 1);
    const y = Math.max(0, Math.floor(rect.y * u) - 1);
    return { x, y, w: Math.ceil(rect.w * u) + 2, h: Math.ceil(rect.h * u) + 2 };
  }

  /**
   * `rect` (page units) back as engraved: each band's part from the page it
   * shows — a turning band's from its new page above the turn's edge and its
   * old one below.
   */
  private restore(rect: Rect): void {
    const { x, y, w, h } = this.pixels(rect);
    for (const band of this.bands) {
      const top = Math.max(y, band.top);
      const bottom = Math.min(y + h, band.bottom);
      if (bottom <= top) continue;
      const edge = Math.min(Math.max(this.edge(band), top), bottom);
      this.blit(band.page, x, top, w, edge - top);
      if (band.from !== null) this.blit(band.from, x, edge, w, bottom - edge);
    }
  }

  private blit(page: number, x: number, y: number, w: number, h: number): void {
    if (h > 0) this.ctx?.drawImage(this.page(page), x, y, w, h, x, y, w, h);
  }

  /** How far down its band a turn has come (canvas rows, eased); a still band's foot. */
  private edge(band: Band): number {
    if (band.from === null) return band.bottom;
    const t = Math.min(1, Math.max(0, (this.now - band.since) / this.turnMs));
    return Math.round(band.top + t * t * (3 - 2 * t) * (band.bottom - band.top));
  }

  /** A turning band's edge: a soft shadow cast on the page still to turn. */
  private shade(band: Band): void {
    const ctx = this.ctx;
    if (!ctx || band.from === null) return;
    const edge = this.edge(band);
    const depth = Math.min(SHADE * this.unit, band.bottom - edge);
    if (depth <= 0) return;
    const shadow = ctx.createLinearGradient(0, edge, 0, edge + depth);
    shadow.addColorStop(0, 'rgba(0, 0, 0, 0.18)');
    shadow.addColorStop(1, 'rgba(0, 0, 0, 0)');
    ctx.save();
    ctx.fillStyle = shadow;
    ctx.fillRect(0, edge, this.live.width, depth);
    ctx.restore();
  }

  /** A band's rows in page units. */
  private whole(band: Band): Rect {
    return this.rows(band, band.top, band.bottom);
  }

  /** A band's canvas rows `from` to `to` (within it), across the page in page units. */
  private rows(band: Band, from: number, to: number): Rect {
    const top = Math.max(band.top, from);
    const bottom = Math.min(band.bottom, to);
    return { x: 0, y: top / this.unit, w: PAGE_W, h: Math.max(0, bottom - top) / this.unit };
  }

  /**
   * Keep what is drawn next inside the regions put back: a halo or a wash is
   * laid over each pixel once, never again over a part of it left standing.
   */
  private clipTo(dirty: Rect[]): void {
    const ctx = this.ctx;
    if (!ctx) return;
    ctx.beginPath();
    for (const rect of dirty) {
      const { x, y, w, h } = this.pixels(rect);
      ctx.rect(x, y, w, h);
    }
    ctx.clip();
  }

  private drawHead(box: HeadBox): void {
    const ctx = this.ctx;
    if (!ctx) return;
    const u = this.unit;
    const cx = (box.x + box.w / 2) * u;
    const cy = (box.y + box.h / 2) * u;
    ctx.save();
    // The halo: a soft wash of the theme's green around the head.
    ctx.globalCompositeOperation = 'multiply';
    ctx.fillStyle = this.colours.halo;
    ctx.beginPath();
    ctx.ellipse(cx, cy, (box.w / 2 + 2) * u, (box.h / 2 + 1) * u, 0, 0, Math.PI * 2);
    ctx.fill();
    // The head itself in the highlight: `screen` turns the toner the colour
    // and leaves the paper as it is.
    ctx.globalCompositeOperation = 'screen';
    ctx.fillStyle = this.colours.highlight;
    ctx.fillRect(box.x * u, box.y * u, box.w * u, box.h * u);
    ctx.restore();
  }

  private drawSyllable(box: SyllableBox, state: Sung): void {
    const ctx = this.ctx;
    if (!ctx || state === 'ahead') return;
    const u = this.unit;
    ctx.save();
    if (state === 'lit') {
      ctx.globalCompositeOperation = 'multiply';
      ctx.fillStyle = this.colours.halo;
      ctx.fillRect((box.x - 1) * u, (box.y - 1) * u, (box.w + 2) * u, (box.h + 2) * u);
      ctx.globalCompositeOperation = 'screen';
      ctx.fillStyle = this.colours.highlight;
      ctx.fillRect(box.x * u, box.y * u, box.w * u, box.h * u);
    } else if (this.colours.paper) {
      // Sung: the paper laid thin over it, the toner greyed.
      ctx.globalAlpha = 0.55;
      ctx.fillStyle = this.colours.paper;
      ctx.fillRect(box.x * u, box.y * u, box.w * u, box.h * u);
    }
    ctx.restore();
  }

  private drawPlayhead(measure: MeasureBox, x: number): Rect {
    const rect = { x: x - 1, y: measure.top, w: 2, h: measure.bottom - measure.top };
    const ctx = this.ctx;
    if (ctx) {
      ctx.fillStyle = this.colours.playhead;
      const u = this.unit;
      ctx.fillRect(rect.x * u, rect.y * u, Math.max(2, rect.w * u * 0.5), rect.h * u);
    }
    return rect;
  }

  /**
   * Draw the sheet at `tick` with `sounding` notes lit, at the clock's `now`
   * (ms; what a turn runs by). Returns whether the live canvas changed (the
   * texture needs uploading).
   */
  draw(tick: number, sounding: Set<number>, now = 0): boolean {
    this.now = now;
    const measure = measureAt(this.engraved, tick);
    // A pinned page shows itself, wherever the playhead is.
    const page = this.pin ?? measure?.page ?? 0;
    const dirty: Rect[] = [];
    // What each band shows: the playhead's page — and in its bottom half, the top
    // band the next page's already. A band whose page changes turns to it.
    const ahead =
      this.pin === undefined &&
      this.bands.length > 1 &&
      measure !== undefined &&
      measure.top >= this.engraved.split &&
      page + 1 < this.engraved.pages;
    // ⛔ A turn changes only the rows its edge sweeps, and its shadow under them: those alone go
    // up, never the whole half each frame (PRD § 7: they were the slowest frames).
    const shade = SHADE * this.unit;
    this.bands.forEach((band, i) => {
      const want = i === 0 && ahead ? page + 1 : page;
      if (band.page !== want) {
        // From a still band, its edge starts at its top over the page as it stood.
        const still = band.from === null && this.turnMs > 0;
        band.from = this.turnMs > 0 ? band.page : null;
        band.page = want;
        band.since = now;
        dirty.push(still ? this.rows(band, band.top, band.top + shade) : this.whole(band));
        band.drawn = this.edge(band);
      } else if (band.from !== null) {
        if (now - band.since >= this.turnMs) band.from = null;
        const edge = this.edge(band);
        dirty.push(this.rows(band, band.drawn, edge + shade));
        band.drawn = edge;
      }
    });
    // What of the playhead's page is on the paper: a band showing it, above a turn's edge.
    const seen = (box: Rect) => {
      const middle = (box.y + box.h / 2) * this.unit;
      return this.bands.some(
        (band) => band.page === page && middle >= band.top && middle < this.edge(band),
      );
    };
    const boxes = (id: number) =>
      (this.engraved.heads.get(id) ?? []).filter((b) => b.page === page && seen(b));
    // The heads on this page that should be lit.
    const want = new Set<number>();
    for (const id of sounding) if (boxes(id).length) want.add(id);
    // The words: lit while a note of theirs sounds, dimmed once sung.
    const words = new Map<number, Sung>();
    this.engraved.syllables.forEach((s, i) => {
      if (s.page !== page || !seen(s)) return;
      if (s.ids.some((id) => sounding.has(id))) words.set(i, 'lit');
      else if (tick >= s.endTick) words.set(i, 'sung');
    });
    for (const i of new Set([...words.keys(), ...this.words.keys()])) {
      if (words.get(i) !== this.words.get(i)) dirty.push(wordRect(this.engraved.syllables[i]!));
    }
    const gone = [...this.lit].filter((id) => !want.has(id));
    const added = [...want].filter((id) => !this.lit.has(id));
    for (const id of [...gone, ...added]) for (const box of boxes(id)) dirty.push(halo(box));
    // A pinned page has the playhead only while it is on that page; leaving, it is wiped.
    const x = measure && measure.page === page ? playheadX(measure, tick) : null;
    // Where the line stands, for the stage that draws it itself: on the paper, above a turn's edge.
    const strip =
      measure && x !== null
        ? { x: x - 0.5, y: measure.top, w: 1, h: measure.bottom - measure.top }
        : null;
    this.line = strip && seen(strip) ? strip : null;
    const painted = this.paints;
    const left = painted && x === null && this.pin !== undefined && this.playhead !== null;
    if (left) dirty.push(widen(this.playhead!));
    const moved =
      painted &&
      x !== null &&
      measure &&
      (this.playhead === null ||
        Math.abs(this.playhead.x + 1 - x) > 0.25 ||
        this.playhead.y !== measure.top);
    if (moved && this.playhead) dirty.push(widen(this.playhead));
    if (dirty.length === 0 && !moved) return false;
    // Put back what changed — the playhead's old strip among it — then draw
    // the lit heads and words again inside those regions only, and the playhead.
    for (const rect of dirty) {
      this.restore(rect);
      this.mark(rect);
    }
    if (left) this.playhead = null;
    for (const band of this.bands) this.shade(band);
    this.lit = want;
    this.words = words;
    if (dirty.length) {
      this.ctx?.save();
      this.clipTo(dirty);
      for (const id of want) {
        for (const box of boxes(id)) {
          if (dirty.some((d) => overlaps(d, halo(box)))) this.drawHead(box);
        }
      }
      for (const [i, state] of words) {
        const box = this.engraved.syllables[i]!;
        if (dirty.some((d) => overlaps(d, wordRect(box)))) this.drawSyllable(box, state);
      }
      this.ctx?.restore();
    }
    if (painted && measure && x !== null) {
      const cut = this.playhead !== null && dirty.some((d) => overlaps(d, widen(this.playhead!)));
      if (moved || cut || this.playhead === null) {
        this.playhead = this.drawPlayhead(measure, x);
        this.mark(this.playhead);
      }
    }
    return true;
  }
}

/** A head's box with its halo. */
const halo = (box: HeadBox): Rect => ({
  x: box.x - 3,
  y: box.y - 2,
  w: box.w + 6,
  h: box.h + 4,
});
const widen = (r: Rect): Rect => ({ x: r.x - 1, y: r.y, w: r.w + 2, h: r.h });
/** A syllable's box with its halo. */
const wordRect = (box: SyllableBox): Rect => ({
  x: box.x - 2,
  y: box.y - 2,
  w: box.w + 4,
  h: box.h + 4,
});
const overlaps = (a: Rect, b: Rect) =>
  a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
