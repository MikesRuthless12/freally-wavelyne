/**
 * ⛔⛔ **WHAT EVERY FACE KNOWS OF A CONTROL — THE ONE COPY** (*never two of the same*; the gates
 * of M12–M14, 2026-11-16).
 *
 * ▶ Each family of faces (Phase M12's two, Phase M13's three, Wavelyne Echo Reverb's, Wavelyne
 * Shaper's, Wavelyne Wavetable's) had its own of all of this: the device's controls put by id,
 * whether a control is a switch, what a choice is drawn as, a choice's index, whether a switch is
 * on. Ten copies of the map and nine of the rule, and the rule differed: a segmented switch held
 * choices of 9, 10, 12 or 13 letters or 36 between them, measured in English by most and in the
 * language in use by two, so one control was a segmented switch on one face and a dropdown on
 * the next, and on two faces it changed with the language.
 *
 * ⛔ **What a control is drawn as is `choices.ts`'s one function** (`choiceControlKind`): THE
 * LAYOUT PASS's rule 2 (`design-system/freally-wavelyne/MASTER.md`). The rule measures every
 * choice in all 18 languages; a family built before it keeps the room it drew by, a row of the
 * one table there (`SEGMENT_ROOM`), so the fold changed no face, and THE LOOK settles one room
 * for all (TASK-679C). A face may still ask for one control otherwise (a short count as a
 * choice, a list whose order reads as a scale as a dropdown); it never writes a rule.
 *
 * ⚠ No components here: each family draws its own markup from these until THE LOOK raises them
 * to one (TASK-679C).
 */

import { useMemo } from 'react';

import type { PanelParam } from '../../bindings/PanelParam';

import {
  choiceControlKind,
  SEGMENT_ROOM,
  type ChoiceControlKind,
  type ChoiceParam,
  type SegmentRoom,
} from './choices';

/** One control, and where it sits in its device's list: the index `onParam` is sent. */
export interface Found {
  readonly param: PanelParam;
  readonly index: number;
}

/**
 * ⛔ **A device's controls by id**, each with its place in the device's own order.
 *
 * ⛔⛔ A retired control is left out (the owner, 2026-12-05: no live patent in any app): no face
 * finds it, so none draws it, while every other control keeps its index.
 */
export function controlsById(params: readonly PanelParam[]): ReadonlyMap<string, Found> {
  return new Map(
    params.flatMap((param, index) =>
      param.retired === true ? [] : [[param.id, { param, index }] as const],
    ),
  );
}

/** {@link controlsById}, built once per list of controls and never per render. */
export function useControlsById(params: readonly PanelParam[]): ReadonlyMap<string, Found> {
  return useMemo(() => controlsById(params), [params]);
}

/** A control's value by its id, or `fallback` for one the device does not have. */
export function valueOf(byId: ReadonlyMap<string, Found>, id: string, fallback = 0): number {
  return byId.get(id)?.param.value ?? fallback;
}

/** What a control is drawn as. */
export type ControlKind = ChoiceControlKind;

/**
 * ⛔ **What `param` is drawn as**: the one function (`choiceControlKind`), by the rule unless a
 * family built before it names its own room.
 */
export function kindOf(param: ChoiceParam, room: SegmentRoom = SEGMENT_ROOM.rule): ControlKind {
  return choiceControlKind(param, room);
}

/** {@link kindOf} for one family of faces: the one function, at that family's room. */
export function kindIn(room: SegmentRoom): (param: ChoiceParam) => ControlKind {
  return (param) => choiceControlKind(param, room);
}

/** Whether a control is on and off: two choices, the first `Off`. */
export function isSwitch(param: ChoiceParam): boolean {
  return choiceControlKind(param) === 'toggle';
}

/** A choice control's index, as a whole number. */
export function choiceOf(param: Pick<PanelParam, 'value'>): number {
  return Math.round(param.value);
}

/** ⛔ Whether an on/off control is on (it reads 0 or 1); a control the device has not is off. */
export function isOn(param: Pick<PanelParam, 'value'> | undefined): boolean {
  return param !== undefined && param.value >= 0.5;
}
