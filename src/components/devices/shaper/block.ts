/**
 * ⛔ **WAVELYNE SHAPER'S BLOCK, CHANGED ONE THING AT A TIME** — TASK-654. Each a new block from
 * the old, so every write is the whole block built on the block the face read (`shaper_state_set`
 * compares it), and one edit is one undo step. ⚠ No React (`block.test.ts`).
 */

import type { ShaperBlock } from '../../../bindings/ShaperBlock';
import type { ShaperLanes } from '../../../bindings/ShaperLanes';
import type { ShaperPoint } from '../../../bindings/ShaperPoint';
import type { ShaperSlot } from '../../../bindings/ShaperSlot';

/** Bands per shaper — `state::BANDS`. */
export const BANDS = 3;
/** The bank's slots — `state::BANK_SLOTS`. */
export const BANK_SLOTS = 11;

/** ⛔ **What the editor draws on**: a lane of one band of one kind, or a bank slot. */
export type Target =
  | { readonly on: 'lane'; readonly kind: number; readonly lane: number; readonly band: number }
  | { readonly on: 'slot'; readonly slot: number };

/** A lane's bands, always [[BANDS]] long. */
function bandsOf(lanes: ShaperLanes | undefined, lane: number): (ShaperPoint[] | null)[] {
  const held = (lane === 0 ? lanes?.a : lanes?.b) ?? [];
  return Array.from({ length: BANDS }, (_, band) => held[band] ?? null);
}

/** ⛔ The curve band `band` of `kind`'s lane `lane` holds of its own, or `null` (it follows). */
export function ownCurve(
  block: ShaperBlock,
  kind: number,
  lane: number,
  band: number,
): ShaperPoint[] | null {
  return bandsOf(block.curves[kind], lane)[band] ?? null;
}

/**
 * ⛔ **Which band's curve band `band` plays** — its own, else the nearest band below with one;
 * `null` for the kind's default.
 */
export function playsBand(
  block: ShaperBlock,
  kind: number,
  lane: number,
  band: number,
): number | null {
  const bands = bandsOf(block.curves[kind], lane);
  for (let at = Math.min(band, BANDS - 1); at >= 0; at -= 1) {
    if (bands[at] !== null) return at;
  }
  return null;
}

/**
 * ⛔ **The block with one lane's band drawn** (`points`) or given back to the band below and the
 * default (`null`).
 */
export function withCurve(
  block: ShaperBlock,
  kind: number,
  lane: number,
  band: number,
  points: readonly ShaperPoint[] | null,
): ShaperBlock {
  const curves = block.curves.map((lanes, at) => {
    if (at !== kind) return lanes;
    const bands = bandsOf(lanes, lane);
    bands[band] = points === null ? null : points.slice();
    const a = lane === 0 ? bands : bandsOf(lanes, 0);
    const b = lane === 1 ? bands : bandsOf(lanes, 1);
    return { a, b };
  });
  return { ...block, curves };
}

/** ⛔ The block with bank slot `slot` set, or emptied. */
export function withSlot(block: ShaperBlock, slot: number, held: ShaperSlot | null): ShaperBlock {
  const bank = Array.from({ length: BANK_SLOTS }, (_, at) => block.bank[at] ?? null);
  bank[slot] = held;
  return { ...block, bank };
}

/**
 * ⛔ **The block with `kind` moved one place** earlier (−1) or later (1) in the chain — the
 * same block when it is already at that end.
 */
export function withMoved(block: ShaperBlock, kind: string, step: -1 | 1): ShaperBlock {
  const at = block.order.indexOf(kind);
  const to = at + step;
  if (at < 0 || to < 0 || to >= block.order.length) return block;
  const order = block.order.slice();
  [order[at], order[to]] = [order[to] ?? kind, kind];
  return { ...block, order };
}

/** ⛔ The points the editor shows for `target`, from the view's playing curves and the bank. */
export function pointsAt(
  block: ShaperBlock,
  playing: readonly (readonly (readonly (readonly ShaperPoint[])[])[])[],
  target: Target,
): readonly ShaperPoint[] | null {
  if (target.on === 'slot') return block.bank[target.slot]?.points ?? null;
  return playing[target.kind]?.[target.lane]?.[target.band] ?? null;
}

/** ⛔ The block with `target`'s curve replaced by `points`. */
export function withPoints(
  block: ShaperBlock,
  target: Target,
  points: readonly ShaperPoint[],
): ShaperBlock {
  if (target.on === 'lane') {
    return withCurve(block, target.kind, target.lane, target.band, points);
  }
  const held = block.bank[target.slot];
  if (held === null || held === undefined) return block;
  return withSlot(block, target.slot, { ...held, points: points.slice() });
}
