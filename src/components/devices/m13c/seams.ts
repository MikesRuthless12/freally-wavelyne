/**
 * ⛔ **WHAT THE SEAMS' EDITORS WORK OUT** — TASK-654's seams: where a Stutter lane's blocks start
 * (where the device reads a lock), and the order a Lo-Fi's six modules run in. ⚠ Apart from the
 * components, so each is tested alone.
 */

import type { LoFiModulesView } from '../../../bindings/LoFiModulesView';

/** A step's bit in a lane's mask. */
function has(mask: number, step: number): boolean {
  return (mask & (2 ** step)) !== 0;
}

/**
 * ⛔ **The steps a lane's blocks start on**, within the pattern's `steps` — where the device reads
 * a lock (`stutter::block_at`): a start bit, or the lane coming on after a step off.
 */
export function blockStarts(on: number, start: number, steps: number): number[] {
  const out: number[] = [];
  for (let step = 0; step < steps; step += 1) {
    if (!has(on, step)) continue;
    if (step === 0 || has(start, step) || !has(on, step - 1)) out.push(step);
  }
  return out;
}

/**
 * ⛔ **A Lo-Fi's six modules in the order they run** — `names` in the face's numbering (Surface
 * first, then the five the order moves); Surface first or last by its routing, the five in the
 * device's order between — or, before the order is read, the face's own numbering.
 */
export function runOrder<T extends string>(
  names: readonly T[],
  view: LoFiModulesView | null,
  surfaceFirst: boolean,
): T[] {
  const surface = names[0];
  if (view === null || surface === undefined) return [...names];
  const five = view.order.flatMap((module) => {
    const name = names[module];
    return name === undefined || module === 0 ? [] : [name];
  });
  return surfaceFirst ? [surface, ...five] : [...five, surface];
}
