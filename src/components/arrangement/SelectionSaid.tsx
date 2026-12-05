/**
 * ⛔ **WHAT IS SELECTED, SAID** — TASK-1343 (the owner, 2026-12-04: *"REALLY GOOD" accessibility …
 * for the blind*).
 *
 * The timeline is a named, focusable region a screen reader announces as *Timeline* and nothing
 * more: the clips are pixels on a canvas. This line says the selection whenever it changes, so
 * the clip a key or a click moved to is heard: its name, its track and its bar; how many, when
 * there are several; that one is selected, when it lies outside the window drawn.
 *
 * ⚠ An `<output>`: a polite live region by its own role, read when its words change and never
 * interrupting. Hidden on screen (`wavelyne-visually-hidden`), never `display: none`, which would
 * take it out of the accessibility tree too.
 */
import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';

import { useArrangement } from '../../state/seam';
import { selectionSaid } from './selectionWords';

/** The live line itself, under the timeline. */
export function SelectionSaid() {
  const { t } = useTranslation();
  const view = useArrangement((state) => state.view);
  const clips = useArrangement((state) => state.clips);
  const selection = useArrangement((state) => state.selection);
  const said = useMemo(() => selectionSaid(view, clips, selection), [view, clips, selection]);
  return (
    <output className="wavelyne-visually-hidden" data-testid="arrangement-selection-said">
      {'params' in said ? t(said.key, said.params) : t(said.key)}
    </output>
  );
}
