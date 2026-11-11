/**
 * ⛔⛔ **THE GRID SHOWS THE SNAP, AND THE BAR IS THE METRE'S** — TASK-437F (the owner,
 * 2026-11-04: *"when you switch between note sizes, then the piano roll should have grids
 * that show that"*).
 *
 * A pure plan of the lines the roll draws between two source ticks:
 * - **bars**, from the time signature map in force at each one — a 3/4 bar is three
 *   beats and a 7/8 bar seven eighths, never `ppq * 4` — counted as the song counts them
 *   (`barsBetween`): a signature marked mid-bar starts at the next bar line;
 * - **beats**, the signature's own (a 6/8 beat is an eighth);
 * - **the snap's steps**, counted from each bar's start (so triplets come out as
 *   triplets), drawn wherever they are 6 px apart or more;
 * - **shades**: alternate bars, or alternate beats once a beat is wide.
 *
 * ⚠ The roll edits a SOURCE: its tick 0 sits at song tick `offset` (the clip's start
 * less its window's), and the map is the song's, so each mark is moved by it.
 */

/** A time signature mark, as `ArrangementView.timeSigMap` gives one. */
export interface Signature {
  readonly tick: number;
  readonly numerator: number;
  readonly denominator: number;
}

export type LineKind = 'bar' | 'beat' | 'step';

export interface GridLine {
  readonly tick: number;
  readonly kind: LineKind;
}

export interface Shade {
  readonly from: number;
  readonly to: number;
}

/** Steps closer than this are not drawn (the owner's *"grids that show that"*, readable). */
export const STEP_MIN_PX = 6;
/** Beats closer than this are not drawn. */
const BEAT_MIN_PX = 3;
/** From this width a beat, alternate beats are shaded rather than alternate bars. */
const SHADE_BEATS_PX = 96;
/** A safety bound on how many lines one frame may plan. */
const MAX_LINES = 20_000;

/** ⛔ One metre's run of whole bars, in SONG ticks. */
interface Span {
  /** Where its first bar starts. ⚠ The first span reaches back before the song's start too. */
  readonly begins: number;
  /** Where its bars end — the next span's start — or `Infinity` for the last. */
  readonly ends: number;
  readonly beat: number;
  readonly bar: number;
  /** How many bars the song counts before it. */
  readonly before: number;
}

/**
 * ⛔⛔ R3-3 / R3-8 (488.2): **WHERE EACH METRE'S BARS BEGIN, IN SONG TICKS, AS THE SONG COUNTS
 * THEM** (`lib/bars.ts` `barsBetween`, `smf_import::bar_line_at_or_after`): the first mark's
 * metre from the song's start, and a mark that falls mid-bar taking over at the NEXT bar line —
 * the bar in progress finishes. ▶ Counted from the mark itself, the roll's bars parted from the
 * arrangement's at the first mark off a bar line, and its ruler numbered one bar twice.
 * ⚠ The ONE walk the grid ([[gridOf]]) and its snap ([[barAt]], [[stepCell]]) share, so the
 * snap can never land off the lines drawn — R3-8, where it did.
 */
function spansOf(signatures: readonly Signature[], ppq: number): Span[] {
  const marks = signatures.length > 0 ? signatures : [{ tick: 0, numerator: 4, denominator: 4 }];
  const spans: Span[] = [];
  let begins = 0;
  let bars = 0;
  for (let i = 0; i < marks.length; i += 1) {
    const mark = marks[i];
    if (mark === undefined) continue;
    const beat = (ppq * 4) / Math.max(1, mark.denominator);
    const bar = beat * Math.max(1, mark.numerator);
    if (!(bar > 0)) continue;
    const next = marks[i + 1];
    const ends =
      next === undefined
        ? Number.POSITIVE_INFINITY
        : begins + Math.ceil(Math.max(0, next.tick - begins) / bar) * bar;
    spans.push({ begins, ends, beat, bar, before: bars });
    if (Number.isFinite(ends)) bars += Math.round((ends - begins) / bar);
    begins = ends;
  }
  return spans;
}

/** ⛔ The span a song tick is in — the first for a tick before the song's start. */
function spanAt(spans: readonly Span[], tick: number): Span | undefined {
  return spans.find((span) => tick < span.ends && span.ends > span.begins) ?? spans.at(-1);
}

/**
 * ⛔⛔ R3-8 (488.2): **THE BAR THE GRID DRAWS AROUND A SONG TICK** — `from` its line, `to` the
 * next. ⚠ Song ticks in, song ticks out; a 4/4 bar from the song's start with no map.
 */
export function barAt(
  tick: number,
  ppq: number,
  signatures: readonly Signature[],
): { from: number; to: number } {
  const span = spanAt(spansOf(signatures, ppq), tick);
  if (span === undefined) {
    // ⚠ Only with no bar at all (a ppq of nothing, from a file): one tick, never a ÷0.
    const bar = Math.max(1, ppq * 4);
    const from = Math.floor(tick / bar) * bar;
    return { from, to: from + bar };
  }
  const from = span.begins + Math.floor((tick - span.begins) / span.bar) * span.bar;
  return { from, to: from + span.bar };
}

/**
 * ⛔⛔ R3-8 (488.2): **THE CELL BETWEEN TWO OF THE GRID'S LINES AROUND A SONG TICK** — the snap's
 * steps counted from the bar's start (as [[gridOf]] draws them), the last cut short at the next
 * bar line. A note snaps to one of its two edges; a paint stroke fills it. ⚠ `step` of 0 or
 * less: the whole bar.
 */
export function stepCell(
  tick: number,
  step: number,
  ppq: number,
  signatures: readonly Signature[],
): { from: number; to: number } {
  const bar = barAt(tick, ppq, signatures);
  if (!(step > 0)) return bar;
  const from = bar.from + Math.floor((tick - bar.from) / step) * step;
  return { from, to: Math.min(from + step, bar.to) };
}

export function gridOf({
  firstTick,
  lastTick,
  ppq,
  step,
  pixelsPerTick,
  signatures,
  offset,
}: {
  readonly firstTick: number;
  readonly lastTick: number;
  readonly ppq: number;
  /** The snap's step in ticks; 0 when snapping is off. */
  readonly step: number;
  readonly pixelsPerTick: number;
  readonly signatures: readonly Signature[];
  /** The song tick the source's tick 0 sits at. */
  readonly offset: number;
}): { lines: GridLine[]; shades: Shade[] } {
  const lines: GridLine[] = [];
  const shades: Shade[] = [];

  // ⚠ Each metre's span ([[spansOf]]), moved to SOURCE ticks. `before` counts the bars before
  // each span, so the shading alternates across a change of metre too.
  const spans = spansOf(signatures, ppq);
  for (let i = 0; i < spans.length; i += 1) {
    const span = spans[i];
    if (span === undefined) continue;
    const { beat, bar, before } = span;
    const from = span.begins - offset;
    const to = span.ends - offset;
    // ⛔ R3-8: the FIRST span reaches back before the song's start (a clip whose window begins
    // before it), as its snap ([[barAt]]) does — so it is never "after" the view.
    const first = i === 0;
    if (to <= from || to <= firstTick || (!first && from > lastTick)) continue;

    // The first bar of this span at or before `firstTick` — counted from `from`, which may
    // lie before the source's start (or, for the first span, after it).
    const reach = first ? firstTick - from : Math.max(0, firstTick - from);
    let barStart = from + Math.floor(reach / bar) * bar;
    let index = before + Math.round((barStart - from) / bar);
    const beatsShaded = beat * pixelsPerTick >= SHADE_BEATS_PX;
    for (; barStart <= lastTick && barStart < to; barStart += bar, index += 1) {
      if (lines.length > MAX_LINES) return { lines, shades };
      if (barStart >= firstTick) lines.push({ tick: barStart, kind: 'bar' });
      const barEnd = Math.min(barStart + bar, to);
      // ⚠ An odd bar, counted on before the song's start too (−1 is odd).
      const odd = ((index % 2) + 2) % 2 === 1;
      if (!beatsShaded && odd && barEnd > firstTick && barStart < lastTick) {
        shades.push({ from: barStart, to: barEnd });
      }
      if (beat * pixelsPerTick >= BEAT_MIN_PX) {
        for (let b = 1; barStart + b * beat < barEnd; b += 1) {
          const tick = barStart + b * beat;
          if (tick >= firstTick && tick <= lastTick) lines.push({ tick, kind: 'beat' });
          if (beatsShaded && b % 2 === 1 && tick < lastTick && tick + beat > firstTick) {
            shades.push({ from: tick, to: Math.min(tick + beat, barEnd) });
          }
        }
      }
      if (step > 0 && step * pixelsPerTick >= STEP_MIN_PX) {
        for (let s = step; barStart + s < barEnd - 0.5; s += step) {
          const tick = barStart + s;
          // ⚠ A step that lands on a beat is the beat's line.
          if (Math.abs(s / beat - Math.round(s / beat)) < 1e-6) continue;
          if (tick >= firstTick && tick <= lastTick)
            lines.push({ tick: Math.round(tick), kind: 'step' });
        }
      }
    }
  }
  return { lines, shades };
}
