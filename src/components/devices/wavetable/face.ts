/**
 * ⛔ **What every part of Wavelyne Wavetable's face reads** (TASK-674): the device, its controls
 * by id, the one door that turns them, the matrix's routes and the sources — and what kind of
 * control each one is drawn as (THE LAYOUT PASS's rule 2). ⚠ No JSX here: the controls are
 * `controls.tsx`'s.
 */

import { createContext, useContext } from 'react';
import { useTranslation } from 'react-i18next';
import { create } from 'zustand';

import type { MatrixSlotView } from '../../../bindings/MatrixSlotView';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { SourceEntry } from '../../../bindings/SourceEntry';
import { SEGMENT_ROOM } from '../choices';
import { kindIn, type Found } from '../faceControl';

/** The knobs' sizes, px. */
export const MAIN_KNOB = 56;
export const DETAIL_KNOB = 40;

/** One control and its place in the device's list: the faces' one copy, under this face's name. */
export type Held = Found;

/** ⛔ One matrix slot that moves a control, and its place in the matrix. */
export interface Routed {
  readonly slot: MatrixSlotView;
  readonly index: number;
}

/** ⛔ What every part of the face reads: the device, its controls, its routes. */
export interface FaceState {
  readonly track: string;
  readonly device: string;
  /** Every control, by id. */
  readonly byId: ReadonlyMap<string, Held>;
  /** Turns a control, in its own units. */
  readonly onParam: (index: number, value: number) => void;
  /** The matrix's slots that move each control, by its index. */
  readonly routes: ReadonlyMap<number, readonly Routed[]>;
  /** ⛔ A slot's depth set again — its ring dragged (`setSlot`, one undo step). */
  readonly onDepth: (index: number, slot: MatrixSlotView) => void;
  /** The modulation sources, by id. */
  readonly sources: ReadonlyMap<number, SourceEntry>;
  /** The controls the matrix can move, by index. */
  readonly destinations: ReadonlySet<number>;
}

/** ⛔ The face's state, for every part of it (`FaceProvider`). */
export const FaceContext = createContext<FaceState | null>(null);

/** ⛔ The face's state; ⚠ only inside `FaceProvider`. */
export function useFace(): FaceState {
  const face = useContext(FaceContext);
  if (face === null) throw new Error('a wavetable control outside its face');
  return face;
}

/**
 * ⛔ The controls by id (built once a list) and a control's value by id: the faces' one copy
 * (`../faceControl`), under the names this face reads them by.
 */
export { useControlsById as useById, valueOf, type ControlKind as Kind } from '../faceControl';

/** ⛔ What a control is drawn as (rule 2): the faces' one function, at this face's own room. */
export const kindOf = kindIn(SEGMENT_ROOM.wavetable);

/** ⛔ The dragged source and the knob under it — the dock's drag, which every knob watches. */
interface DragState {
  readonly source: SourceEntry | null;
  readonly over: number | null;
}

export const useModDrag = create<DragState>(() => ({ source: null, over: null }));

/** The control's label in the producer's language — `controlLabels.<key>`, English as the fallback. */
export function useLabel(param: PanelParam | undefined): string {
  const { t } = useTranslation();
  if (param === undefined) return '';
  return t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
}
