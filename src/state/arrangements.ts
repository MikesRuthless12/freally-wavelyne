/**
 * ⛔⛔ **SEVERAL ARRANGEMENTS IN ONE PROJECT, AND MERGING THEM** — TASK-437S
 * (FL Studio's playlist arrangements, by function).
 *
 * The picker in the arrangement's toolbar reads the list from the seam's view
 * (`ArrangementView.arrangements`, Rust's `arrangements::entries`) and sends
 * every edit through `arrangements_edit`: switch, new, copy, rename, delete and
 * merge, each one operation. ⚠ A project that has only ever had one arrangement
 * has no list: the page shows it as *"Arrangement 1"* in the producer's
 * language, and names it so when the list is first made (`firstName`).
 *
 * ⛔ A switch, a new arrangement and a copy are nobody's undo step (Rust's
 * `History`): `Ctrl+Z` never flips the timeline. Each arrangement keeps its own
 * steps; a rename, a delete and a merge are undone like any edit.
 */

import type { ArrangementEntry } from '../bindings/ArrangementEntry';
import type { ArrangementView } from '../bindings/ArrangementView';
import type { ArrangementsEdit } from '../bindings/ArrangementsEdit';

import { nextNumber, projectChanged, refuseArrangement } from './arrangement';
import { commitSeam } from './commit';

/** ⛔ The entry the page draws for a project with no list yet. */
export const ONLY = 'only';

/** Every arrangement the view lists — empty for a project of one. */
export function entriesOf(view: ArrangementView | undefined): readonly ArrangementEntry[] {
  return view?.arrangements ?? [];
}

/** The id of the one on the timeline, or {@link ONLY}. */
export function currentOf(view: ArrangementView | undefined): string {
  return entriesOf(view).find((entry) => entry.current)?.id ?? ONLY;
}

/**
 * ⛔ **A name no arrangement has yet** — the highest number in use plus one, as
 * the markers are named ([[nextNumber]]), so a deleted one never makes the next
 * a duplicate. `named` turns a number into the producer's words
 * (*"Arrangement 3"*).
 */
export function nextName(
  entries: readonly Pick<ArrangementEntry, 'name'>[],
  named: (number: number) => string,
): string {
  return named(
    nextNumber(
      entries.map((entry) => entry.name),
      Math.max(1, entries.length),
    ),
  );
}

/**
 * ⛔ **One edit of the arrangements** — one operation. ⚠ A refusal is shown
 * where every arrangement gesture's is (`refuseArrangement`), so the newest
 * gesture on the surface owns it (`state/commit.ts`).
 */
export async function editArrangements(
  edit: ArrangementsEdit,
  firstName: string,
): Promise<boolean> {
  if (!(await commitSeam('arrangements_edit', { edit, firstName }, refuseArrangement))) {
    return false;
  }
  await projectChanged();
  return true;
}

/** Puts another arrangement on the timeline. */
export function switchTo(id: string, firstName: string): Promise<boolean> {
  return editArrangements({ do: 'switch', id }, firstName);
}

/**
 * ⛔ **Deletes the arrangement on the timeline** — FL's delete, by function:
 * the next one (or the one before, for the last) goes on the timeline first,
 * then this one goes. ⚠ The switch is nobody's undo step; the delete is one,
 * and its undo brings every clip back.
 */
export async function deleteCurrent(
  entries: readonly ArrangementEntry[],
  firstName: string,
): Promise<boolean> {
  const at = entries.findIndex((entry) => entry.current);
  const doomed = entries[at];
  const neighbour = entries[at + 1] ?? entries[at - 1];
  if (doomed === undefined || neighbour === undefined) return false;
  if (!(await switchTo(neighbour.id, firstName))) return false;
  return editArrangements({ do: 'remove', id: doomed.id }, firstName);
}
