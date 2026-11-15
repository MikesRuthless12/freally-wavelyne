/**
 * ⛔ **What every part of Wavelyne Wavetable's face reads** (TASK-674): the device, its controls
 * by id, the one door that turns them, the matrix's routes and the sources — and what kind of
 * control each one is drawn as (THE LAYOUT PASS's rule 2). ⚠ No JSX here: the controls are
 * `controls.tsx`'s.
 */

import { createContext, useContext, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { create } from 'zustand';

import type { MatrixSlotView } from '../../../bindings/MatrixSlotView';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { SourceEntry } from '../../../bindings/SourceEntry';

/** ⚠ A choice of this many or fewer, each this short, is a segmented switch; else a dropdown. */
export const SEGMENTS = 5;
export const SHORT = 9;
/** The knobs' sizes, px. */
export const MAIN_KNOB = 56;
export const DETAIL_KNOB = 40;

/** One control and its place in the device's list. */
export interface Held {
  readonly param: PanelParam;
  readonly index: number;
}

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

/** ⛔ The controls by id, built once a list. */
export function useById(params: readonly PanelParam[]): ReadonlyMap<string, Held> {
  return useMemo(
    () => new Map(params.map((param, index) => [param.id, { param, index }] as const)),
    [params],
  );
}

/** A control's value by id, or `fallback` for one the list does not hold. */
export function valueOf(byId: ReadonlyMap<string, Held>, id: string, fallback = 0): number {
  return byId.get(id)?.param.value ?? fallback;
}

/** ⛔ The dragged source and the knob under it — the dock's drag, which every knob watches. */
interface DragState {
  readonly source: SourceEntry | null;
  readonly over: number | null;
}

export const useModDrag = create<DragState>(() => ({ source: null, over: null }));

/** The kind of control a parameter is drawn as. */
export type Kind = 'toggle' | 'segmented' | 'dropdown' | 'knob';

/** ⛔ **What a control is drawn as** (rule 2). */
export function kindOf(param: PanelParam): Kind {
  if (param.choices.length === 2 && param.choices[0] === 'Off') return 'toggle';
  if (param.choices.length > 0) {
    return param.choices.length <= SEGMENTS && param.choices.every((c) => c.length <= SHORT)
      ? 'segmented'
      : 'dropdown';
  }
  return 'knob';
}

/** The control's label in the producer's language — `controlLabels.<key>`, English as the fallback. */
export function useLabel(param: PanelParam | undefined): string {
  const { t } = useTranslation();
  if (param === undefined) return '';
  return t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
}
