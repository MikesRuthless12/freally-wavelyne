/**
 * ⛔ **THE LOOK'S SHARED PARTS** — TASK-679C: the sizes a cell and a picture are drawn at, the
 * places the engine writes a device's readings, what a picture is given, a control's name, and the
 * factory libraries a card's preset menu lists. ⚠ No JSX: the component files export components.
 */

import { useId } from 'react';
import { useTranslation } from 'react-i18next';

import type { FactoryEntry } from '../../../bindings/FactoryEntry';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { TimeView } from '../../../bindings/TimeView';
import type { Visual } from '../../../bindings/Visual';
import { callBackend } from '../../../lib/backend';
import type { Found } from '../m13b/controls';

/** Where a cell is drawn: a face's main row, a face's detail, a card. */
export type CellSize = 'main' | 'detail' | 'card';

/** ⛔ The knob's cap at each size, px (the cell's column is the stylesheet's). */
export const KNOB_PX: Readonly<Record<CellSize, number>> = { main: 64, detail: 40, card: 34 };

/** Where a picture is drawn: a face, large; a card, small. */
export type PictureSize = 'face' | 'card';

/** One live figure on the screen's bar. */
export interface ScreenReadout {
  readonly key: string;
  readonly label: string;
  readonly value: string;
}

/** ⛔ The drawing's own box, per size: the plot, the ruler under it, the gutter and meter beside. */
export const BOX: Readonly<
  Record<PictureSize, { w: number; plot: number; ruler: number; gutter: number; meter: number }>
> = {
  face: { w: 800, plot: 116, ruler: 22, gutter: 36, meter: 14 },
  card: { w: 236, plot: 56, ruler: 0, gutter: 0, meter: 0 },
};

/** A linear peak as dBFS, or `null` for silence. */
export function peakDb(linear: number | null): number | null {
  return linear === null || !Number.isFinite(linear) || linear <= 1e-6
    ? null
    : 20 * Math.log10(linear);
}

/** ⛔ **Where Wavelyne Delay's readings sit** — `wavelyne_dsp::devices::delay_readings`. */
export const DELAY_READINGS = {
  line1S: 0,
  line2S: 1,
  feed1: 2,
  feed2: 3,
  duckDb: 4,
  inPeak: 5,
  echoPeak: 6,
  frozen: 7,
} as const;

/** What a look face is given. */
export interface LookFaceProps {
  readonly track: string;
  readonly device: string;
  /** The device's own name (the panel's), for its preset menu's name. */
  readonly name?: string;
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
  /**
   * ⛔ What the device is, for the one rule that chooses its picture (`pictureRule.ts`): the
   * card's domain and the picture the device declares. ⚠ Left out, an audio effect drawn by its
   * hit: what the two samples the look was built on are.
   */
  readonly domain?: string;
  readonly visual?: Visual;
}

/** What a picture is given: the view, the live readings, the controls. */
export interface PictureInput {
  readonly view: TimeView | null;
  readonly readings: readonly number[] | null;
  readonly found: ReadonlyMap<string, Found>;
  readonly size: PictureSize;
  readonly testId: string;
}

/** A control's name in the producer's language — the panel's own (`controlLabels`). */
export function useControlLabel(param: PanelParam): string {
  const { t } = useTranslation();
  return t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
}

/** ⚠ Each library read once a session: a card is redrawn far more often than a library changes. */
const LIBRARIES = new Map<string, Promise<readonly FactoryEntry[]>>();

/** ⛔ A device type's factory library (`factory_presets`), read once. */
export function libraryOf(typeId: string): Promise<readonly FactoryEntry[]> {
  const held = LIBRARIES.get(typeId);
  if (held !== undefined) return held;
  const asked = callBackend<FactoryEntry[]>('factory_presets', { library: typeId }).then(
    (list) => list ?? [],
  );
  LIBRARIES.set(typeId, asked);
  return asked;
}

/** ⚠ For tests: forget every library read. */
export function forgetLibraries(): void {
  LIBRARIES.clear();
}

/** ⛔ The presets whose name or any tag holds every word of `query`, in their library's order. */
export function filterPresets(
  entries: readonly FactoryEntry[],
  query: string,
  wordFor: (tag: string) => string = (tag) => tag,
): readonly FactoryEntry[] {
  const words = query
    .toLowerCase()
    .split(/\s+/)
    .filter((word) => word !== '');
  if (words.length === 0) return entries;
  return entries.filter((entry) => {
    // ⛔ A tag found by its word in the producer's language and by the library's English one
    // (TASK-679C, note 5): a producer types what the menu shows, or what everyone calls it.
    const said = [entry.name, ...entry.tags, ...entry.tags.map(wordFor)].join(' ').toLowerCase();
    return words.every((word) => said.includes(word));
  });
}

/** A category of presets: its first tag, and its presets in their library's order. */
export interface PresetGroup {
  readonly tag: string;
  readonly entries: readonly FactoryEntry[];
}

/**
 * ⛔ **Presets by category** — each preset under its first tag (its kind), the categories in the
 * order the library first names them; a preset with no tag under `other`.
 */
export function groupPresets(
  entries: readonly FactoryEntry[],
  other: string,
): readonly PresetGroup[] {
  const groups = new Map<string, FactoryEntry[]>();
  for (const entry of entries) {
    const tag = entry.tags[0] ?? other;
    const held = groups.get(tag);
    if (held === undefined) groups.set(tag, [entry]);
    else held.push(entry);
  }
  return [...groups.entries()].map(([tag, members]) => ({ tag, entries: members }));
}

/**
 * ⛔ **A plot's own name for its inks** — two pictures on one page (a face and its card, two
 * devices in a rack) each fill from their own gradients, never one another's.
 */
export function usePlotInks(): string {
  return `look${useId().replace(/[^a-zA-Z0-9]/g, '')}`;
}
