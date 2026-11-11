/**
 * ⛔ **A row's action, as a cell of the explorer's grids** — TASK-437I's axe pass (see `grid.ts`).
 *
 * The kit's icon (`IconButton` or `IconToggle`) inside, looking exactly as it did; the cell gives
 * it its column. ⚠ Where the action is **disabled** the button takes no focus, so the cell takes
 * it in the button's place (`tab`) and carries the button's own tooltip (`tip`) — a producer
 * walking to it is told why it cannot act, never skipped past it.
 */

import type { ReactNode } from 'react';

interface Props {
  /** Its column, `aria-colindex`: the same column in every row, a ragged row's gaps and all. */
  readonly col: number;
  /** ⛔ 0 for the grid's one tab stop, -1 for every other cell — read only while `disabled`. */
  readonly tab: 0 | -1;
  /** Whether the action inside is disabled. */
  readonly disabled?: boolean;
  /**
   * What the action's tooltip says while it is disabled: the kit's `tipOf` (its name, then
   * why), the words the kit's `IconButton` puts on the button, so the cell in its place says
   * the same.
   */
  readonly tip?: string;
  readonly children: ReactNode;
}

export function GridCell({ col, tab, disabled = false, tip, children }: Props) {
  return (
    <span
      role="gridcell"
      className="wavelyne-browser-cell"
      aria-colindex={col}
      tabIndex={disabled ? tab : undefined}
      data-tip={disabled ? tip : undefined}
    >
      {children}
    </span>
  );
}
