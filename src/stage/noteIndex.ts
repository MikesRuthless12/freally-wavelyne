/**
 * Which notes sound when (roadmap TASK-026): every note kept per key, sorted by
 * start, so "what is this key doing at time t" is a binary search, not a scan.
 * Times are milliseconds. A key struck again before it has been up for
 * `RESTRIKE_GAP_MS` has the earlier note's end brought forward (PRD FR-011:
 * the gap is borrowed from the earlier note's length), so every repeat is seen.
 */

import type { Arrangement, HandPlan } from '../bindings/score';
import { msPerTick } from '../score/state/transport';
import { HIGHEST, LOWEST, RESTRIKE_GAP_MS, pressAt, type KeyNote } from './pianos/keys';

export interface IndexedNote extends KeyNote {
  pitch: number;
}

/**
 * The index of the last of `items` (sorted by `at`) at or before `t`, or −1
 * when none is.
 */
export function lastAtOrBefore<T>(items: readonly T[], t: number, at: (item: T) => number): number {
  if (items.length === 0 || at(items[0]!) > t) return -1;
  let lo = 0;
  let hi = items.length - 1;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (at(items[mid]!) <= t) lo = mid;
    else hi = mid - 1;
  }
  return lo;
}

/**
 * A song's played notes as the keys see them: in ms on its clock, each with its part — the
 * notes the hands play and, given the `arrangement`, those no hand can reach in time
 * (`unreachable`, TASK-101), whose keys go down on their own.
 */
export function songIndex(plan: HandPlan, bpm: number, arrangement?: Arrangement): NoteIndex {
  const ms = msPerTick(bpm);
  const unreachable = new Set(plan.unreachable);
  const alone = unreachable.size
    ? (arrangement?.parts ?? []).flatMap((part) =>
        part.notes
          .filter((n) => unreachable.has(n.id))
          .map((n) => ({
            pitch: n.pitch,
            start: n.startTick * ms,
            end: (n.startTick + n.lenTicks) * ms,
            velocity: n.vel,
            part: part.kind,
          })),
      )
    : [];
  return new NoteIndex([
    ...plan.events.map((e) => ({
      pitch: e.pitch,
      start: e.startTick * ms,
      end: (e.startTick + e.lenTicks) * ms,
      velocity: e.vel,
      part: e.part,
    })),
    ...alone,
  ]);
}

export class NoteIndex {
  private readonly byKey = new Map<number, KeyNote[]>();

  constructor(notes: readonly IndexedNote[] = []) {
    for (const note of [...notes].sort((a, b) => a.start - b.start)) this.add(note);
  }

  /** Add a note, in start order for its key (a live note's `end` is Infinity until `release`). */
  add(note: IndexedNote): void {
    const list = this.byKey.get(note.pitch) ?? [];
    const prev = list.at(-1);
    if (prev && prev.end > note.start - RESTRIKE_GAP_MS) {
      // Borrowed from the earlier note, never pushed before its own start.
      prev.end = Math.max(prev.start, note.start - RESTRIKE_GAP_MS);
    }
    list.push({ start: note.start, end: note.end, velocity: note.velocity, part: note.part });
    this.byKey.set(note.pitch, list);
  }

  /** Whether no note was ever added. */
  get empty(): boolean {
    return this.byKey.size === 0;
  }

  /** End `pitch`'s held note at `time` (a live note-off). */
  release(pitch: number, time: number): void {
    const last = this.byKey.get(pitch)?.at(-1);
    if (last && last.end === Infinity) last.end = Math.max(last.start, time);
  }

  /** The note that governs `pitch` at `time`: the last one to have started. */
  noteAt(pitch: number, time: number): KeyNote | null {
    const list = this.byKey.get(pitch);
    if (!list) return null;
    const at = lastAtOrBefore(list, time, (note) => note.start);
    return at < 0 ? null : list[at]!;
  }

  /** How far down `pitch`'s key is at `time` (0–1). */
  press(pitch: number, time: number): number {
    const note = this.noteAt(pitch, time);
    return note ? pressAt(note, time) : 0;
  }

  /** Every key whose note is held at `time`, low to high. */
  sounding(time: number): number[] {
    const out: number[] = [];
    for (let pitch = LOWEST; pitch <= HIGHEST; pitch++) {
      const note = this.noteAt(pitch, time);
      if (note && time < note.end) out.push(pitch);
    }
    return out;
  }
}
