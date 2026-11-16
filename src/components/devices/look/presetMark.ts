/**
 * ⛔ **WHICH FACTORY PRESET A DEVICE WEARS, AND WHETHER IT HAS BEEN MOVED SINCE** — TASK-679C
 * (the coordinator's word of 2026-11-15: a preset's name shown while it is unchanged, marked
 * edited once a control moves).
 *
 * ⛔⛔ **THE PROJECT'S OWN RECORD, NEVER THE WINDOW'S MEMORY** — the owner's note on the look's
 * samples (2026-11-15: *the preset mark isn't saved with the project*). The mark was kept here,
 * in the window: a project opened again showed no preset on any device, and an undo of a preset
 * left its name standing. The backend says it now (`wavelyne_app::factory::worn`): the NAME is
 * written into the project with the preset, and *edited* is whether the device still reads as
 * that preset set it. It reaches the page two ways, and this reads both:
 *
 * - the open panel (`DevicePanelView.preset`), fresh with every control that moves;
 * - the rack's card (`DeviceCard.presetName`, `presetEdited`), read with the rack and kept in
 *   step by `landParamChanged`.
 *
 * ⚠ Only a refusal's sentence is the window's own: it is about a press, not about the project.
 */

import { create } from 'zustand';

import type { DeviceCard } from '../../../bindings/DeviceCard';
import { useRack } from '../../../state/plugins';

export interface PresetMark {
  /** The preset worn. */
  readonly name: string;
  /** The device no longer reads as the preset set it. */
  readonly edited: boolean;
}

/** A card's own mark: the name the project holds for its device, if it holds one. */
function markOfCard(
  card: Pick<DeviceCard, 'presetName' | 'presetEdited'> | undefined,
): PresetMark | undefined {
  if (card === undefined || card.presetName === null || card.presetName === '') return undefined;
  return { name: card.presetName, edited: card.presetEdited === true };
}

/**
 * ⛔ **`card`'s preset mark** — the open panel's when it is this device's (it is the fresher: a
 * control moved on the panel answers with the panel), else the card's own.
 */
export function useCardPresetMark(card: DeviceCard): PresetMark | undefined {
  const fresh = useRack((state) => (state.panelFor === card.id ? state.panel?.preset : undefined));
  return fresh ?? markOfCard(card);
}

/** ⛔ **`device`'s preset mark**, for a face that holds no card: the open panel's, else the rack's. */
export function usePresetMark(device: string): PresetMark | undefined {
  const fresh = useRack((state) => (state.panelFor === device ? state.panel?.preset : undefined));
  const card = useRack((state) => state.view.cards.find((each) => each.id === device));
  return fresh ?? markOfCard(card);
}

interface Refusals {
  /** A refusal's sentence, by device, until the next choice. */
  readonly refused: Readonly<Record<string, string>>;
}

export const usePresetRefusals = create<Refusals>(() => ({ refused: {} }));

/** ⛔ A preset could not be put on `device`: the sentence to say. */
export function markRefused(device: string, sentence: string): void {
  const { refused } = usePresetRefusals.getState();
  usePresetRefusals.setState({ refused: { ...refused, [device]: sentence } });
}

/** ⛔ A preset went onto `device`: its last refusal, if it had one, is over. */
export function clearRefused(device: string): void {
  const { refused } = usePresetRefusals.getState();
  if (!(device in refused)) return;
  usePresetRefusals.setState({
    refused: Object.fromEntries(Object.entries(refused).filter(([id]) => id !== device)),
  });
}

/** `device`'s refusal sentence, or `undefined`. */
export function usePresetRefusal(device: string): string | undefined {
  return usePresetRefusals((state) => state.refused[device]);
}

/** ⚠ For tests: forget every refusal. */
export function forgetPresetRefusals(): void {
  usePresetRefusals.setState({ refused: {} });
}
