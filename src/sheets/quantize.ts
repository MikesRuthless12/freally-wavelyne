/**
 * Display quantisation (PRD FR-025): a part's exact, humanised notes as the
 * events a sheet engraves — measure by measure, each event a chord, a single
 * note or a rest, with the note ids it shows so a highlight can find it.
 *
 * - Onsets go to the nearest sixteenth (240 ticks), unless at least 60 % of a
 *   beat's onsets fit the eighth-note triplet grid (320 ticks) better.
 * - A duration snaps to the grid and stops at the next onset of the staff (one
 *   voice per staff).
 * - Notes are split at bar lines and beats and tied across, dotted where a
 *   dotted value is exact, and a half or whole never crosses the middle of a
 *   bar of four; rests fill the gaps.
 * - Notes struck together are one chord.
 *
 * ⛔ **For the eye only.** Playback, the hands and the drag always use the
 * exact notes; this never changes one.
 *
 * ⛔⛔ **Wavelyne's metre map — Phase M4, TASK-391.** Carried from Freally Handscore's
 * `src/sheets/quantize.ts` at `7949472`, whose song had one metre: there a beat was a multiple of
 * the beat from tick 0. Here each bar brings its own metre ([`BarLine`], `metre.ts`), and every
 * beat is counted from its own bar's start — the same beats wherever one metre runs, so a
 * one-metre song quantises exactly as Handscore's did, and a 7/8 bar after a 4/4 one is beaten in
 * eighths from its own bar line.
 */

import type { PlayedNote } from '../bindings/score';
import { PPQ } from '../score/state/transport';
import { barIndexAt, type BarLine, type Sig } from './metre';

/** The note values a sheet draws, in ticks at PPQ 960. */
const SIXTEENTH = PPQ / 4;
const TRIPLET = PPQ / 3;

/** One key of an event, and the notes it stands for. */
export interface QKey {
  pitch: number;
  ids: number[];
}

/** VexFlow's names for the durations. */
export type Value = 'w' | 'h' | 'q' | '8' | '16';

export interface NotationEvent {
  /** Where it starts, quantised, from the arrangement's start. */
  tick: number;
  dur: number;
  /** Empty is a rest. */
  keys: QKey[];
  value: Value;
  dots: 0 | 1;
  /** One of a beat's eighth-note triplets. */
  triplet: boolean;
  /** Tied on to the next event (the same keys). */
  tie: boolean;
}

export interface Measure {
  index: number;
  start: number;
  /** Ticks in this bar. */
  length: number;
  events: NotationEvent[];
}

/** A plain value: its ticks, name and dots. */
const PLAIN: [number, Value, 0 | 1][] = [
  [3840, 'w', 0],
  [2880, 'h', 1],
  [1920, 'h', 0],
  [1440, 'q', 1],
  [960, 'q', 0],
  [720, '8', 1],
  [480, '8', 0],
  [240, '16', 0],
];

/** The bar's grouping: a beat, or a dotted quarter in 6/8, 9/8 and 12/8. */
export function beatOf(timeSig: Sig): number {
  const [num, den] = timeSig;
  const beat = (PPQ * 4) / den;
  return den === 8 && num % 3 === 0 && num > 3 ? beat * 3 : beat;
}

/**
 * ⛔ The beat grid over a sheet's bars: where the beat a tick falls in starts, and how long it
 * is — counted from the start of the tick's own bar, in that bar's metre.
 */
class Beats {
  constructor(private readonly bars: readonly BarLine[]) {}

  /** The bar `t` falls in. */
  bar(t: number): BarLine {
    return this.bars[barIndexAt(this.bars, t)]!;
  }

  /** The beat `t` falls in: its start and its length. */
  at(t: number): { start: number; beat: number } {
    const bar = this.bar(t);
    const beat = beatOf(bar.sig);
    return { start: bar.start + Math.floor((t - bar.start) / beat) * beat, beat };
  }
}

/**
 * Which beats of the song are triplet beats (60 % of their onsets fit 320 better than 240), by
 * the tick each starts on — only a beat a quarter long can be one.
 */
function tripletBeats(starts: number[], beats: Beats, loop: number): Set<number> {
  const out = new Set<number>();
  const byBeat = new Map<number, number[]>();
  for (const s of starts) {
    const { start, beat } = beats.at(s);
    if (beat !== PPQ) continue;
    byBeat.set(start, [...(byBeat.get(start) ?? []), s]);
  }
  for (const [b, list] of byBeat) {
    if (b >= loop) continue;
    const err = (t: number, g: number) => Math.abs(t - Math.round(t / g) * g);
    // A downbeat fits both grids and counts for neither.
    const better = list.filter((s) => err(s - b, TRIPLET) < err(s - b, SIXTEENTH)).length;
    const counted = list.filter((s) => err(s - b, TRIPLET) !== err(s - b, SIXTEENTH));
    if (counted.length > 0 && better / counted.length >= 0.6) out.add(b);
  }
  return out;
}

/** `t` on the grid of the beat it falls in. */
function snap(t: number, beats: Beats, triplets: Set<number>): number {
  const { start } = beats.at(t);
  const grid = triplets.has(start) ? TRIPLET : SIXTEENTH;
  return start + Math.round((t - start) / grid) * grid;
}

/** Split `[start, end)` of one bar into values a sheet can draw. */
function pieces(
  start: number,
  end: number,
  bar: { start: number; length: number },
  beats: Beats,
  triplets: Set<number>,
  isRest: boolean,
): { tick: number; dur: number; value: Value; dots: 0 | 1; triplet: boolean }[] {
  const out: { tick: number; dur: number; value: Value; dots: 0 | 1; triplet: boolean }[] = [];
  // A whole bar's rest is one rest, whatever the metre.
  if (isRest && start === bar.start && end === bar.start + bar.length) {
    return [{ tick: start, dur: end - start, value: 'w', dots: 0, triplet: false }];
  }
  const middle = bar.length === 4 * PPQ ? bar.start + 2 * PPQ : null;
  let p = start;
  while (p < end) {
    const { start: beatStart, beat } = beats.at(p);
    const nextBeat = beatStart + beat;
    if (triplets.has(beatStart)) {
      // Within a triplet beat: eighth triplets, or a quarter triplet.
      const left = Math.min(end, nextBeat) - p;
      const dur = left >= 2 * TRIPLET && (p - beatStart) % TRIPLET === 0 ? 2 * TRIPLET : TRIPLET;
      const take = Math.min(dur, Math.max(TRIPLET, left));
      out.push({
        tick: p,
        dur: take,
        value: take === 2 * TRIPLET ? 'q' : '8',
        dots: 0,
        triplet: true,
      });
      p += take;
      continue;
    }
    const onBeat = (p - bar.start) % beat === 0;
    const choice = PLAIN.find(([ticks]) => {
      if (p + ticks > end || p + ticks > bar.start + bar.length) return false;
      if (ticks >= beat) {
        if (!onBeat) return false;
        // A long value never crosses the middle of a bar of four (but the whole).
        if (middle !== null && ticks !== 3840 && p < middle && p + ticks > middle) return false;
        // No long value runs into a triplet beat.
        for (let b = beatStart; b < p + ticks; b += beat) if (triplets.has(b)) return false;
        return true;
      }
      return p + ticks <= nextBeat;
    });
    if (!choice) {
      // Off the grid (a tail shorter than a sixteenth): a sixteenth.
      out.push({
        tick: p,
        dur: Math.min(SIXTEENTH, end - p),
        value: '16',
        dots: 0,
        triplet: false,
      });
      p += SIXTEENTH;
      continue;
    }
    const [ticks, value, dots] = choice;
    out.push({ tick: p, dur: ticks, value, dots, triplet: false });
    p += ticks;
  }
  return out;
}

/** `notes` (one part, sorted by start) as measures of events over a sheet's `bars` (`metre.ts`). */
export function quantize(
  notes: PlayedNote[],
  bars: readonly BarLine[],
  loopTicks: number,
): Measure[] {
  const beats = new Beats(bars);
  const triplets = tripletBeats(
    notes.map((n) => n.startTick),
    beats,
    loopTicks,
  );
  // Chords: notes whose onsets land on one grid point.
  const chords = new Map<number, { keys: Map<number, number[]>; end: number }>();
  for (const n of notes) {
    const at = Math.min(snap(n.startTick, beats, triplets), loopTicks - SIXTEENTH);
    const chord = chords.get(at) ?? { keys: new Map<number, number[]>(), end: at };
    chord.keys.set(n.pitch, [...(chord.keys.get(n.pitch) ?? []), n.id]);
    chord.end = Math.max(chord.end, snap(n.startTick + n.lenTicks, beats, triplets));
    chords.set(at, chord);
  }
  const onsets = [...chords.keys()].sort((a, b) => a - b);
  // The staff's segments: each chord up to its end or the next onset; rests between.
  type Segment = { start: number; end: number; keys: QKey[] };
  const segments: Segment[] = [];
  let cursor = 0;
  onsets.forEach((at, i) => {
    const chord = chords.get(at)!;
    const next = onsets[i + 1] ?? loopTicks;
    const unit = triplets.has(beats.at(at).start) ? TRIPLET : SIXTEENTH;
    const end = Math.min(next, loopTicks, Math.max(at + unit, chord.end));
    if (at > cursor) segments.push({ start: cursor, end: at, keys: [] });
    const keys = [...chord.keys.entries()]
      .sort((a, b) => a[0] - b[0])
      .map(([pitch, ids]) => ({ pitch, ids }));
    segments.push({ start: at, end, keys });
    cursor = end;
  });
  if (cursor < loopTicks) segments.push({ start: cursor, end: loopTicks, keys: [] });

  const measures: Measure[] = bars.map((bar, index) => ({
    index,
    start: bar.start,
    length: bar.length,
    events: [],
  }));
  for (const segment of segments) {
    let from = segment.start;
    while (from < segment.end) {
      const m = measures[barIndexAt(bars, from)]!;
      const to = Math.min(segment.end, m.start + m.length);
      const isRest = segment.keys.length === 0;
      const parts = pieces(from, to, m, beats, triplets, isRest);
      parts.forEach((piece, i) => {
        m.events.push({
          ...piece,
          keys: segment.keys,
          // Tied on to the next piece of the same note, across a beat or a bar line.
          tie: !isRest && (i < parts.length - 1 || to < segment.end),
        });
      });
      from = to;
    }
  }
  return measures;
}
