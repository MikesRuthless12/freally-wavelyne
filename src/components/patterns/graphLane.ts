/**
 * ⛔ **Which value the rack's graph draws** — TASK-398C: a step's velocity,
 * pan, fine pitch, chance or spread, chosen under the selected row.
 *
 * ⚠ **The page's, never the project's** — `state/patternrack.ts`'s rule for
 * the open pattern and the lane's row: a view a producer is looking at, not
 * something a peer or a file has. One choice for the whole rack, so moving to
 * another row keeps the value being drawn (FL's graph keeps its tab too).
 */

import { create } from 'zustand';

import type { Lane } from './rackLayout';

export const useGraphLane = create<{ readonly lane: Lane }>(() => ({ lane: 'velocity' }));

/** Draws `lane` in the graph. */
export function chooseLane(lane: Lane): void {
  useGraphLane.setState({ lane });
}

/** ⚠ Test seam. */
export function resetGraphLaneForTest(): void {
  useGraphLane.setState({ lane: 'velocity' });
}
