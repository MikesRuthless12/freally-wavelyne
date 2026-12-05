/**
 * ⛔ What the arrangement's selection is, in words (TASK-1343): the catalogue key and its values
 * that `SelectionSaid` reads out. See `SelectionSaid.tsx`.
 */
import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { ArrangementView } from '../../bindings/ArrangementView';
import { barBeatAt } from '../../lib/bars';

/** What the line says, as a catalogue key and its values. */
export type Said =
  | { key: 'arrangement.said.none' }
  | { key: 'arrangement.said.oneElsewhere' }
  | { key: 'arrangement.said.one'; params: { name: string; track: string; bar: number } }
  | { key: 'arrangement.said.many'; params: { count: number } };

/** The selection in words: nothing, one clip by name, track and bar, or how many. */
export function selectionSaid(
  view: ArrangementView | undefined,
  clips: readonly ArrangementClip[],
  selection: readonly string[],
): Said {
  if (selection.length === 0) return { key: 'arrangement.said.none' };
  if (selection.length > 1)
    return { key: 'arrangement.said.many', params: { count: selection.length } };
  const only = clips.find((clip) => clip.id === selection[0]);
  if (only === undefined || view === undefined) return { key: 'arrangement.said.oneElsewhere' };
  const track = view.tracks.find((candidate) => candidate.id === only.trackId)?.name ?? '';
  const { bar } = barBeatAt(only.startTick, view.ppq, view.timeSigMap);
  return { key: 'arrangement.said.one', params: { name: only.name, track, bar } };
}
