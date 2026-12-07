/**
 * ⛔⛔ **THE NOTES IN FLIGHT — A DRAGGED NOTE, AND ITS VELOCITY, DRAWN WHERE IT IS
 * GOING** — TASK-437E (the owner, 2026-11-04: *"the velocity for that note should follow
 * where the note is dragged to"*).
 *
 * ▶ The roll drew nothing move until the release, and the lanes under it (velocity,
 * deviation, chance) the same, so a note dragged across the bar left its velocity bar
 * behind until it landed. While a gesture is in flight, the roll writes here what it
 * would do — notes moved, resized, copied, swept away, or drawn — and the roll and every
 * lane draw `previewNotes(view.notes)` each frame. The edit still lands as ONE operation
 * on release, and the preview is cleared then (and on a cancel).
 *
 * ⚠ A module, not a store: it changes every pointer move and only the animation loops
 * read it, so nothing re-renders for it.
 */

import type { EditorNote } from '../../../bindings/EditorNote';

/** Where a note is going: any of its placement fields. */
export type Placement = Partial<Pick<EditorNote, 'startTick' | 'lengthTicks' | 'pitch'>>;

export interface RollPreview {
  /** Notes moved or resized in place, by id. */
  readonly moved?: ReadonlyMap<string, Placement>;
  /** Copies about to be made (a copy-drag): each an existing note, placed anew. */
  readonly copies?: readonly { readonly of: string; readonly to: Placement }[];
  /** Notes about to be erased (a sweep). */
  readonly erased?: ReadonlySet<string>;
  /** A note about to be drawn (a draw-drag). */
  readonly drawn?: EditorNote;
  /** ⛔ TASK-437R: the notes a paint stroke has laid so far. */
  readonly painted?: readonly EditorNote[];
  /** ⛔ TASK-437R: the chance a mute stroke is about to give each note it crossed. */
  readonly muted?: ReadonlyMap<string, number>;
}

let current: RollPreview | null = null;

export function setRollPreview(preview: RollPreview | null): void {
  current = preview;
}

export function clearRollPreview(): void {
  current = null;
}

/**
 * ⛔ The notes as they are about to be: moved and resized ones at their new place (their
 * velocity, chance and deviation kept — they are the same notes), copies beside their
 * originals (each `copy:<id>`), swept ones gone, a drawn one added. ⚠ The same array when
 * nothing is in flight, so a lane's frame costs nothing extra at rest.
 */
export function previewNotes(notes: readonly EditorNote[]): readonly EditorNote[] {
  const preview = current;
  if (preview === null) return notes;
  const out: EditorNote[] = [];
  const byId = new Map(notes.map((note) => [note.id, note] as const));
  for (const note of notes) {
    if (preview.erased?.has(note.id) === true) continue;
    const to = preview.moved?.get(note.id);
    const placed = to === undefined ? note : { ...note, ...to };
    const chance = preview.muted?.get(note.id);
    out.push(chance === undefined ? placed : { ...placed, chance });
  }
  for (const copy of preview.copies ?? []) {
    const of = byId.get(copy.of);
    if (of !== undefined) out.push({ ...of, ...copy.to, id: `copy:${of.id}` });
  }
  if (preview.drawn !== undefined) out.push(preview.drawn);
  if (preview.painted !== undefined) out.push(...preview.painted);
  return out;
}
