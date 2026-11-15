/**
 * ⛔ **A multi-segment envelope's drawing, edited as data** (TASK-674's node editor): a start
 * level, then nodes — each the end of a segment: how long it takes, the level it arrives at, its
 * kind, its curve and its kind's setting — and a loop over segments by index. The engine reads it
 * through `Mseg::new` (at most 128 segments, at least one, durations `0 ..= 600`, levels and
 * curves `-1 ..= 1`, settings `0 ..= 1`, the loop inside the segments); every edit here keeps
 * those, so the edit the face sends is one the engine takes.
 *
 * ⚠ Moving or taking out a node keeps the nodes after it where they are in time: the segment
 * after it gives or takes the difference. ⚠ No React here: `mseg.test.ts` reads it directly.
 */

import type { MsegDrawing } from '../../../bindings/MsegDrawing';
import type { MsegNodeView } from '../../../bindings/MsegNodeView';

/** The most segments one envelope has (`MAX_NODES`). */
export const MOST_NODES = 128;
/** The longest one segment may be (`LONGEST`). */
export const LONGEST = 600;
/** The segment kinds, in the engine's order (`SegmentKind::ALL`). */
export const SEGMENT_KINDS = [
  'line',
  'hold',
  'sCurve',
  'bump',
  'sine',
  'triangle',
  'square',
  'stairs',
  'smoothStairs',
  'random',
] as const;
export type SegmentKind = (typeof SEGMENT_KINDS)[number];

/** Kinds whose curve bends them (the rest read it as something else, or not at all). */
export const CURVED_KINDS: readonly number[] = [0, 2, 9];
/** Kinds with a setting of their own (a bump's height, the waves' swings, the stairs' steps). */
export const SET_KINDS: readonly number[] = [3, 4, 5, 6, 7, 8, 9];

const clamp = (value: number, low: number, high: number) =>
  Number.isFinite(value) ? Math.max(low, Math.min(high, value)) : low;

/** ⛔ Each node's end time, summed. */
export function ends(drawing: MsegDrawing): number[] {
  let sum = 0;
  return drawing.nodes.map((node) => (sum += node.duration));
}

/** The whole envelope's length. */
export function total(drawing: MsegDrawing): number {
  return ends(drawing).at(-1) ?? 0;
}

/** When segment `index` starts. */
export function begins(drawing: MsegDrawing, index: number): number {
  return index <= 0 ? 0 : (ends(drawing)[index - 1] ?? 0);
}

/** ⛔ The loop held inside the segments, its start no later than its end. */
function looped(drawing: MsegDrawing, start: number, end: number): MsegDrawing {
  const last = Math.max(0, drawing.nodes.length - 1);
  const loopStart = clamp(Math.round(start), 0, last);
  const loopEnd = clamp(Math.round(end), loopStart, last);
  return { ...drawing, loopStart, loopEnd };
}

/** ⛔ A node added at `time` with `level`: the segment it lands in split there (or, past the
 * end, a new last segment). A full envelope is left as it is. */
export function addedNode(
  drawing: MsegDrawing,
  time: number,
  level: number,
): { readonly drawing: MsegDrawing; readonly at: number } {
  if (drawing.nodes.length >= MOST_NODES) return { drawing, at: -1 };
  const at = Math.max(0, time);
  const node = (duration: number): MsegNodeView => ({
    duration: clamp(duration, 0, LONGEST),
    level: clamp(level, -1, 1),
    kind: 0,
    curve: 0,
    setting: 0,
  });
  const marks = ends(drawing);
  const index = marks.findIndex((end) => at < end);
  if (index < 0) {
    const nodes = [...drawing.nodes, node(at - total(drawing))];
    return { drawing: { ...drawing, nodes }, at: nodes.length - 1 };
  }
  const start = begins(drawing, index);
  const split = drawing.nodes[index];
  if (split === undefined) return { drawing, at: -1 };
  const nodes = [
    ...drawing.nodes.slice(0, index),
    node(at - start),
    { ...split, duration: clamp((marks[index] ?? at) - at, 0, LONGEST) },
    ...drawing.nodes.slice(index + 1),
  ];
  // ⚠ A split inside the loop keeps the loop's first segment and grows its last.
  const loopStart = index < drawing.loopStart ? drawing.loopStart + 1 : drawing.loopStart;
  const loopEnd = index <= drawing.loopEnd ? drawing.loopEnd + 1 : drawing.loopEnd;
  return { drawing: looped({ ...drawing, nodes }, loopStart, loopEnd), at: index };
}

/**
 * ⛔ Node `index` moved to arrive at `time` with `level` — held between the end of the node
 * before it and the end of the one after it (whose segment gives or takes the difference), so
 * no other node moves in time.
 */
export function movedNode(
  drawing: MsegDrawing,
  index: number,
  time: number,
  level: number,
): MsegDrawing {
  const marks = ends(drawing);
  const node = drawing.nodes[index];
  if (node === undefined) return drawing;
  const from = begins(drawing, index);
  const next = drawing.nodes[index + 1];
  const limit = next === undefined ? from + LONGEST : (marks[index + 1] ?? from);
  const at = clamp(time, from, Math.min(limit, from + LONGEST));
  const nodes = drawing.nodes.map((each, place) => {
    if (place === index) return { ...each, duration: at - from, level: clamp(level, -1, 1) };
    if (place === index + 1) return { ...each, duration: clamp(limit - at, 0, LONGEST) };
    return each;
  });
  return { ...drawing, nodes };
}

/** ⛔ The start level moved. */
export function movedStart(drawing: MsegDrawing, level: number): MsegDrawing {
  return { ...drawing, start: clamp(level, -1, 1) };
}

/**
 * ⛔ Node `index` taken out — its time given to the segment after it, so the nodes after it stay
 * where they are; the loop follows. The last node standing stays.
 */
export function removedNode(drawing: MsegDrawing, index: number): MsegDrawing {
  const gone = drawing.nodes[index];
  if (gone === undefined || drawing.nodes.length <= 1) return drawing;
  const nodes = drawing.nodes
    .map((node, place) =>
      place === index + 1
        ? { ...node, duration: clamp(node.duration + gone.duration, 0, LONGEST) }
        : node,
    )
    .filter((_, place) => place !== index);
  const loopStart = index < drawing.loopStart ? drawing.loopStart - 1 : drawing.loopStart;
  const loopEnd = index <= drawing.loopEnd ? drawing.loopEnd - 1 : drawing.loopEnd;
  return looped({ ...drawing, nodes }, loopStart, Math.max(loopStart, loopEnd));
}

/** ⛔ Node `index` changed by `change` (its kind, curve, setting, a typed length or level). */
export function changedNode(
  drawing: MsegDrawing,
  index: number,
  change: Partial<MsegNodeView>,
): MsegDrawing {
  const nodes = drawing.nodes.map((node, place) =>
    place === index
      ? {
          duration: clamp(change.duration ?? node.duration, 0, LONGEST),
          level: clamp(change.level ?? node.level, -1, 1),
          kind: clamp(Math.round(change.kind ?? node.kind), 0, SEGMENT_KINDS.length - 1),
          curve: clamp(change.curve ?? node.curve, -1, 1),
          setting: clamp(change.setting ?? node.setting, 0, 1),
        }
      : node,
  );
  return { ...drawing, nodes };
}

/** ⛔ The loop set to segments `start ..= end` (held inside the envelope). */
export function withLoop(drawing: MsegDrawing, start: number, end: number): MsegDrawing {
  return looped(drawing, start, end);
}
