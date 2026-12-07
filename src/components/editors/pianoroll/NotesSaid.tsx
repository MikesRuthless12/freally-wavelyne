/**
 * ⛔ **WHAT IS SELECTED IN THE ROLL, SAID** — TASK-1343 (the owner, 2026-12-04: *"REALLY GOOD"
 * accessibility … for the blind*).
 *
 * The roll is a named, focusable region with its own keys, but its notes are drawn on a canvas,
 * so a screen reader heard the region's name and nothing of the note a key moved to. This line
 * says the selection whenever it changes: the note's name, its bar and beat on the song and its
 * velocity; how many, when there are several.
 *
 * ⚠ An `<output>`: a polite live region by its own role. Hidden on screen
 * (`wavelyne-visually-hidden`), never `display: none`, which would hide it from a screen reader
 * too. The same line as the arrangement's (`arrangement/SelectionSaid.tsx`).
 */
import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';

import { useArrangement } from '../../../state/arrangement';
import { songOffset, useEditor } from '../../../state/editor';
import { notesSaid } from './noteWords';

/** The live line itself, inside the roll. */
export function NotesSaid() {
  const { t } = useTranslation();
  const view = useEditor((state) => state.view);
  const selection = useEditor((state) => state.selection);
  const signatures = useArrangement((state) => state.view?.timeSigMap);
  // ⚠ Read so the line follows the clip when it moves on the song (`songOffset` reads them).
  const clips = useArrangement((state) => state.clips);
  const said = useMemo(
    () =>
      notesSaid(
        view,
        selection,
        view === undefined ? 0 : (songOffset(view) ?? 0),
        signatures ?? [],
      ),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `clips` is what `songOffset` reads.
    [view, selection, signatures, clips],
  );
  return (
    <output className="wavelyne-visually-hidden" data-testid="roll-selection-said">
      {'params' in said ? t(said.key, said.params) : t(said.key)}
    </output>
  );
}
