/**
 * ⛔⛔ **THE ARRANGEMENT'S PICKER** — TASK-437O (the owner, 2026-11-04: *"i also
 * want to ensure that the patterns you can click and put into the actual
 * arrangement view like you can in FL Studio"*).
 *
 * What a producer can paint (`palette::palette` in Rust: the rack's patterns,
 * the MIDI patterns, the audio clips), which one is current, and whether the
 * list is shown. ⚠ The page's, never the project's — like the rack's open
 * pattern: two windows may paint two different things.
 *
 * ⛔ **Picking one chooses the paint tool**, so *pick, then click the lane* is
 * the whole gesture; the tool can be changed back like any other.
 *
 * ⛔⛔ **THE PICK IS NEVER LOST** — TASK-901 (the owner, 2026-11-16: *"ensure that
 * when you add a pattern, that when you click it in the history, that you can
 * always click to draw it in the arrangement view when the drawing tool is
 * selected"*; *the history* is the pattern list). ▶ Only a press in this list
 * picked: a pattern added in the Pattern Rack, or pressed in its chooser, was
 * never the pick, so the Draw and Paint tools placed nothing and said nothing
 * (the release build over CDP). Now:
 *
 * - the pattern the producer opens or adds in the rack is the pick
 *   ([[pickPattern]]), the tool left as it is;
 * - a read of the list never takes the pick away ([[refreshPalette]]): a
 *   pattern that undo removed is not painted, and is the pick again when redo
 *   brings it back;
 * - the pick is every window's ([[followPicks]]): Rust keeps it beside the
 *   attention (`paint_pick`), so a rack in a window of its own picks for the
 *   arrangement in the main one;
 * - where it cannot be painted, [[whyNot]] names the sentence that says why.
 */

import { create } from 'zustand';

import type { ClipPalette } from '../bindings/ClipPalette';
import type { PaletteItem } from '../bindings/PaletteItem';
import { callBackend } from '../lib/backend';

import { edit, setTool } from './arrangement';
import { onSnapshot } from './meters';
import { claimPreview } from './preview';

/** ⛔ Which entries the list shows (TASK-437S, FL's picker filter by function). */
export type PickerFilter = 'all' | 'rack' | 'pattern' | 'audio';
/** ⛔ How it orders them: the project's own order, or by name, length or use. */
export type PickerSort = 'project' | 'name' | 'length' | 'uses';

export const PICKER_FILTERS: readonly PickerFilter[] = ['all', 'rack', 'pattern', 'audio'];
export const PICKER_SORTS: readonly PickerSort[] = ['project', 'name', 'length', 'uses'];

/** An entry's key: its kind and its id, since a pattern and a clip may share neither. */
export function keyOf(item: Pick<PaletteItem, 'kind' | 'id'>): string {
  return `${item.kind}:${item.id}`;
}

interface PickerStore {
  /** What can be painted, in the model's order. */
  readonly items: readonly PaletteItem[];
  /** The current entry's key, or `null` for none yet. */
  readonly current: string | null;
  /** Whether the list is drawn beside the tracks. */
  readonly shown: boolean;
  /** ⛔ TASK-437S: which kind it shows, whether only the unused, and in what order. */
  readonly filter: PickerFilter;
  readonly unused: boolean;
  readonly sort: PickerSort;
}

export const usePicker = create<PickerStore>(() => ({
  items: [],
  current: null,
  shown: true,
  filter: 'all',
  unused: false,
  sort: 'project',
}));

/**
 * ⛔⛔ **WHAT THE LIST SHOWS** — the filter, *unused only* (in no arrangement yet) and the sort
 * applied. ⚠ Ties fall back to the name, so the order never flickers between reads.
 */
export function listedItems(
  state: Pick<PickerStore, 'items' | 'filter' | 'unused' | 'sort'> = usePicker.getState(),
): PaletteItem[] {
  const kept = state.items.filter(
    (item) =>
      (state.filter === 'all' || item.kind === state.filter) &&
      (!state.unused || item.placements === 0),
  );
  const byName = (left: PaletteItem, right: PaletteItem): number =>
    left.name.localeCompare(right.name);
  switch (state.sort) {
    case 'name':
      return kept.sort(byName);
    case 'length':
      return kept.sort(
        (left, right) => left.lengthTicks - right.lengthTicks || byName(left, right),
      );
    case 'uses':
      return kept.sort((left, right) => right.placements - left.placements || byName(left, right));
    case 'project':
    default:
      return kept;
  }
}

/** Shows only one kind of entry, or all. */
export function setPickerFilter(filter: PickerFilter): void {
  usePicker.setState({ filter });
}

/** Shows only the entries in no arrangement yet, or every one. */
export function setPickerUnused(unused: boolean): void {
  usePicker.setState({ unused });
}

/** Orders the list. */
export function setPickerSort(sort: PickerSort): void {
  usePicker.setState({ sort });
}

/**
 * ⛔⛔ **HEAR AN ENTRY FROM THE LIST** — TASK-437S (FL's picker previews a clip): its sound
 * through the browser's preview voice (`preview_palette`, Rust's
 * `clipaudition::palette_audition`), nothing placed. ⚠ It takes the preview's ticket.
 */
export function hearItem(item: Pick<PaletteItem, 'kind' | 'id'>): void {
  claimPreview();
  void callBackend('preview_palette', { kind: item.kind, id: item.id });
}

/** ⚠ The read in flight, and whether another was asked for while it was out. */
let reading: Promise<void> | null = null;
let again = false;

/**
 * ⛔ **Reads the list again.**
 *
 * ⛔ **It never takes the pick away** (TASK-901). ▶ It used to: a read that did
 * not list the current entry set `current` to `null` — and a read asked before
 * a pattern existed could answer after the pattern was picked, so the newest
 * pattern was un-picked by a list that had not caught up. ⚠ A stroke still never
 * paints something that was deleted: [[currentItem]] finds the pick in the list
 * or answers nothing, so an entry undo removed is not painted, and is the pick
 * again when redo brings it back.
 *
 * ⚠ **One read at a time**: asked while one is out, it is read once more when
 * that one lands, and every caller waits for the last. So the list kept is the
 * newest, and two surfaces asking on one change cost two reads at most.
 */
export function refreshPalette(): Promise<void> {
  if (reading !== null) {
    again = true;
    return reading;
  }
  const mine = (async () => {
    do {
      again = false;
      const palette = await callBackend<ClipPalette>('arrangement_palette');
      // ⚠ Whatever answered, only a list is kept.
      if (palette !== undefined && Array.isArray(palette.items)) {
        usePicker.setState({ items: palette.items });
      }
    } while (again);
  })().finally(() => {
    if (reading === mine) reading = null;
  });
  reading = mine;
  return mine;
}

/**
 * ⚠ The newest shared pick this window has taken — its own included, once Rust
 * has counted it; `null` before any is known. Module scope: one per window.
 */
let sharedSeen: number | null = null;

/** Rust's count, taken as seen: a pick at or under it is one this window already has. */
function noteShared(picked: number): void {
  sharedSeen = sharedSeen === null ? picked : Math.max(sharedSeen, picked);
}

/** ⛔ Tells Rust the pick, which keeps it for every other window (`paint_pick`). */
function sharePick(key: string): void {
  void callBackend<number>('paint_pick', { key }).then((picked) => {
    if (typeof picked === 'number') noteShared(picked);
  });
}

/** ⛔ Makes `key` the current entry, and the paint tool the pointer's. */
export function pick(key: string): void {
  usePicker.setState({ current: key });
  setTool('paint');
  sharePick(key);
}

/**
 * ⛔⛔ **THE PATTERN RACK'S PATTERN IS THE PICK** — TASK-901. The pattern the
 * producer opens in the rack's list, and the one *New pattern* makes, is what
 * the arrangement's tools paint next (`onPatternOpened` in `patternrack.ts`,
 * registered by the rack).
 *
 * ⚠ **The tool is left as it is**, unlike [[pick]]: opening a pattern to edit
 * its steps is not picking up a brush. ⚠ A rack with nothing open (`null`)
 * picks nothing and keeps the pick there was. ⚠ The list is read again, so a
 * pattern made a moment ago is known before the first press.
 */
export function pickPattern(id: string | null): void {
  if (id === null) return;
  const key = keyOf({ kind: 'rack', id });
  usePicker.setState({ current: key });
  sharePick(key);
  void refreshPalette();
}

/** The shared pick out of an attention read, or `null` where it carries none (an older Rust). */
function sharedPickOf(attention: unknown): { picked: number; key: string | null } | null {
  if (typeof attention !== 'object' || attention === null) return null;
  const paint = (attention as { paint?: unknown }).paint;
  if (typeof paint !== 'object' || paint === null) return null;
  const { picked, key } = paint as { picked?: unknown; key?: unknown };
  if (typeof picked !== 'number') return null;
  return { picked, key: typeof key === 'string' ? key : null };
}

/**
 * ⛔⛔ **TAKES A PICK MADE IN ANOTHER WINDOW** for as long as the returned
 * function is not called — the arrangement's, wherever it is drawn (TASK-901).
 *
 * ⚠ **One read per move of the attention counter**, never per frame — the way
 * a lesson's lyric ask crosses (`state/lyricLane.ts`). ⛔ A pick newer than the
 * last this window took is taken, **its first read included**: a window that
 * starts drawing an arrangement later paints what was picked before it did.
 * ⚠ This window's own pick comes back from Rust once counted, and is not taken
 * twice.
 */
export function followPicks(): () => void {
  let counter: number | null = null;
  let following = true;
  const stop = onSnapshot(({ signals }) => {
    if (signals.attention === counter) return;
    counter = signals.attention;
    void callBackend<unknown>('attention').then((attention) => {
      const shared = sharedPickOf(attention);
      if (!following || shared === null) return;
      const fresh = shared.picked > (sharedSeen ?? 0);
      noteShared(shared.picked);
      if (!fresh) return;
      usePicker.setState({ current: shared.key });
      if (shared.key !== null) void refreshPalette();
    });
  });
  return () => {
    following = false;
    stop();
  };
}

/**
 * ⛔ **The picker follows a clip pressed in the arrangement** — TASK-437Q (FL's
 * *select from playlist*): the entry whose placements point at `source` becomes
 * current, so a part is picked by pressing a copy of it. ⚠ The tool is left as
 * it is, unlike [[pick]]: pressing a clip to move it must not change what a
 * press does next.
 */
export function followClip(source: string): void {
  const { items, current } = usePicker.getState();
  const found = items.find((item) => item.sources.includes(source));
  if (found === undefined) return;
  const key = keyOf(found);
  // ⚠ Told to the other windows only when it changed: a clip is pressed far more
  // often than a different part is picked (TASK-901).
  if (key === current) return;
  usePicker.setState({ current: key });
  sharePick(key);
}

/** Shows or hides the list. */
export function showPicker(shown: boolean): void {
  usePicker.setState({ shown });
}

/** The current entry, or `undefined`. */
export function currentItem(): PaletteItem | undefined {
  const { items, current } = usePicker.getState();
  return current === null ? undefined : items.find((item) => keyOf(item) === current);
}

/**
 * ⛔ **Whether `item` can be painted on a track of `kind`.** A MIDI pattern on
 * a MIDI track, an audio clip on an audio track; a rack pattern anywhere, since
 * its rows go to their own tracks. ⚠ The model refuses the rest with a sentence
 * too — this only stops a stroke the page already knows is wrong.
 */
export function paintsOn(item: PaletteItem, kind: string): boolean {
  if (item.kind === 'rack') return item.tracks.length > 0;
  return item.kind === 'pattern' ? kind === 'midi' : kind === 'audio';
}

/** The sentences that say why a press painted nothing (`arrangement.*` in the locales). */
export type PaintRefusal =
  | 'arrangement.paintNothingPicked'
  | 'arrangement.paintNoRows'
  | 'arrangement.paintAudioOnly'
  | 'arrangement.paintMidiOnly';

/**
 * ⛔ **Why `item` cannot be painted on a track of `kind`** — the sentence's key,
 * or `null` where it can (TASK-901: *"a press that does nothing is a tool that
 * looks broken"*, and three presses did nothing).
 *
 * - nothing picked: pick one first;
 * - a Pattern Rack pattern with no rows: it has no tracks to land on yet. ⚠ It
 *   used to be told *"only on a MIDI track"*, on a MIDI track;
 * - an audio clip off an audio track, a MIDI pattern off a MIDI track.
 */
export function whyNot(item: PaletteItem | undefined, kind: string): PaintRefusal | null {
  if (item === undefined) return 'arrangement.paintNothingPicked';
  if (paintsOn(item, kind)) return null;
  if (item.kind === 'rack') return 'arrangement.paintNoRows';
  return item.kind === 'audio' ? 'arrangement.paintAudioOnly' : 'arrangement.paintMidiOnly';
}

/**
 * ⛔⛔ **WHERE A STROKE'S COPIES START** — from the press, end to end towards
 * the pointer, either way along the lane.
 *
 * ⚠ The first copy is the press's; another joins each time the pointer passes
 * a copy's length further on, so a drag paints only what it has reached. ⚠ None
 * before the timeline's start, and ⛔ none that would overlap a clip already
 * on the lane (`taken`, each `[start, end)`) — painting over a part is never
 * what a stroke across it means.
 */
export function strokeStarts(
  anchor: number,
  pointer: number,
  length: number,
  taken: readonly (readonly [number, number])[] = [],
): number[] {
  const step = Math.max(1, length);
  const reach = Math.trunc((pointer - anchor) / step);
  const starts: number[] = [];
  const count = Math.abs(reach);
  for (let at = 0; at <= count; at += 1) {
    const start = anchor + Math.sign(reach) * at * step;
    if (start < 0) break;
    const end = start + step;
    if (taken.some(([from, to]) => start < to && from < end)) continue;
    starts.push(start);
  }
  return starts.sort((left, right) => left - right);
}

/** ⛔ **Paints the current entry** — one edit, so one undo. */
export async function paintAt(track: string, starts: readonly number[]): Promise<boolean> {
  const item = currentItem();
  if (item === undefined || starts.length === 0) return false;
  return edit({
    do: 'paintClips',
    kind: item.kind,
    id: item.id,
    track,
    starts: [...starts],
  });
}

/** ⚠ Tests only. */
export function resetPickerForTest(): void {
  sharedSeen = null;
  reading = null;
  again = false;
  usePicker.setState({
    items: [],
    current: null,
    shown: true,
    filter: 'all',
    unused: false,
    sort: 'project',
  });
}
