/**
 * ⛔ **The Drum Map's arithmetic** — TASK-380B: the presets' and pieces' names
 * and order, a target as the row's select names it, and the whole map with one
 * change. ⚠ No React: asserted without mounting anything.
 */
import type { DrumMap } from '../../../bindings/DrumMap';
import type { DrumMapPreset } from '../../../bindings/DrumMapPreset';
import type { DrumMapTarget } from '../../../bindings/DrumMapTarget';
import type { DrumPiece } from '../../../bindings/DrumPiece';
import type { EditorDrumMap } from '../../../bindings/EditorDrumMap';

/** The layouts a part can be read by, by their makers' names (proper names). */
export const PRESET_NAMES: Readonly<Record<DrumMapPreset, string>> = {
  generalMidi: 'General MIDI',
  abletonDrumRack: 'Ableton Drum Rack',
  flStudioFpc: 'FL Studio FPC',
  logicDrummer: 'Logic Drummer',
  toontrack: 'EZdrummer / Superior Drummer',
  addictiveDrums: 'Addictive Drums',
};

/** Every piece, in the Drum Map's order (`drummap::KitPiece::ALL`). */
export const PIECES: readonly DrumPiece[] = [
  'kick',
  'snare',
  'crossStick',
  'rimshot',
  'hatClosed',
  'hatOpen',
  'hatPedal',
  'tom1',
  'tom2',
  'tom3',
  'tom4',
  'crashLeft',
  'crashRight',
  'ride',
  'rideBell',
  'china',
  'splash',
  'cowbell',
];

/** A target as the row's select names it. */
export const keyOf = (target: DrumMapTarget): string =>
  target.type === 'piece' ? target.piece : target.type;

/** The select's value back as a target. */
export function targetOf(key: string): DrumMapTarget {
  if (key === 'notOnKit' || key === 'bassline') return { type: key };
  return { type: 'piece', piece: key as DrumPiece };
}

/**
 * ⛔ **The map as it stands, with one change** — every row the producer
 * changed kept, `row` set (or, `null`, back to the preset's), the preset
 * swapped when asked. ⚠ The model drops a row that reads as the preset does.
 */
export function mapWith(
  view: EditorDrumMap,
  change: {
    readonly preset?: DrumMapPreset;
    readonly row?: readonly [number, DrumMapTarget | null];
  },
): DrumMap {
  const rows = view.rows
    .filter((row) => row.changed && row.note !== change.row?.[0])
    .map((row) => ({ note: row.note, target: row.target }));
  const set = change.row?.[1];
  if (change.row !== undefined && set != null) rows.push({ note: change.row[0], target: set });
  rows.sort((a, b) => a.note - b.note);
  return { preset: change.preset ?? view.preset, rows };
}
