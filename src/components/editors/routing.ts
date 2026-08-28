/**
 * ⛔ **THE routing rule** — TASK-055A, FR-021.
 *
 * *"One routing rule, in one place. Double-clicking a clip opens **its** kind of
 * editor: MIDI → piano roll, drum-kit MIDI → drum grid, audio → this."*
 *
 * ⛔ **One place, and this is it.** The arrangement's job is to say *which
 * clip*; the panels' job is to draw what they are given. Neither may decide
 * which one opens, because a second surface that opens clips — the browser, a
 * take lane, a keyboard shortcut — would then have to make the same decision
 * again and could make it differently.
 *
 * ⚠ **Opening one CLOSES the other.** The Editor region draws one panel; two
 * stores both holding a view would leave the closed editor's clip open behind
 * it, so an edit made afterwards would land on a clip nobody could see.
 */

import { closeEditor, openClip } from '../../state/editor';
import { closeAudioEditor, openAudioClip } from '../../state/audioEditor';

/** Which editor a clip opens. */
export type EditorKind = 'roll' | 'audio';

/** What the routing rule needs to know about a clip. ⚠ A subset of `ArrangementClip`. */
export interface Routable {
  /** Its identity. */
  readonly id: string;
  /** `audio` or `midi`. */
  readonly content: string;
}

/**
 * ⛔ **Which editor this clip opens.**
 *
 * ⚠ The drum grid (TASK-057) is a third answer for a MIDI clip on a drum-kit
 * track, and it belongs HERE — one more branch in this function — rather than
 * anywhere a clip is double-clicked.
 */
export function editorFor(clip: Routable): EditorKind {
  return clip.content === 'audio' ? 'audio' : 'roll';
}

/**
 * ⛔ **Opens the editor this clip belongs in.**
 *
 * Answers whether it opened; a refusal is left in the store of the editor that
 * refused it, where the panel shows it.
 */
export async function openEditorFor(clip: Routable): Promise<boolean> {
  if (editorFor(clip) === 'audio') {
    closeEditor();
    return openAudioClip(clip.id);
  }
  closeAudioEditor();
  return openClip(clip.id);
}
