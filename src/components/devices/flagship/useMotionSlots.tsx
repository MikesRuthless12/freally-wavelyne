/**
 * ⛔ **The modulation rail's editors, on the device's one block** — TASK-654: the rhythm's pattern,
 * the steps and the drawn cycle (`MotionEditor.tsx`), each under the section that names it
 * (`layouts.ts`' `modulationRail`), all on one read of the block (`useMotionBlock`). ⚠ A write the
 * device refuses is said under the editor that made it.
 */

import type { ReactNode } from 'react';

import type { ValueOf } from './layout';
import { DrawnEditor, RhythmPattern, StepsEditor } from './MotionEditor';
import { useMotionBlock } from './useMotionBlock';

export function useMotionSlots(
  type: string,
  track: string,
  device: string,
  value: ValueOf,
): Readonly<Record<string, ReactNode>> {
  const state = useMotionBlock(track, device);
  const refused =
    state.refused === null ? null : (
      <p className="wavelyne-field-warning" role="alert" data-testid={`${type}-motion-refused`}>
        {state.refused}
      </p>
    );
  return {
    pattern: (
      <>
        <RhythmPattern
          device={device}
          state={state}
          grid={value('grid')}
          bars={value('bars')}
          testId={`${type}-pattern`}
        />
        {refused}
      </>
    ),
    steps: (
      <>
        <StepsEditor state={state} count={value('steps')} testId={`${type}-steps`} />
        {refused}
      </>
    ),
    drawn: (
      <>
        <DrawnEditor state={state} testId={`${type}-drawn`} />
        {refused}
      </>
    ),
  };
}
