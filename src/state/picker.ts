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
 */

import { create } from 'zustand';

import type { ClipPalette } from '../bindings/ClipPalette';
import type { PaletteItem } from '../bindings/PaletteItem';
import { callBackend } from '../lib/backend';

import { edit, setTool } from './arrangement';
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

/**
 * ⛔ **Reads the list again.** ⚠ The current entry stays current while it is
 * still in the project, and is let go when it is not — a stroke must never
 * paint something that was deleted.
 */
export async function refreshPalette(): Promise<void> {
  const palette = await callBackend<ClipPalette>('arrangement_palette');
  if (palette === undefined) return;
  usePicker.setState((state) => ({
    items: palette.items,
    current:
      state.current !== null && palette.items.some((item) => keyOf(item) === state.current)
        ? state.current
        : null,
  }));
}

/** ⛔ Makes `key` the current entry, and the paint tool the pointer's. */
export function pick(key: string): void {
  usePicker.setState({ current: key });
  setTool('paint');
}

/**
 * ⛔ **The picker follows a clip pressed in the arrangement** — TASK-437Q (FL's
 * *select from playlist*): the entry whose placements point at `source` becomes
 * current, so a part is picked by pressing a copy of it. ⚠ The tool is left as
 * it is, unlike [[pick]]: pressing a clip to move it must not change what a
 * press does next.
 */
export function followClip(source: string): void {
  const found = usePicker.getState().items.find((item) => item.sources.includes(source));
  if (found !== undefined) usePicker.setState({ current: keyOf(found) });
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
  usePicker.setState({
    items: [],
    current: null,
    shown: true,
    filter: 'all',
    unused: false,
    sort: 'project',
  });
}
