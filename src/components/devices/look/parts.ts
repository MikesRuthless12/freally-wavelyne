/**
 * ⛔ **THE LOOK'S SHARED PARTS** — TASK-679C: the sizes a cell and a picture are drawn at, the
 * places the engine writes a device's readings, what a picture is given, a control's name, and the
 * factory libraries a card's preset menu lists. ⚠ No JSX: the component files export components.
 */

import { useTranslation } from 'react-i18next';

import type { FactoryEntry } from '../../../bindings/FactoryEntry';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { TimeView } from '../../../bindings/TimeView';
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
  face: { w: 800, plot: 132, ruler: 22, gutter: 36, meter: 14 },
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
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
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
