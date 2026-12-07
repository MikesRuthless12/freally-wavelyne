/**
 * ⛔⛔ **WHICH SURFACE A MENU ITEM ACTS ON** — and why it cannot be asked at
 * press time.
 *
 * `useShortcuts` decides between the arrangement and the piano roll by looking
 * at `document.activeElement`: two editors answer the same gestures, and focus
 * is what says which one the producer means. ⚠ **Opening a menu moves focus to
 * the menu**, so by the time an item is pressed the answer is always "not the
 * roll" — *Quantize* chosen while working in the piano roll would quantise
 * clips in the arrangement instead, silently.
 *
 * ▶ `Menu` calls [`rememberSurface`] as it opens, before focus moves.
 *
 * ⚠ **Module state rather than a store**, because nothing renders from it. It is
 * read once, microseconds later, by the item that was pressed.
 */
import { commandFor } from '../editors/gestures/commands';
import { runEditorCommand } from '../../state/arrangement';
import { runRollCommand } from '../../state/editor';

import type { ShortcutId } from '../../lib/shortcuts';

/** The region the editor gesture set is dispatched into. */
const ROLL = '[data-testid="region-editor"]';

let openedInRoll = false;

/** Records where focus was, at the instant a menu opened. */
export function rememberSurface(): void {
  openedInRoll = document.activeElement?.closest(ROLL) != null;
}

/**
 * Runs an editor gesture against the surface that was focused when the menu
 * opened.
 *
 * ⚠ `runRollCommand` answers `false` when no clip is open, so the arrangement
 * still gets it — the same fallback `useShortcuts` relies on.
 */
export function runFromMenu(action: ShortcutId): void {
  const command = commandFor(action);
  if (command === undefined) return;
  if (openedInRoll && runRollCommand(command)) return;
  runEditorCommand(command);
}

// ⚠ **`resetSurfaceForTest` was here and is gone — 2026-09-15.** It was a test
// seam **no test ever called**, which is the same shape `src/test/setup.ts`
// already records having deleted: *"three exported symbols read as live
// wiring"*. ▶ A seam with no user is not protection, it is a claim that
// something is being reset.
