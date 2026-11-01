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

import { readAttention, shareAttention } from '../../state/across';
import { closeEditor, openClip, openPart } from '../../state/editor';
import { closeAudioEditor, openAudioClip } from '../../state/audioEditor';

/** Which editor a clip opens. ⚠ `none` is a real answer — see [`editorFor`]. */
export type EditorKind = 'roll' | 'drums' | 'audio' | 'none';

/** What the routing rule needs to know about a clip. ⚠ A subset of `ArrangementClip`. */
export interface Routable {
  /** Its identity — ⚠ a part's source id when `content` is `part`. */
  readonly id: string;
  /**
   * `audio` or `midi` — ⛔ or `part`: a Pattern Rack row's notes, which have no
   * clip because nothing is placed yet (TASK-387B).
   */
  readonly content: string;
  /** ⛔ Whether the track it sits on is a drum kit — TASK-057. */
  readonly drumKit?: boolean;
  /** ⛔ The track a `part` plays on — TASK-387B. A clip's track is its own. */
  readonly track?: string;
}

/**
 * ⛔ **Which editor this clip opens.**
 *
 * ⚠ Three answers, and this is the only place any of them is decided. The
 * drum grid is the third: a MIDI clip on a track whose notes are a KIT. The kit
 * is a property of the track rather than of the clip — see `Track::drum_kit` —
 * so every clip on a drum track opens the grid, which is what a producer means
 * by "my drum track".
 */
export function editorFor(clip: Routable): EditorKind {
  // ⛔ **A blank clip opens NOTHING** — owner instruction, 2026-08-29. It is a
  // span waiting for a take, so there is no waveform to edit and no pattern to
  // draw notes in. ⚠ Falling through to the roll would open a piano roll on an
  // audio clip, and falling through to the audio editor would open a waveform
  // view of a file that does not exist.
  if (clip.content === 'blank') return 'none';
  if (clip.content === 'audio') return 'audio';
  return clip.drumKit === true ? 'drums' : 'roll';
}

/**
 * ⛔ **Opens the editor this clip belongs in.**
 *
 * Answers whether it opened; a refusal is left in the store of the editor that
 * refused it, where the panel shows it.
 */
export async function openEditorFor(clip: Routable, share = true): Promise<boolean> {
  // ⛔ **And every other window opens it too** — TASK-063A, FR-008. If the
  // editor is out on a second display, that is the window a double-click has to
  // reach; without this, detaching the editor detaches it from the one gesture
  // that fills it.
  //
  // ⚠ `share` is `false` when this call IS the answer to another window's
  // event. The emitter hears its own event, so a listener that emitted again
  // would put two windows in a loop — see `state/across.ts`.
  if (share) {
    // ⚠ The selection is left as it was: opening a clip has not changed which
    // track a producer is working on.
    void readAttention().then((held) => {
      void shareAttention({
        selected: held?.selected ?? null,
        clip: {
          id: clip.id,
          content: clip.content,
          drumKit: clip.drumKit === true,
          // ⚠ A part's track rides with it, so the other window opens the same notes.
          ...(clip.track === undefined ? {} : { track: clip.track }),
        },
      });
    });
  }
  const kind = editorFor(clip);
  // ⛔ **Nothing opens, and nothing that was open closes either.** A
  // double-click on a span waiting for a take is not a request to put away the
  // clip the producer was working on.
  if (kind === 'none') return false;
  if (kind === 'audio') {
    closeEditor();
    return openAudioClip(clip.id);
  }
  // ⚠ The roll and the grid are two views of ONE open clip and ONE store —
  // which is what makes their gestures, shortcuts and undo granularity the same
  // by construction rather than by discipline. The `Editor` region picks the
  // panel from the kit flag the view carries.
  closeAudioEditor();
  // ⛔⛔ **A Pattern Rack row's part opens HERE too** — TASK-387B (owner,
  // 2026-10-31: *"when i go to edit a Guitar … the button does nothing"*). The
  // same two editors, on the notes rather than on a clip; a part with no track
  // named is a caller's bug, refused rather than guessed.
  if (clip.content === 'part') {
    return clip.track === undefined ? false : openPart(clip.id, clip.track);
  }
  return openClip(clip.id);
}
