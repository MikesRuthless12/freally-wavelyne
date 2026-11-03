/**
 * ⛔⛔ **THE RACK'S DRAWING RULES** — TASK-398C (owner, 2026-10-31: *"it needs
 * to look better and more polished like FL Studio's … the same way to change
 * the number of steps, and have the midi in the pattern so that you can see
 * your midi just like FL Studio's"*; with FL Studio's Channel Rack on screen:
 * *"with the ability to see the velocity's, etc. like this one"*).
 *
 * ▶ **Pure functions, one rule each**, so the rows, the dimmed steps past the
 * end, the melody's preview and the graph under the selected row read a step
 * the same way. ⚠ The step layout itself stays the drum grid's (`hitsByCell`,
 * `swungStepTick` in `editors/drumgrid/layout.ts`): this module only asks it.
 *
 * ⛔ **Similar, never the same** (THE MERGE, rule 1): FL Studio's workflow —
 * groups of four shaded in turn, dimmed steps to drag the length out, a piano
 * roll's notes drawn in the row, a graph of each step's values — in
 * Wavelyne's own drawing: the Freally kit's tokens, never FL's art or names.
 */

import type { ChannelStrip } from '../../bindings/ChannelStrip';
import type { EditorNote } from '../../bindings/EditorNote';
import type { PatternRackSteps } from '../../bindings/PatternRackSteps';
import type { StepLane } from '../../bindings/StepLane';
import { clamp } from '../controls/gesture';
import { formatPan, signed } from '../mixer/pan';
import {
  hitsByCell,
  sounding,
  velocityAt,
  velocityKey,
  type CellHit,
} from '../editors/drumgrid/layout';

/** ⛔ The graph's lanes: a step's velocity, and the values the model's notes carry. */
export type Lane = 'velocity' | StepLane;

/** ⛔ The lanes, in the order the graph offers them. */
export const LANES: readonly Lane[] = ['velocity', 'pan', 'fine', 'chance', 'spread'];

/** ⛔ **One lane of the graph**: its range, where its bars stand, how it reads. */
export interface LaneSpec {
  readonly min: number;
  readonly max: number;
  /** ⚠ A bar from the middle (pan, fine pitch) rather than from the foot. */
  readonly bipolar: boolean;
  readonly read: (note: EditorNote) => number;
  readonly text: (value: number) => string;
}

/**
 * ⛔⛔ **WHAT EACH LANE READS AND WRITES** — the note's own fields
 * (`wavelyne_project::source::Note`): velocity 1–127, pan −100…100, fine
 * pitch −100…100 cents, chance 0–100 % (B5-2), spread 0–127 (B5-3). ⚠ The
 * ranges are the model's, which holds each sweep to them again.
 */
export const LANE: Readonly<Record<Lane, LaneSpec>> = {
  velocity: {
    min: 1,
    max: 127,
    bipolar: false,
    read: (note) => note.velocity,
    text: (value) => String(value),
  },
  pan: {
    min: -100,
    max: 100,
    bipolar: true,
    read: (note) => note.pan,
    // ⚠ The mixer's own reading — L50 / C / R50 — so a step and a strip agree.
    text: (value) => formatPan(value / 100),
  },
  fine: {
    min: -100,
    max: 100,
    bipolar: true,
    read: (note) => note.fine,
    text: (value) => `${signed(value)} ¢`,
  },
  chance: {
    min: 0,
    max: 100,
    bipolar: false,
    read: (note) => note.chance,
    text: (value) => `${String(value)} %`,
  },
  spread: {
    min: 0,
    max: 127,
    bipolar: false,
    read: (note) => note.velocityDeviation,
    text: (value) => `±${String(value)}`,
  },
};

/**
 * ⛔⛔ **HOW MANY STEPS A ROW DRAWS** — the pattern's, then dimmed ones to the
 * end of its bar and one bar more, so the length can be dragged out (FL's
 * dimmed steps). ⚠ Never more than the pattern may be (`maxSteps`: 256 steps,
 * sixteen bars), and never fewer than it is.
 */
export function shownSteps(steps: number, barSteps: number, maxSteps: number): number {
  const bar = Math.max(1, barSteps);
  const toBar = Math.ceil(steps / bar) * bar;
  return Math.max(steps, Math.min(maxSteps, toBar + bar));
}

/** ⛔ **Which group of four a step is in** — the groups are shaded in turn. */
export function groupOf(step: number): 'a' | 'b' {
  return Math.floor(step / 4) % 2 === 0 ? 'a' : 'b';
}

/**
 * ⛔ **How lit a step is, in percent of the green** — its velocity, as its
 * brightness. ⚠ The quietest still reads as ON (30 %), never as an empty step.
 */
export function litShare(velocity: number): number {
  return Math.round(30 + (70 * clamp(velocity, 1, 127)) / 127);
}

/** ⛔ **A row's notes on its steps** — the drum grid's `hitsByCell`, at the pattern's step. */
export function rowCells(
  steps: PatternRackSteps,
  stepTicks: number,
  count: number,
  ppq: number,
): ReadonlyMap<string, CellHit> {
  return hitsByCell(steps.notes, stepTicks, count, steps.swing, ppq, steps.plays);
}

/**
 * ⛔⛔ **WHETHER A MELODIC ROW'S PART IS A MELODY** — notes its steps cannot
 * draw, so the row shows them as a small piano roll instead (FL's preview of a
 * channel's piano-roll notes).
 *
 * ▶ A step is one note at the row's step note, on its step (the drum grid's
 * swing included), no longer than a step, alone in it. Anything else — another
 * pitch, a note between steps, a held note, a chord — is written in the piano
 * roll, and squeezing it into on-or-off steps would hide it. ⚠ Read off the
 * `cells` the row already laid out ([[rowCells]]), never a second layout.
 */
export function isMelody(
  notes: readonly EditorNote[],
  stepNote: number,
  step: number,
  cells: ReadonlyMap<string, CellHit>,
  plays: readonly number[],
): boolean {
  // ⚠ The notes the grid puts squarely in a step of their own.
  const onStep = new Set<string>();
  for (const hit of cells.values()) {
    if (hit.off === 0) onStep.add(hit.note.id);
  }
  return notes.some(
    (note) =>
      sounding(note.pitch, plays) !== stepNote || !onStep.has(note.id) || note.lengthTicks > step,
  );
}

/**
 * ⛔ **Whether a row draws its part as a melody** — [[isMelody]] for a melodic
 * row's steps (a kit is always steps), and a part too long to step through.
 */
export function melodyOf(
  steps: PatternRackSteps,
  stepTicks: number,
  cells: ReadonlyMap<string, CellHit>,
): boolean {
  return (
    !steps.drumKit &&
    steps.notes.length > 0 &&
    (steps.truncated || isMelody(steps.notes, steps.note, stepTicks, cells, steps.plays))
  );
}

/** A group a row's track may play into. */
export interface RouteGroup {
  readonly trackId: string;
  readonly name: string;
}

/**
 * ⚠ **One strip's routing as flat strings** — its track, the group it feeds,
 * whether it is a group, its name — the shape a `useShallow` selector compares
 * one by one (`mixer/trackSources.ts`): a track added, removed, renamed or
 * regrouped changes it; a fader, a knob or a mute anywhere never does. The
 * master, with no track, has none.
 */
export function routingOf(strip: ChannelStrip): string[] {
  if (strip.trackId === null) return [];
  return [strip.trackId, strip.parentId ?? '', strip.kind === 'group' ? 'group' : '', strip.name];
}

/**
 * ⛔ **The groups each track may play into**, from [[routingOf]]'s strings —
 * worked out once for every row: every group but the track itself and the ones
 * inside it (a loop is refused by the model, so it is never offered).
 */
export function routesFrom(flat: readonly string[]): (track: string) => RouteGroup[] {
  const parentOf = new Map<string, string>();
  const groups: RouteGroup[] = [];
  for (let at = 0; at + 3 < flat.length; at += 4) {
    const [trackId = '', parent = '', kind = '', name = ''] = flat.slice(at, at + 4);
    if (parent !== '') parentOf.set(trackId, parent);
    if (kind === 'group') groups.push({ trackId, name });
  }
  const inside = (track: string, candidate: string): boolean => {
    for (let at: string | undefined = candidate, guard = 0; at !== undefined; guard += 1) {
      if (at === track) return true;
      if (guard > parentOf.size) return false;
      at = parentOf.get(at);
    }
    return false;
  };
  return (track) => groups.filter((group) => !inside(track, group.trackId));
}

/** ⛔ One note of the preview: where it starts, how long, how high (0 is the top). */
export interface PreviewNote {
  readonly left: number;
  readonly width: number;
  readonly top: number;
}

/**
 * ⛔⛔ **THE MELODY, AS THE ROW DRAWS IT** — each note inside the pattern as a
 * share of its length, and its pitch inside the part's own span (the shape is
 * what a producer recognises), the highest at the top. ⚠ A part all on one
 * pitch sits in the middle rather than dividing by nothing.
 */
export function previewOf(notes: readonly EditorNote[], lengthTicks: number): PreviewNote[] {
  const length = Math.max(1, lengthTicks);
  const inside = notes.filter((note) => note.startTick < length);
  const low = Math.min(...inside.map((note) => note.pitch));
  const high = Math.max(...inside.map((note) => note.pitch));
  return inside.map((note) => {
    const left = note.startTick / length;
    return {
      left,
      // ⚠ A floor, so a sixteenth in sixteen bars is still a mark.
      width: Math.max(0.004, Math.min(note.lengthTicks / length, 1 - left)),
      top: high === low ? 0.5 : (high - note.pitch) / (high - low),
    };
  });
}

/**
 * ⛔ **The value a point in a lane's column means** — the top is the lane's
 * most, the foot its least (the middle is zero for pan and fine pitch).
 */
export function laneValueAt(lane: Lane, top: number, height: number, clientY: number): number {
  // ⚠ Velocity is the drum grid's own column (`velocityAt`), to the unit.
  if (lane === 'velocity') return velocityAt(top, height, clientY);
  // ⚠ The same reading at the lane's own range: `velocityAt`'s 1–127 steps are
  // too coarse for pan's and fine pitch's two hundred.
  const { min, max } = LANE[lane];
  if (height <= 0) return min;
  const share = clamp(1 - (clientY - top) / height, 0, 1);
  return Math.round(min + share * (max - min));
}

/**
 * ⚠ Where [[laneKey]] asks the drum grid's keys from: far from both ends, so a
 * key's move away from it is its step, and its ends are Home's and End's.
 */
const KEY_ORIGIN = 64;

/**
 * ⛔ **The value a key moves a column to** — the drum grid's lane keys
 * (`velocityKey`, ONE table of them) at every lane's range: Up and Right raise
 * it by one (ten with Shift), Down and Left lower it, Page Up and Page Down by
 * ten, Home and End to its ends. `null` for any other key.
 */
export function laneKey(lane: Lane, key: string, shift: boolean, value: number): number | null {
  const { min, max } = LANE[lane];
  const moved = velocityKey(key, shift, KEY_ORIGIN);
  if (moved === null) return null;
  // ⚠ Home lands on velocity's foot and End on its top; every other key moves by its step.
  const next = moved === 1 ? min : moved === 127 ? max : value + (moved - KEY_ORIGIN);
  return clamp(next, min, max);
}

/**
 * ⛔ **A lane's bar, placed** — from the foot for velocity, chance and spread;
 * from the middle, up or down, for pan and fine pitch.
 */
export function barOf(lane: Lane, value: number): { bottom: string; height: string } {
  const { min, max, bipolar } = LANE[lane];
  if (!bipolar)
    return { bottom: '0%', height: `${String(Math.round(((value - min) / (max - min)) * 100))}%` };
  const reach = Math.round((Math.abs(value) / max) * 50);
  return value >= 0
    ? { bottom: '50%', height: `${String(reach)}%` }
    : { bottom: `${String(50 - reach)}%`, height: `${String(reach)}%` };
}
