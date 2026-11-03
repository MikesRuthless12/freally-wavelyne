/**
 * A guitar's sheet (PRD FR-061): its part on the treble clef sounding an octave lower — the "8"
 * under the clef, the notes written an octave above their sound — over a TAB with each note's
 * fret on its string, from the fretting plan, never guessed from the pitch. Over the staff a chord
 * diagram where the chord changes (`chordDiagram.ts`); over the TAB a strum's arrow (↓ down, ↑ up),
 * a slide's line marked "sl." and a hammer-on's or pull-off's slur marked H or P; with finger
 * numbers on, the fretting finger by each head.
 *
 * A note held over a beat or a bar line is tied on the staff and written once on the TAB.
 */

import { Flow } from 'vexflow/bravura';
import type {
  Note,
  RenderContext,
  Stave,
  StaveNote,
  TabNote,
  TabNotePosition,
} from 'vexflow/bravura';

import type { FretEvent, StrokeEvent } from '../bindings/score';
import { lastAtOrBefore } from '../lib/sorted';
import { PPQ } from '../score/state/transport';
import { DIAGRAM_ROOM, diagramWidth, drawChordDiagram, type ChordShape } from './chordDiagram';
import type { Measure, NotationEvent } from './quantize';

/** What a fretted part's sheet is engraved from: the plan's fretting and picking. */
export interface Fretted {
  /** Each note's string, fret, finger and technique, by its id. */
  frets: Map<number, FretEvent>;
  /** The picking hand's strokes: a strum (two strings or more) gets its arrow. */
  strokes: StrokeEvent[];
  /** The neck's strings: the TAB's lines. */
  strings: number;
  /** The fretting fingers by the heads (the `fingerNumbers` pref). */
  fingering: boolean;
  /** A bass's sheet: the bass clef over its TAB, no chord diagrams, the slap's T and P under it. */
  bass?: boolean;
}

export type Strum = 'down' | 'up';

/** A fretted part's staves' plan, read once for the sheet. */
export interface FretStaff {
  plan: Fretted;
  /** The events that only hold a note on, tied from the one before: no number on the TAB. */
  held: Set<NotationEvent>;
  /** The chord diagrams, by the tick of the event each chord comes in on. */
  diagrams: Map<number, ChordShape>;
  /** The strums' arrows, by the tick of the event each strikes. */
  strums: Map<number, Strum>;
  /** A slapped bass's marks under its TAB, by note: T the thumb, P a pop. */
  slaps: Map<number, 'T' | 'P'>;
}

/** A TAB number as engraved: its string (0 the lowest, as the plan has it) and its fret. */
export interface TabMark {
  string: number;
  fret: number;
}

/** The fewest strings struck together that make a chord with a diagram. */
const CHORD_STRINGS = 3;
/** How far from an event a strum's stroke may fall and still be its (a triplet's half). */
const STRUM_REACH = PPQ / 6;
/** A strum's arrow: its height, and how far over the TAB's top line it ends. */
const STRUM_H = 12;
const STRUM_ABOVE = 5;
/** VexFlow's TAB line spacing, and a number's width per digit — the same on any backend. */
const TAB_LINE = 13;
const DIGIT = 7;

/** From a guitar's staff's top to its TAB's: room for the low strings' ledger lines and the strums. */
export const TAB_GAP = 96;
/** A TAB staff's height: the room VexFlow keeps over it, its lines, a margin. */
export const tabHeight = (strings: number) => (4 + strings - 1) * TAB_LINE + 8;

const numberWidth = (fret: number | string) => DIGIT * String(fret).length;

/** An event's notes as the plan frets them, the lowest string first. */
function fretsOf(e: NotationEvent, plan: Fretted): FretEvent[] {
  return e.keys
    .flatMap((k) => k.ids)
    .map((id) => plan.frets.get(id))
    .filter((f): f is FretEvent => f !== undefined && f.string < plan.strings)
    .sort((x, y) => x.string - y.string || x.noteId - y.noteId);
}

/** Whether frets struck together agree with `chord` on every string both sound. */
const fits = (chord: ChordShape, struck: FretEvent[]) =>
  struck.every((f) => chord.frets[f.string] === null || chord.frets[f.string] === f.fret);

/**
 * The sheet's reading of the plan over a part's measures: which events only hold a note on, where
 * each chord comes in and its shape — every string it sounds until the next chord, × where none —
 * and which events a strum strikes.
 */
export function fretStaff(measures: Measure[], plan: Fretted): FretStaff {
  const held = new Set<NotationEvent>();
  const onsets: NotationEvent[] = [];
  let tied = false;
  for (const m of measures) {
    for (const e of m.events) {
      if (e.keys.length && tied) held.add(e);
      else if (e.keys.length) onsets.push(e);
      tied = e.tie;
    }
  }
  // A chord changes where frets struck together disagree on a string with the chord before (a
  // bass has no diagrams).
  const diagrams = new Map<number, ChordShape>();
  let chord: ChordShape | null = null;
  for (const e of plan.bass ? [] : onsets) {
    const struck = fretsOf(e, plan);
    if (new Set(struck.map((f) => f.string)).size < CHORD_STRINGS) continue;
    if (!chord || !fits(chord, struck)) {
      chord = { frets: Array.from({ length: plan.strings }, () => null) };
      diagrams.set(e.tick, chord);
    }
    for (const f of struck) {
      chord.frets[f.string] ??= f.fret;
      if (f.barreTo !== null && !chord.barre)
        chord.barre = { fret: f.fret, from: f.string, to: f.barreTo };
    }
  }
  // Each strum on the event nearest it.
  const strums = new Map<number, Strum>();
  for (const s of plan.strokes) {
    if (s.strings.length < 2 || (s.direction !== 'down' && s.direction !== 'up')) continue;
    // The onsets either side of it (one on it is the first, and the nearest).
    const at = lastAtOrBefore(onsets, s.tick, (e) => e.tick);
    const near = [onsets[at], onsets[at + 1]]
      .filter((e) => e !== undefined)
      .sort((x, y) => Math.abs(x.tick - s.tick) - Math.abs(y.tick - s.tick))[0];
    if (near && Math.abs(near.tick - s.tick) <= STRUM_REACH) strums.set(near.tick, s.direction);
  }
  // A slapped bass's thumb and pops (PRD FR-061), on their notes.
  const slaps = new Map<number, 'T' | 'P'>();
  for (const s of plan.strokes) {
    const thumb = s.direction === 'slap' || (s.direction === 'ghost' && s.by === 'p');
    const mark = thumb ? 'T' : s.direction === 'pop' ? 'P' : null;
    if (mark) for (const id of s.notes ?? []) slaps.set(id, mark);
  }
  return { plan, held, diagrams, strums, slaps };
}

/** A fret as the TAB writes it: `x` a ghost note, `3/5` an 808 glide up (`5\3` down). */
export function tabFret(f: FretEvent): string | number {
  if (f.technique === 'ghost') return 'x';
  if (f.slideTo !== undefined && f.slideTo !== null && f.slideTo !== f.fret) {
    return `${f.fret}${f.slideTo > f.fret ? '/' : '\\'}${f.slideTo}`;
  }
  return f.fret;
}

/** An event on the TAB: each fretted note's number on its string, or nothing where it holds or rests. */
export function tabNote(e: NotationEvent, staff: FretStaff): Note {
  const frets = staff.held.has(e) ? [] : fretsOf(e, staff.plan);
  if (!frets.length) return new Flow.GhostNote({ duration: e.value });
  // VexFlow numbers the strings from the top line: the highest string is its 1.
  const positions: TabNotePosition[] = frets.map((f) => ({
    str: staff.plan.strings - f.string,
    fret: tabFret(f),
  }));
  return new Flow.TabNote({ positions, duration: e.value });
}

/** With finger numbers on, the fretting finger by each head: 1–4, 0 an open string, T the thumb. */
export function fingerHeads(note: StaveNote, e: NotationEvent, staff: FretStaff): void {
  if (!staff.plan.fingering || staff.held.has(e)) return;
  e.keys.forEach((key, k) => {
    const f = key.ids.map((id) => staff.plan.frets.get(id)).find((x) => x !== undefined);
    if (f) note.addModifier(new Flow.FretHandFinger(f.finger === 5 ? 'T' : `${f.finger}`), k);
  });
}

/**
 * VexFlow's TAB clears a box behind each number so its line does not cross it; on a recorded page
 * that is a hole in the paper (black in the PDF's JPEG). On a page with a TAB the box is painted
 * the paper instead — and a word is measured the same on every backend (VexFlow measures the TAB's
 * numbers and the H, P and sl. on the context; a recorded page has no fonts).
 */
export function tabContext(ctx: RenderContext, paper: string): void {
  ctx.clearRect = (x: number, y: number, w: number, h: number) => {
    ctx.save();
    ctx.setFillStyle(paper);
    ctx.fillRect(x, y, w, h);
    ctx.restore();
    return ctx;
  };
  ctx.measureText = (text: string) => ({ x: 0, y: 0, width: numberWidth(text), height: 10 });
}

/** A strum's arrow over the TAB at `x`, ending `bottom`: ↓ for a down stroke, ↑ for an up. */
function drawStrum(ctx: RenderContext, strum: Strum, x: number, bottom: number): void {
  const top = bottom - STRUM_H;
  const [tip, tail] = strum === 'down' ? [bottom, top] : [top, bottom];
  const back = strum === 'down' ? bottom - 4 : top + 4;
  ctx.openGroup('strum');
  ctx.save();
  ctx.setLineWidth(1);
  ctx.beginPath();
  ctx.moveTo(x, tail);
  ctx.lineTo(x, back);
  ctx.stroke();
  ctx.beginPath();
  ctx.moveTo(x, tip);
  ctx.lineTo(x - 2.5, back);
  ctx.lineTo(x + 2.5, back);
  ctx.closePath();
  ctx.fill();
  ctx.restore();
  ctx.closeGroup();
}

/** How far under the TAB's bottom line a slap's T or a pop's P sits. */
const SLAP_BELOW = 16;

/** A slap's T or a pop's P, centred at `x` on the baseline `y`. */
function drawUnder(ctx: RenderContext, text: string, x: number, y: number): void {
  ctx.openGroup('slap');
  ctx.save();
  ctx.setFont('Arial', 10, 'bold');
  ctx.fillText(text, x - numberWidth(text) / 2, y);
  ctx.restore();
  ctx.closeGroup();
}

/** A note's box (notation units), as the highlights light it. */
export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * The TAB's marks, measure by measure, after its voice is drawn: each number's box for the
 * highlights, the legato slurs and slides from the string's note before, the strums' arrows and
 * the chord diagrams over the staff.
 */
export class TabWriter {
  /** Each string's last number: its note, its place in that note, its system. */
  private readonly last = new Map<
    number,
    { note: TabNote; index: number; fret: number; system: number }
  >();
  /** Where the system's last chord diagram ends, so the next stands clear of it. */
  private diagramEnd = { system: -1, x: -Infinity };

  constructor(private readonly staff: FretStaff) {}

  /**
   * One measure's TAB: `notes` as `tabNote` made them from `events`, drawn on `tab` under `treble`
   * in system `system`; `mark` takes each number's note, string and fret, and box.
   */
  draw(
    ctx: RenderContext,
    notes: Note[],
    events: NotationEvent[],
    tab: Stave,
    treble: Stave,
    system: number,
    mark: (id: number, at: TabMark, box: Box) => void,
  ): void {
    const { plan, strums, diagrams, slaps } = this.staff;
    events.forEach((e, i) => {
      const note = notes[i];
      if (!(note instanceof Flow.TabNote)) return;
      const frets = fretsOf(e, plan);
      const positions = note.getPositions();
      const ys = note.getYs();
      const x = note.getAbsoluteX();
      // VexFlow centres each number in the widest's width.
      const widest = Math.max(...positions.map((p) => numberWidth(p.fret)));
      positions.forEach((p, k) => {
        const f = frets[k]!;
        const w = numberWidth(p.fret);
        mark(
          f.noteId,
          { string: f.string, fret: f.fret },
          { x: x + widest / 2 - w / 2 - 2, y: ys[k]! - 6, w: w + 4, h: 12 },
        );
        this.legato(ctx, f, note, k, system);
        this.last.set(f.string, { note, index: k, fret: f.fret, system });
      });
      const centre = x + widest / 2;
      // A slap's T or a pop's P under the TAB.
      const slap = frets.map((f) => slaps.get(f.noteId)).find((m) => m !== undefined);
      if (slap) drawUnder(ctx, slap, centre, tab.getYForLine(plan.strings - 1) + SLAP_BELOW);
      const strum = strums.get(e.tick);
      if (strum) drawStrum(ctx, strum, centre, tab.getYForLine(0) - STRUM_ABOVE);
      const chord = diagrams.get(e.tick);
      if (chord) {
        const after = this.diagramEnd.system === system ? this.diagramEnd.x + 4 : -Infinity;
        const left = Math.max(centre - diagramWidth(plan.strings) / 2, after);
        const right = drawChordDiagram(ctx, chord, left, treble.getY() - DIAGRAM_ROOM);
        this.diagramEnd = { system, x: right };
      }
    });
  }

  /**
   * A legato note's mark from the string's note before: a slide's line marked "sl.", rising or
   * falling with the frets; a hammer-on's slur marked H, a pull-off's P. From a system before,
   * the mark's second half, from this system's start, as a tie's.
   */
  private legato(ctx: RenderContext, f: FretEvent, note: TabNote, index: number, system: number) {
    if (f.technique !== 'hammer' && f.technique !== 'pull' && f.technique !== 'slide') return;
    const before = this.last.get(f.string);
    if (!before) return;
    const here = before.system === system;
    const notes = {
      first_note: here ? before.note : null,
      last_note: note,
      first_indices: [here ? before.index : index],
      last_indices: [index],
    };
    const mark =
      f.technique === 'slide'
        ? f.fret > (f.slideFrom ?? before.fret)
          ? Flow.TabSlide.createSlideUp(notes)
          : Flow.TabSlide.createSlideDown(notes)
        : f.technique === 'hammer'
          ? Flow.TabTie.createHammeron(notes)
          : Flow.TabTie.createPulloff(notes);
    mark.setContext(ctx).draw();
  }
}
