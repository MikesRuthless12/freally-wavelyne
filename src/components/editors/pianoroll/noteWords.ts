/**
 * ⛔ What the piano roll's selection is, in words (TASK-1343): the catalogue key and its values
 * that `NotesSaid` reads out. See `NotesSaid.tsx`.
 */
import type { EditorView } from '../../../bindings/EditorView';
import type { TimeSigMark } from '../../../bindings/TimeSigMark';
import { barBeatAt } from '../../../lib/bars';
import { pitchName } from '../../../lib/notes';

/** What the line says, as a catalogue key and its values. */
export type NotesWords =
  | { key: 'editor.said.none' }
  | {
      key: 'editor.said.one';
      params: { note: string; bar: number; beat: number; velocity: number };
    }
  | { key: 'editor.said.many'; params: { count: number } };

/**
 * The selection in words: nothing; one note by its name, its bar and beat and its velocity; or
 * how many. ⚠ The bar is the song's, as the roll's ruler numbers it: the note's tick plus the
 * clip's place in the song (`offset`, 0 for a rack part, which counts from its own start), on the
 * song's time-signature map (4/4 where there is none).
 */
export function notesSaid(
  view: EditorView | undefined,
  selection: readonly string[],
  offset: number,
  signatures: readonly TimeSigMark[],
): NotesWords {
  if (selection.length === 0) return { key: 'editor.said.none' };
  const only =
    selection.length === 1 ? view?.notes.find((note) => note.id === selection[0]) : undefined;
  if (only === undefined || view === undefined) {
    return { key: 'editor.said.many', params: { count: selection.length } };
  }
  const { bar, beat } = barBeatAt(only.startTick + offset, view.ppq, signatures);
  return {
    key: 'editor.said.one',
    params: { note: pitchName(only.pitch), bar, beat, velocity: only.velocity },
  };
}
