/**
 * A guitar's song on the stage (PRD FR-060, FR-064, FR-065, FR-067; roadmap TASK-079–081,
 * TASK-314): the plan's fretting and picking timed once, when the song is set — what each finger
 * of the fretting hand holds and from when to when, what each string is doing, where the picking
 * hand strikes — so the hands, the strings and the dots all read the one timeline, each a pure
 * function of the moment.
 *
 * - **A note is pressed from the moment its finger lands to the moment it lets go** (owner
 *   instruction 79): a finger lands 60–120 ms before its note (a quarter of the time it had,
 *   held to that), a hammer-on at its note's very onset; it lets go with its note — a little
 *   sooner only where the same finger has to be somewhere else at once (a chord change with no
 *   gap: at most `RELEASE_EARLY_MS`, never more than a quarter of the note). The strings read
 *   this, so they are pressed the same with the hands shown or hidden.
 * - **A slide's fingertip stays down and crosses each wire on the tick its semitone sounds**
 *   (`FretEvent.steps`, the one timing the sound and the stage share) — an 808 glide's too
 *   (`slideTo`): plucked once, its finger carried along the string after the onset.
 * - **A bass's hand plays 1-2-4 low on the neck** (the upright everywhere): the hand's position
 *   is inferred from each note's finger as the core infers it (`positionOf`).
 * - **A ghost note's finger lies on its string without pressing it**: the string is not
 *   stopped, and its swing is a muted one's.
 * - **A fretless neck is stopped at the fingertip**, on the board at the 12-TET place itself
 *   (`fretX(n)`), with no wire to stand behind.
 * - **A string rings from its own stroke's onset** (`StrokeEvent.offsets`: a strum's strings
 *   8–25 ms apart), a legato note from its onset (no stroke), until its note ends.
 *
 * Times are ms on the song's clock; the loop's notes and strokes are kept a pass either side, so
 * its seam is a moment like any other.
 */

import * as THREE from 'three';

import type { StageSong } from '../input';
import type { FretEvent, StrokeEvent } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import { inLoop } from '../drums/motion';
import { lastAtOrBefore } from '../noteIndex';
import { NECKS, boardEnd, fretX, type Neck, type NeckId } from './layout';

/** How a note is fretted: picked, hammered on, pulled off, slid into, or a ghost (not pressed). */
export type FretTechnique = 'pick' | 'hammer' | 'pull' | 'slide' | 'ghost';

/** One note on the neck, timed (ms on the song's clock). */
export interface GuitarNote {
  id: number;
  string: number;
  /** 0 is the open string. */
  fret: number;
  /** 1 index … 4 little; 0 open; 5 the thumb over the neck. */
  finger: number;
  barreTo: number | null;
  technique: FretTechnique;
  slideFrom: number | null;
  /** An 808 glide's fret: plucked at `fret`, its finger then carried there (its `steps`). */
  glideTo: number | null;
  /** The note as written (the sound's): its onset and its end. */
  on: number;
  off: number;
  vel: number;
  /** When its string is set ringing: its own stroke's onset, or its own for a legato note. */
  struck: number;
  /** A slide's (or a glide's) wire crossings (ms), in the order crossed. */
  steps: number[];
}

/** A fingertip's place along the string at a moment (a slide's path), mm from the nut. */
export interface PathPoint {
  at: number;
  x: number;
}

/** One press of a finger: the notes it holds at one place, from its landing to its letting go. */
export interface Hold {
  finger: number;
  /** The strings it presses (a barre's: every one from its lowest to `barreTo`). */
  strings: number[];
  /** The string its tip presses (a barre's lowest: the finger lies across the rest). */
  tipString: number;
  /** Where it ends up (a slide's: the fret slid to). */
  fret: number;
  /** When it lands, when its first note sounds, when it lets go. */
  from: number;
  on: number;
  to: number;
  technique: FretTechnique;
  /** An 808 glide's: the fret its finger is carried to along `path` while it holds; or none. */
  glideTo: number | null;
  /** A slide's or a glide's path (empty: the tip stays behind `fret`'s wire). */
  path: PathPoint[];
  notes: GuitarNote[];
}

/** One stroke of the picking hand, timed. */
export interface TimedStroke {
  at: number;
  strings: number[];
  /** When each of `strings` sounds (ms), in strike order. */
  hits: number[];
  /**
   * A pick's "down" or "up"; a finger's "rest" or "free" stroke; a bass's "rake" (the finger
   * carried on to the next lower string), "slap" (the side of the thumb), "pop" (a finger hooked
   * under its string) or "ghost" (struck as its string's hand strikes, a dead thud).
   */
  direction: 'down' | 'up' | 'rest' | 'free' | 'rake' | 'slap' | 'pop' | 'ghost';
  /** "pick", or the finger that plucks: "p" "i" "m" "a". */
  by: string;
  vel: number;
  notes: number[];
}

/** A guitar's song: its notes, each finger's holds, the strokes, the hand's positions. */
export interface GuitarSong {
  neck: NeckId;
  /** Palm-muted (the muted guitar; the distortion guitar's chugs): every string barely moves. */
  muted: boolean;
  loopMs: number;
  /** Every note, sorted by onset (the loop's, and a pass either side). */
  notes: GuitarNote[];
  /** Each string's notes, sorted by when they are struck. */
  byString: GuitarNote[][];
  /** Each finger's holds (1–4, and 5 the thumb over the neck), sorted by landing. */
  holds: Record<number, Hold[]>;
  /** Every hold, sorted by landing. */
  allHolds: Hold[];
  /** Each string's holds, sorted by landing. */
  holdsOn: Hold[][];
  /** Each string's longest hold, and the longest note (ms): how far back a moment's are. */
  holdReach: number[];
  noteReach: number;
  /** The picking hand's strokes, sorted. */
  strokes: TimedStroke[];
  /** Each string's pops' onsets (ms), sorted: a finger pulls it up before each. */
  popsOn: number[][];
  /** The fretting hand's positions: from `at`, its index finger over fret `fret`. */
  positions: { at: number; fret: number; holds: Hold[] }[];
  /** Its grips: the holds landing together, each in a position. */
  grips: { at: number; fret: number; holds: Hold[] }[];
}

/** A finger lands this long before its note: a quarter of the time it has, held to 60–120 ms. */
export const LEAD_MS = { least: 60, most: 120, share: 0.25 } as const;
/** The least time a finger takes to lift, travel and land somewhere else (ms). */
export const TRAVEL_MS = 70;
/** How much sooner a finger may let go to be somewhere else at once (ms; and of its note). */
export const RELEASE_EARLY_MS = 60;
const RELEASE_EARLY_SHARE = 0.25;
/** A finger keeps down through a repeat of its note at the same place this close (beats). */
const KEEP_BEATS = 0.5;
/** A slide's fingertip settles behind its new wire this fast after the last crossing (ms most). */
const SLIDE_SETTLE_MS = 80;
/** A one-fret slide leaves its fret this long before its step (`SLIDE_MS_PER_FRET`, the core's). */
const SLIDE_MS_PER_FRET = 30;
/**
 * A pop (a bass's, slapping): the finger hooks under its string and pulls it this far up and
 * away from the board (mm) over this long (ms), letting it go on the onset.
 */
export const POP = { mm: 3, ms: 70 } as const;

/** How far a popping finger has pulled its string up at `t` (mm), for a pop at `at`: up over
 * `POP.ms` to the onset — the finger's and the string's one ramp. */
export const popPull = (at: number, t: number) =>
  POP.mm * THREE.MathUtils.smootherstep((t - (at - POP.ms)) / POP.ms, 0, 1);
/** Notes this close (ms) are one grip's: a chord's, a barre's. */
const TOGETHER_MS = 2;
/** Fingers landing this close (ms) are one grip, the hand in one position for them. */
const GRIP_MS = 80;

/**
 * How far behind wire `fret` a fingertip presses (mm): a third of the fret, 8 mm at most — none
 * on a fretless neck, stopped at the place itself.
 */
export function pressBack(neck: Neck, fret: number): number {
  if (neck.wire === null) return 0;
  const wire = fretX(neck.scaleMm, fret);
  const before = fret > 1 ? fretX(neck.scaleMm, fret - 1) : 0;
  return Math.min(8, (wire - before) / 3);
}

/** Where a fingertip presses for `fret` along the string (mm from the nut). */
export function pressX(neck: Neck, fret: number): number {
  return fretX(neck.scaleMm, fret) - pressBack(neck, fret);
}

/** The wire a fingertip at `x` presses its string onto: the first at or beyond it (0: none). */
export function wireAhead(neck: Neck, x: number): number {
  for (let n = 1; n <= neck.frets; n++) if (fretX(neck.scaleMm, n) >= x - 1e-6) return n;
  return 0;
}

/**
 * The fret a fingertip at `x` sounds: the wire ahead of it — or, on a fretless neck, the nearest
 * 12-TET place, as far as the board reaches (0: at the nut, or off the board's end).
 */
export function stopAt(neck: Neck, x: number): number {
  if (neck.wire !== null) return wireAhead(neck, x);
  const L = neck.scaleMm;
  if (x <= 0 || x > boardEnd(neck)) return 0;
  return Math.max(1, Math.round(12 * Math.log2(L / (L - x))));
}

/**
 * Where a fingertip moving between fret `w` and fret `w + 1` changes the note (mm from the nut):
 * wire `w` — on a fretless neck, halfway between the two places.
 */
export function crossX(neck: Neck, w: number): number {
  const at = fretX(neck.scaleMm, w);
  return neck.wire === null ? (at + fretX(neck.scaleMm, w + 1)) / 2 : at;
}

/**
 * Below the index finger at this fret a bass's hand plays 1-2-4 — the index, the middle and the
 * little finger a fret apart, the ring beside the little — and from it one finger a fret; the
 * upright plays 1-2-4 all the way (Simandl). The core's own rule (`core/src/frets/bass.rs`,
 * `Reach::index_fret`); the guitars play one finger a fret.
 */
const ONE_TWO_FOUR_BELOW: Partial<Record<NeckId, number>> = {
  pluckBass: 5,
  pluckBass5: 5,
  uprightBass: Infinity,
};
/** In 1-2-4, how many frets below each finger's (1 index … 4 little) the index lies. */
const ONE_TWO_FOUR = [0, 0, 1, 2, 2];

/** Whether neck `id`'s hand plays 1-2-4 with its index finger over fret `fret` one finger a fret. */
export const oneTwoFour = (id: NeckId, fret: number) => fret < (ONE_TWO_FOUR_BELOW[id] ?? 0);

/**
 * The index finger's fret for a note at `fret` played by `finger` on neck `id`: one finger a
 * fret, or — where that would put the hand low on a bass's neck — 1-2-4.
 */
export function positionOf(id: NeckId, fret: number, finger: number): number {
  const f = Math.min(4, Math.max(1, finger));
  const spread = oneTwoFour(id, fret - (f - 1)) ? ONE_TWO_FOUR[f] : f - 1;
  return Math.max(1, fret - spread!);
}

const asTechnique = (t: string): FretTechnique =>
  t === 'hammer' || t === 'pull' || t === 'slide' || t === 'ghost' ? t : 'pick';

const DIRECTIONS: readonly string[] = [
  'down',
  'up',
  'rest',
  'free',
  'rake',
  'slap',
  'pop',
  'ghost',
];
const asDirection = (d: string): TimedStroke['direction'] =>
  DIRECTIONS.includes(d) ? (d as TimedStroke['direction']) : 'down';

/**
 * How a guitar is palm-muted: the muted guitar all through (its spec's own technique), the
 * distortion guitar its Chords — its chugs, the core's palm-mute picking (TASK-374) — and the
 * rest never.
 */
export type PalmMute = 'all' | 'chords' | 'none';

/** How `card`'s guitar is palm-muted. */
export function palmMuteOf(card: {
  asset: string;
  fretted: { defaultTechnique: string } | null;
}): PalmMute {
  if (card.fretted?.defaultTechnique === 'palmMute') return 'all';
  return card.asset === 'distortion' ? 'chords' : 'none';
}

/** Whether `loaded`'s plan is played palm-muted on a guitar muted `mute`: all, or its Chords. */
export function palmMuted(mute: PalmMute, loaded: StageSong | null): boolean {
  if (mute !== 'chords') return mute === 'all';
  const chords = loaded?.arrangement.parts.find((p) => p.kind === 'chords');
  if (!chords) return false;
  const ids = new Set(chords.notes.map((n) => n.id));
  return (loaded?.handPlan.frets ?? []).some((e) => ids.has(e.noteId));
}

/** `value` held between `lo` and `hi`. */
const clamp = (value: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, value));

/** The wires crossed going from fret `from` to fret `to`, in the order crossed. */
function wiresBetween(from: number, to: number): number[] {
  const wires: number[] = [];
  if (to > from) for (let w = from; w < to; w++) wires.push(w);
  else for (let w = from - 1; w >= to; w--) wires.push(w);
  return wires;
}

/**
 * A slide's path from fret `from` to fret `to`, each wire crossed at its time in `at`: from
 * behind its old wire, across each wire on its step, settling behind its new one (none without
 * a wire to cross). ⛔ The tip is on each wire exactly at that wire's step — on a fretless neck,
 * where the note changes (`crossX`).
 */
function slidePath(neck: Neck, from: number, to: number, at: number[]): PathPoint[] {
  const wires = wiresBetween(from, to);
  if (wires.length === 0 || at.length !== wires.length) return [];
  const per = at.length > 1 ? (at[at.length - 1]! - at[0]!) / (at.length - 1) : SLIDE_MS_PER_FRET;
  const start = from > 0 ? pressX(neck, from) : 0;
  const end = pressX(neck, to);
  const path: PathPoint[] = [{ at: at[0]! - per, x: start }];
  wires.forEach((w, i) => path.push({ at: at[i]!, x: crossX(neck, w) }));
  // On past the last wire at the slide's own pace, to rest behind the new one.
  const last = path[path.length - 1]!;
  const lastSpan = Math.abs(last.x - path[path.length - 2]!.x) || 1;
  const rest = Math.abs(end - last.x);
  const settle = Math.min(SLIDE_SETTLE_MS, Math.max(8, (per * rest) / lastSpan));
  path.push({ at: last.at + settle, x: end });
  return path;
}

/** A slide into `note` from fret `from`: each wire crossed on its step, the last on its onset. */
function slideInto(neck: Neck, note: GuitarNote, from: number): PathPoint[] {
  const count = wiresBetween(from, note.fret).length;
  // Without the plan's steps (an older plan): evenly, the last on the onset.
  const at =
    note.steps.length === count
      ? note.steps
      : Array.from({ length: count }, (_, i) => note.on - SLIDE_MS_PER_FRET * (count - 1 - i));
  return slidePath(neck, from, note.fret, at);
}

/**
 * An 808 glide's path: the finger stays on `note.fret` till its crossover and is carried along
 * the string to `note.glideTo`, crossing each wire on its step — the sound's own glide (without
 * the plan's steps: evenly over the note's second half).
 */
function glidePath(neck: Neck, note: GuitarNote): PathPoint[] {
  const to = note.glideTo!;
  const count = wiresBetween(note.fret, to).length;
  const half = (note.off - note.on) / 2;
  const at =
    note.steps.length === count
      ? note.steps
      : Array.from({ length: count }, (_, i) => note.on + half + (half * (i + 1)) / count);
  return slidePath(neck, note.fret, to, at);
}

/** The fingertip's x along its string at `t` on `hold` (mm from the nut). */
export function tipX(neck: Neck, hold: Hold, t: number): number {
  const path = hold.path;
  if (path.length === 0) return pressX(neck, hold.fret);
  if (t <= path[0]!.at) return path[0]!.x;
  const i = lastAtOrBefore(path, t, (p) => p.at);
  const a = path[i]!;
  const b = path[i + 1];
  if (!b) return a.x;
  return a.x + ((b.x - a.x) * (t - a.at)) / (b.at - a.at);
}

/**
 * The holds of `notes` played by one finger (sorted by onset): grouped, timed, let go. `all`:
 * every note of the song (an open string ringing under a finger is never barred).
 */
function holdsOf(notes: GuitarNote[], beatMs: number, all: GuitarNote[]): Hold[] {
  const holds: Hold[] = [];
  for (const note of notes) {
    const last = holds[holds.length - 1];
    // A barre's or a chord's notes on one finger at one fret together: one press.
    if (
      last &&
      note.technique !== 'slide' &&
      note.glideTo === null &&
      last.glideTo === null &&
      Math.abs(note.on - last.on) <= TOGETHER_MS &&
      note.fret === last.fret
    ) {
      last.notes.push(note);
      last.to = Math.max(last.to, note.off);
      continue;
    }
    holds.push({
      finger: note.finger,
      strings: [],
      tipString: note.string,
      fret: note.fret,
      from: note.on,
      on: note.on,
      to: note.off,
      technique: note.technique,
      glideTo: note.glideTo,
      path: [],
      notes: [note],
    });
  }
  for (const hold of holds) {
    const strings = new Set<number>();
    for (const n of hold.notes) {
      strings.add(n.string);
      if (n.barreTo !== null) {
        const lo = Math.min(n.string, n.barreTo);
        const hi = Math.max(n.string, n.barreTo);
        for (let s = lo; s <= hi; s++) strings.add(s);
      }
    }
    hold.strings = [...strings].sort((a, b) => a - b);
    hold.tipString = hold.strings[0]!;
  }
  // The same place again soon: the finger stays down through it. And a finger still holding
  // its fret on one string as it takes the same fret on another lies across both: a barre.
  const kept: Hold[] = [];
  for (const hold of holds) {
    const last = kept[kept.length - 1];
    const same = last?.strings.join() === hold.strings.join();
    const lo = last ? Math.min(last.strings[0]!, hold.strings[0]!) : 0;
    const hi = last ? Math.max(last.strings.at(-1)!, hold.strings.at(-1)!) : 0;
    // One finger at one fret, picked: the same press kept, or a barre (looked for only then) —
    // never across a glide, whose finger has gone on along its string.
    const kin =
      !!last &&
      hold.technique === 'pick' &&
      last.fret === hold.fret &&
      last.glideTo === null &&
      hold.glideTo === null;
    const across =
      kin &&
      !same &&
      hold.on < last.to &&
      // An open string ringing under it: the finger cannot lie across it.
      !all.some(
        (n) =>
          n.fret === 0 && n.string > lo && n.string < hi && n.on < hold.to && n.off > last.from,
      );
    if (kin && ((same && hold.on - last.to <= KEEP_BEATS * beatMs) || across)) {
      last.notes.push(...hold.notes);
      last.to = Math.max(last.to, hold.to);
      if (across) {
        last.strings = Array.from({ length: hi - lo + 1 }, (_, k) => lo + k);
        last.tipString = lo;
      }
      continue;
    }
    kept.push(hold);
  }
  // Each landing and letting go: the time between shared out.
  for (let i = 0; i < kept.length; i++) {
    const hold = kept[i]!;
    const before = kept[i - 1];
    const free = before ? before.to : -Infinity;
    if (hold.technique === 'hammer') {
      // A hammer-on lands on its note: the fall is the sound.
      hold.from = hold.on;
    } else {
      const gap = hold.on - free;
      const lead = clamp(gap * LEAD_MS.share, LEAD_MS.least, LEAD_MS.most);
      hold.from = hold.on - Math.max(0, Math.min(lead, gap - TRAVEL_MS));
    }
    if (before && hold.from - before.to < TRAVEL_MS && hold.technique !== 'slide') {
      // No time to get there: let the note before go a little sooner (a chord change) — a
      // glide's only once its finger has crossed its last wire on its step, as the sound does
      // (the plan has it arrive that much before its end).
      const arrived =
        before.glideTo === null ? -Infinity : (before.notes[0]!.steps.at(-1) ?? before.to);
      const early = Math.min(
        RELEASE_EARLY_MS,
        RELEASE_EARLY_SHARE * (before.to - before.on),
        TRAVEL_MS - (hold.from - before.to),
        before.to - arrived,
      );
      before.to -= Math.max(0, early);
    }
  }
  return kept;
}

/** `strings`, the order a stroke strikes them in, and when each sounds (ticks → ms). */
function timedStroke(stroke: StrokeEvent, ms: number, shift: number): TimedStroke {
  const at = stroke.tick * ms + shift;
  const offsets = stroke.offsets ?? [];
  return {
    at,
    strings: [...stroke.strings],
    hits: stroke.strings.map((_, k) => at + (offsets[k] ?? 0) * ms),
    direction: asDirection(stroke.direction),
    by: stroke.by,
    vel: stroke.vel,
    notes: [...(stroke.notes ?? [])],
  };
}

/** The guitar's song for `loaded`'s plan, on neck `neck` (`muted`: the muted guitar's). */
export function guitarSong(loaded: StageSong | null, neckId: NeckId, muted = false): GuitarSong {
  const neck = NECKS[neckId];
  const bpm = loaded?.arrangement.bpm ?? 120;
  const ms = msPerTick(bpm);
  const loopMs = (loaded?.arrangement.loopTicks ?? 0) * ms;
  const beatMs = 60_000 / bpm;
  const plan = loaded?.handPlan;
  const frets: FretEvent[] = plan?.frets ?? [];
  const velOf = new Map<number, number>();
  for (const part of loaded?.arrangement.parts ?? [])
    for (const note of part.notes) velOf.set(note.id, note.vel);
  const shifts = loopMs > 0 && frets.length ? [-loopMs, 0, loopMs] : [0];
  const strokes: TimedStroke[] = [];
  const struckBy = new Map<string, { at: number; vel: number }>();
  for (const shift of shifts) {
    for (const stroke of plan?.strokes ?? []) {
      const timed = timedStroke(stroke, ms, shift);
      strokes.push(timed);
      timed.notes.forEach((id, k) =>
        struckBy.set(`${id} ${shift}`, { at: timed.hits[k] ?? timed.at, vel: timed.vel }),
      );
    }
  }
  strokes.sort((a, b) => a.at - b.at);
  const notes: GuitarNote[] = [];
  for (const shift of shifts) {
    for (const e of frets) {
      const on = e.startTick * ms + shift;
      const struck = struckBy.get(`${e.noteId} ${shift}`);
      notes.push({
        id: e.noteId,
        string: e.string,
        fret: e.fret,
        finger: e.fret === 0 ? 0 : e.finger,
        barreTo: e.barreTo,
        technique: asTechnique(e.technique),
        slideFrom: e.slideFrom,
        glideTo: e.slideTo ?? null,
        on,
        off: on + Math.max(1, e.lenTicks) * ms,
        vel: struck?.vel ?? velOf.get(e.noteId) ?? 90,
        struck: struck?.at ?? on,
        steps: (e.steps ?? []).map((tick) => tick * ms + shift),
      });
    }
  }
  notes.sort((a, b) => a.on - b.on || a.string - b.string);
  const byString: GuitarNote[][] = Array.from({ length: neck.strings }, () => []);
  for (const note of notes) byString[note.string]?.push(note);
  for (const list of byString) list.sort((a, b) => a.struck - b.struck);
  // Each finger's holds.
  const holds: Record<number, Hold[]> = {};
  for (const finger of [1, 2, 3, 4, 5]) {
    const mine = notes.filter((n) => n.fret > 0 && n.finger === finger);
    holds[finger] = holdsOf(mine, beatMs, notes);
  }
  const allHolds = Object.values(holds).flat();
  allHolds.sort((a, b) => a.from - b.from);
  // A glide's path, along its string after its onset.
  for (const hold of allHolds)
    if (hold.glideTo !== null) hold.path = glidePath(neck, hold.notes[0]!);
  // A slide's path, from the note before it on its string.
  const longest = allHolds.reduce((m, h) => Math.max(m, h.to - h.from), 0);
  allHolds.forEach((hold, i) => {
    const note = hold.notes[0]!;
    if (hold.technique !== 'slide' || note.slideFrom === null) return;
    const path = slideInto(neck, note, note.slideFrom);
    if (path.length === 0) return;
    hold.path = path;
    hold.from = hold.path[0]!.at;
    // The note slid from lets go as the finger sets off with it (an earlier hold, still held).
    for (let k = i - 1; k >= 0 && allHolds[k]!.from >= hold.from - longest; k--) {
      const other = allHolds[k]!;
      if (!other.strings.includes(note.string)) continue;
      if (other.from < hold.from && other.to > hold.from) other.to = hold.from;
    }
  });
  const popsOn: number[][] = Array.from({ length: neck.strings }, () => []);
  for (const stroke of strokes)
    if (stroke.direction === 'pop')
      stroke.strings.forEach((s, k) => popsOn[s]?.push(stroke.hits[k] ?? stroke.at));
  for (const list of popsOn) list.sort((a, b) => a - b);
  const holdsOn: Hold[][] = Array.from({ length: neck.strings }, () => []);
  for (const hold of allHolds) for (const s of hold.strings) holdsOn[s]?.push(hold);
  // The hand's positions: each grip's index-finger fret (the lowest of its fingers'), a step
  // at a time; a grip in the same position as the one before is no step.
  const grips: GuitarSong['positions'] = [];
  for (const hold of allHolds) {
    if (hold.finger < 1 || hold.finger > 4) continue;
    const fret = positionOf(neckId, hold.fret, hold.finger);
    const grip = grips[grips.length - 1];
    if (grip && hold.from - grip.at <= GRIP_MS) {
      grip.fret = Math.min(grip.fret, fret);
      grip.holds.push(hold);
    } else grips.push({ at: hold.from, fret, holds: [hold] });
  }
  const positions: GuitarSong['positions'] = [];
  for (const grip of grips) {
    const last = positions[positions.length - 1];
    if (last && last.fret === grip.fret) last.holds.push(...grip.holds);
    else positions.push({ ...grip, holds: [...grip.holds] });
  }
  return {
    neck: neckId,
    muted,
    loopMs,
    notes,
    byString,
    holds,
    allHolds,
    holdsOn,
    holdReach: holdsOn.map((list) => list.reduce((m, h) => Math.max(m, h.to - h.from), 0)),
    noteReach: notes.reduce((m, n) => Math.max(m, n.off - n.on), 0),
    strokes,
    popsOn,
    positions,
    grips,
  };
}

/** Where `t` falls in a loop `loopMs` long: the drummer's rule, to the bit. */
export { inLoop };

/**
 * The holds pressing string `s` at `t`; the one nearest the saddle presses it (a barre under a
 * finger). A ghost's finger lies on its string without pressing it.
 */
export function pressingAt(song: GuitarSong, s: number, t: number): Hold | null {
  const neck = NECKS[song.neck];
  const list = song.holdsOn[s] ?? [];
  const since = t - (song.holdReach[s] ?? 0);
  let best: Hold | null = null;
  let bestX = -Infinity;
  // Back from the last landed, as far as the longest hold reaches (the earliest of equals).
  for (let i = lastAtOrBefore(list, t, (h) => h.from); i >= 0 && list[i]!.from >= since; i--) {
    const hold = list[i]!;
    if (t >= hold.to || hold.technique === 'ghost') continue;
    const x = tipX(neck, hold, t);
    if (x >= bestX) {
      bestX = x;
      best = hold;
    }
  }
  return best;
}

/** The index of `song`'s first note that may still sound at `t` (none before it can). */
export const firstSounding = (song: GuitarSong, t: number) =>
  lastAtOrBefore(song.notes, t - song.noteReach - 1, (n) => n.on) + 1;

/** The note sounding on string `s` at `t` — the last struck, until it ends — or none. */
export function ringingAt(song: GuitarSong, s: number, t: number): GuitarNote | null {
  const list = song.byString[s] ?? [];
  const i = lastAtOrBefore(list, t, (n) => n.struck);
  return i < 0 ? null : list[i]!;
}
