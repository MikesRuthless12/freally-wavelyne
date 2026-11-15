/**
 * ⛔ **WHICH FACTORY PRESET A DEVICE WEARS, AND WHETHER IT HAS BEEN MOVED SINCE** — TASK-679C
 * (the coordinator's word of 2026-11-15: a preset's name shown while it is unchanged, marked
 * edited once a control moves).
 *
 * Set when a preset is put on through a look face's or card's preset menu; marked edited the first
 * time one of the device's controls moves through the look's one door after it. ⚠ The window's
 * own memory: a project reopened shows no preset name until one is chosen again (the project does
 * not record which factory preset a device last took).
 */

import { create } from 'zustand';

export interface PresetMark {
  /** The preset put on. */
  readonly name: string;
  /** A control has moved since. */
  readonly edited: boolean;
}

interface Marks {
  readonly marks: Readonly<Record<string, PresetMark>>;
  /** A refusal's sentence, by device, until the next choice. */
  readonly refused: Readonly<Record<string, string>>;
}

export const usePresetMarks = create<Marks>(() => ({ marks: {}, refused: {} }));

/** ⛔ `device` now wears `name`, unchanged. */
export function markPreset(device: string, name: string): void {
  const { marks, refused } = usePresetMarks.getState();
  const rest = Object.fromEntries(Object.entries(refused).filter(([id]) => id !== device));
  usePresetMarks.setState({
    marks: { ...marks, [device]: { name, edited: false } },
    refused: rest,
  });
}

/** ⛔ One of `device`'s controls moved: its preset, if it wears one, is edited now. */
export function markEdited(device: string): void {
  const { marks } = usePresetMarks.getState();
  const mark = marks[device];
  if (mark === undefined || mark.edited) return;
  usePresetMarks.setState({ marks: { ...marks, [device]: { ...mark, edited: true } } });
}

/** ⛔ A preset could not be put on `device`: the sentence to say. */
export function markRefused(device: string, sentence: string): void {
  const { refused } = usePresetMarks.getState();
  usePresetMarks.setState({ refused: { ...refused, [device]: sentence } });
}

/** `device`'s preset mark, or `undefined`. */
export function usePresetMark(device: string): PresetMark | undefined {
  return usePresetMarks((state) => state.marks[device]);
}

/** `device`'s refusal sentence, or `undefined`. */
export function usePresetRefusal(device: string): string | undefined {
  return usePresetMarks((state) => state.refused[device]);
}

/** ⚠ For tests: forget every mark. */
export function forgetPresetMarks(): void {
  usePresetMarks.setState({ marks: {}, refused: {} });
}
