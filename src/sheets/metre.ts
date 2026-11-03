/**
 * ⛔⛔ **A SHEET'S BARS, ON WAVELYNE'S MAPS** — Phase M4, TASK-391 (PRD FR-105).
 *
 * Freally Handscore's song had one metre and one key, so its sheets counted equal bars from tick
 * 0. Wavelyne's project has a **time-signature map** and the sheets follow it ([`barsOf`]): ⛔
 * **the bar lines a producer sees on the ruler**, walked by the ruler's own walk
 * (`src/lib/bars.ts`' `barsBetween`) — and the key in force at each bar's start ([`keysOf`]).
 *
 * ⚠ **A mark off a bar line starts its metre at the next bar line**, as the ruler draws it: the
 * bar it falls in runs whole. (Phase M4's /simplify, REUSE#20: the sheet cut that bar short there,
 * so the sheet and the ruler disagreed on every bar after it. The arrangement snaps a mark to a bar
 * line, so this is a file's or a peer's edge.) Before the first mark, its metre — the ruler's and
 * the model's answer (`timeline::signature_at`).
 *
 * ⛔ **The sections are the markers** (`crates/wavelyne-app/src/score/grade.rs`' rule 2, the one
 * reading of them): each marker with a name opens a section at the bar line nearest it — half a
 * bar rounds later — that runs to the next, or to the sheet's end; of two in one bar the first
 * names it, and one at or past the end opens nothing ([`sectionsOf`]). Each is a rehearsal mark.
 */

import type { Marker } from '../bindings/Marker';
import type { TimeSigMark } from '../bindings/TimeSigMark';
import { FOUR_FOUR, barsBetween, ticksPerBar } from '../lib/bars';
import { lastAtOrBefore } from '../lib/sorted';
import type { KeyMark } from '../score/lib/bridge-types';
import { PPQ } from '../score/state/transport';
import { keySignature, type KeySignature } from './keysig';

/** A metre: `[numerator, denominator]`. */
export type Sig = readonly [number, number];

/** One bar of a sheet: where it starts (ticks from the song's start), how long it is, its metre. */
export interface BarLine {
  start: number;
  length: number;
  sig: Sig;
}

/** A section a sheet marks (a rehearsal mark): its first bar (from 0), its bars, its name. */
export interface SheetSection {
  startBar: number;
  bars: number;
  label: string;
}

/**
 * ⛔ **The most bars a sheet engraves** — four times what the bridge plans a track over
 * (`song::MAX_BARS`, 1,024 of the opening metre), so a song in 7/8 is never cut short, and a
 * hostile metre map (a thousand marks of 1/64) is still a bounded engraving.
 */
export const MAX_SHEET_BARS = 4096;

/** A mark a sheet can engrave: a whole positive numerator over a power of two up to 64. */
const engravable = (mark: TimeSigMark) =>
  Number.isInteger(mark.numerator) &&
  mark.numerator >= 1 &&
  mark.numerator <= 64 &&
  [1, 2, 4, 8, 16, 32, 64].includes(mark.denominator) &&
  Number.isFinite(mark.tick) &&
  mark.tick >= 0;

/**
 * ⛔ **The bars from tick 0 until `end` is inside one**, on `metres` (any order) — the ruler's bar
 * lines (`barsBetween`), each bar whole in the metre in force at its line. 4/4 with no map; at
 * least one bar; at most [`MAX_SHEET_BARS`].
 */
export function barsOf(metres: readonly TimeSigMark[], end: number): BarLine[] {
  // ⚠ Stable: of two marks on one tick the last one written governs, as the map keeps one.
  const marks = metres.filter(engravable).sort((a, b) => a.tick - b.tick);
  const map = marks.length ? marks : [FOUR_FOUR];
  const lines = barsBetween(0, Math.max(1, end), PPQ, map, MAX_SHEET_BARS);
  let at = 0;
  return lines.map(({ tick }) => {
    // The mark in force at the line (before the first, the first): the last at or before it.
    while (at + 1 < map.length && map[at + 1]!.tick <= tick) at += 1;
    const mark = map[at]!;
    return { start: tick, length: ticksPerBar(mark, PPQ), sig: [mark.numerator, mark.denominator] };
  });
}

/** The bar `tick` falls in (the last for a tick past the end, the first before the start). */
export const barIndexAt = (bars: readonly { start: number }[], tick: number): number =>
  Math.max(
    0,
    lastAtOrBefore(bars, tick, (bar) => bar.start),
  );

/** The ticks the bars span. */
export const spanOf = (bars: readonly BarLine[]) => {
  const last = bars[bars.length - 1];
  return last ? last.start + last.length : 0;
};

/** C major: the key a project with no key map is written in. */
const C_MAJOR: KeyMark = { tick: 0, root: 0, scale: 'major' };

/** ⛔ The key each bar is written in: the mark in force at its start (a mark mid-bar, the next). */
export function keysOf(keys: readonly KeyMark[], bars: readonly BarLine[]): KeySignature[] {
  const marks = keys
    .filter((mark) => Number.isFinite(mark.tick))
    .slice()
    .sort((a, b) => a.tick - b.tick);
  let at = 0;
  let current = marks[0] && marks[0].tick <= 0 ? marks[0] : C_MAJOR;
  return bars.map((bar) => {
    while (at < marks.length && marks[at]!.tick <= bar.start) {
      current = marks[at]!;
      at += 1;
    }
    return keySignature(((current.root % 12) + 12) % 12, current.scale);
  });
}

/**
 * ⛔ **The sections `markers` open on `bars`** — `grade.rs`' rule 2, on the metre map: each named
 * marker at the bar line nearest it (half a bar rounds later), to the next or the end.
 */
export function sectionsOf(markers: readonly Marker[], bars: readonly BarLine[]): SheetSection[] {
  const opens: { bar: number; label: string }[] = [];
  // ⚠ Stable, so two markers on one tick keep their order.
  const sorted = markers
    .map((marker, i) => ({ marker, i }))
    .sort((a, b) => a.marker.tick - b.marker.tick || a.i - b.i)
    .map(({ marker }) => marker);
  for (const marker of sorted) {
    const label = marker.name.trim();
    if (label === '' || !Number.isFinite(marker.tick)) continue;
    const index = barIndexAt(bars, marker.tick);
    const bar = bars[index]!;
    const at = marker.tick - bar.start >= bar.length / 2 ? index + 1 : index;
    if (at >= bars.length || marker.tick >= spanOf(bars)) continue;
    if (opens.at(-1)?.bar === at) continue;
    opens.push({ bar: at, label });
  }
  return opens.map((open, i) => ({
    startBar: open.bar,
    bars: (opens[i + 1]?.bar ?? bars.length) - open.bar,
    label: open.label,
  }));
}
