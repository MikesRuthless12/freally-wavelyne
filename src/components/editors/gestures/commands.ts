/**
 * ⛔ **What the editor keys mean** — TASK-054, FR-021.
 *
 * ⛔ **The chords are NOT here.** `lib/shortcuts` is the one table allowed to
 * name a chord, and it says so at the top of the file: two places that both
 * know a shortcut is how a shortcut starts lying. This maps a `ShortcutId` the
 * registry already resolved onto what an editor should DO with it, which is a
 * different question and the one every surface answers identically.
 *
 * ⚠ **Nudge is in GRID UNITS, not ticks or pixels.** FR-021 says *nudge by
 * snap*, so a nudge follows whatever the producer set the grid to — and the
 * surface, which owns its grid, multiplies. A layer that returned ticks would
 * have to know what a bar is worth in a metre it cannot see.
 */

import type { ShortcutId } from '../../../lib/shortcuts';

/** What an editor was asked to do. */
export type EditorCommand =
  | { readonly kind: 'selectAll' }
  | { readonly kind: 'clearSelection' }
  | { readonly kind: 'delete' }
  /**
   * ⛔ **After**, not on top: a copy placed immediately past the end of what is
   * selected, so pressing it repeatedly extends a phrase. FR-021's `Shift+D`.
   */
  | { readonly kind: 'duplicateAfter' }
  /** ⛔ **In place**, stacking a copy on the original. FR-021's `Mod+D`. */
  | { readonly kind: 'duplicateInPlace' }
  /**
   * A nudge, in **grid steps** and **lanes**.
   *
   * ⚠ `steps` moves along the timeline by one snap unit; `lanes` moves across
   * — a track in the arrangement, a semitone in the piano roll, a drum voice in
   * the grid. One command, three meanings, decided by whoever consumes it.
   */
  | {
      readonly kind: 'nudge';
      readonly steps: number;
      readonly lanes: number;
      /**
       * ⛔ **A bigger jump of the same kind**, and each surface decides what
       * bigger means.
       *
       * FR-021 gives `Shift+↑↓` *octave* in the piano roll. An octave is not a
       * number this layer can know: in a roll folded to a scale it is however
       * many rows that scale has, and in the arrangement it is not an octave at
       * all. So the command says *leap* and the consumer says how far — the
       * same division that lets `steps` mean a bar here and a sixteenth there.
       */
      readonly leap: boolean;
    }
  /**
   * ⛔ **One note transform** — TASK-056, FR-021.
   *
   * ⚠ **Only the five that need no argument.** Invert takes an axis and
   * stretch takes a factor, and a key that guessed either would be a key that
   * did the wrong thing quickly. Those two live in the toolbar.
   *
   * ⚠ The arrangement ignores this: there are no notes in a clip's
   * *placement*. It rides the same table so there is still one place a chord
   * becomes an editor action.
   */
  | {
      readonly kind: 'transform';
      readonly transform: 'quantize' | 'humanize' | 'legato' | 'reverse' | 'toScale';
    };

/** Every editor id, and what it asks for. ⚠ Exhaustive by construction. */
const COMMANDS: Readonly<Record<string, EditorCommand>> = {
  'editor.quantize': { kind: 'transform', transform: 'quantize' },
  'editor.humanize': { kind: 'transform', transform: 'humanize' },
  'editor.legato': { kind: 'transform', transform: 'legato' },
  'editor.reverseNotes': { kind: 'transform', transform: 'reverse' },
  'editor.toScale': { kind: 'transform', transform: 'toScale' },
  'editor.selectAll': { kind: 'selectAll' },
  'editor.clearSelection': { kind: 'clearSelection' },
  'editor.delete': { kind: 'delete' },
  'editor.duplicateAfter': { kind: 'duplicateAfter' },
  'editor.duplicateInPlace': { kind: 'duplicateInPlace' },
  'editor.nudgeLeft': { kind: 'nudge', steps: -1, lanes: 0, leap: false },
  'editor.nudgeRight': { kind: 'nudge', steps: 1, lanes: 0, leap: false },
  // ⚠ Up is NEGATIVE, because every surface here draws lane zero at the top:
  // track 1 in the arrangement, and the piano roll's highest note. A command
  // that meant "up the screen" in one and "up in pitch" in the other would be
  // the second implementation this module exists to prevent.
  'editor.moveUp': { kind: 'nudge', steps: 0, lanes: -1, leap: false },
  'editor.moveDown': { kind: 'nudge', steps: 0, lanes: 1, leap: false },
  // ⚠ FR-021's *octave*. The direction is the same; only the distance moves.
  'editor.octaveUp': { kind: 'nudge', steps: 0, lanes: -1, leap: true },
  'editor.octaveDown': { kind: 'nudge', steps: 0, lanes: 1, leap: true },
};

/**
 * What this action asks an editor to do, or `undefined` if it is not one of
 * theirs.
 *
 * ⚠ Takes the resolved `ShortcutId` rather than the event: the registry has
 * already decided which action a keystroke is, including any rebinding the
 * producer made, and deciding it twice is how the two answers drift apart.
 */
export function commandFor(action: ShortcutId): EditorCommand | undefined {
  return COMMANDS[action];
}

/** Whether an action belongs to the editors at all. */
export function isEditorAction(action: ShortcutId): boolean {
  return action in COMMANDS;
}

/**
 * ⛔ **Where a duplicate goes.**
 *
 * `duplicateAfter` places the copy one whole selection-width past the original,
 * measured from the **earliest start to the latest end** — not per item. A
 * chord of four notes duplicated after must stay a chord: shifting each note by
 * its own length would fan it out into an arpeggio, which is a different piece
 * of music.
 *
 * ⚠ Returns the offset to add, in the surface's own units. Zero for
 * `duplicateInPlace`, and zero for an empty selection so a caller can apply it
 * without checking.
 */
export function duplicateOffset(
  kind: 'duplicateAfter' | 'duplicateInPlace',
  spans: readonly { readonly start: number; readonly length: number }[],
): number {
  if (kind === 'duplicateInPlace' || spans.length === 0) return 0;
  let first = Number.POSITIVE_INFINITY;
  let last = Number.NEGATIVE_INFINITY;
  for (const span of spans) {
    first = Math.min(first, span.start);
    last = Math.max(last, span.start + span.length);
  }
  // ⚠ Never zero for a real selection: items of no length would otherwise
  // duplicate exactly on top of themselves and look like nothing happened.
  return Math.max(1, last - first);
}
