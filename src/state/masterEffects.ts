/**
 * ⛔⛔ **EVERY EFFECT ON THE MASTER, OFF OR ON AT ONCE** — TASK-869 (the owner,
 * 2026-11-14: *"all effects on off for master"*).
 *
 * ▶ One switch for everything the master does to the mix: its chain and its
 * Granular. Held off, the master plays the mix as it reaches it and nothing
 * after; back on, it is exactly what it was.
 *
 * ⛔ **The project's, and it is the mix** — `ProjectSettings::master_effects_off`,
 * read off the same seam answer as the snap mode and the mixer's view. A press
 * is one project operation ([[setMasterEffects]]): one undo press, saved with
 * the song, the same in every window and for every peer, and a bounce hears
 * the master as it leaves it.
 *
 * ⚠ **It writes no device's own switch and not the Granular knob.** The engine
 * reads this beside them (`wavelyne_app::mixer`), so the device a producer
 * bypassed on purpose is still bypassed when the effects come back.
 */

import { edit } from './arrangement';
import { useArrangement } from './seam';

/**
 * ⛔ Whether the open project holds its master's effects off. ⚠ One derived
 * value, so a surface that reads it re-renders when the switch moves and not
 * when anything else in the project does. ⚠ Anything but a literal `true` is
 * playing: a project written before there was a switch holds nothing.
 */
export function useMasterEffectsOff(): boolean {
  return useArrangement((state) => state.view?.settings.masterEffectsOff === true);
}

/** ⛔ Holds the master's effects off, or brings them back: one operation. */
export function setMasterEffects(on: boolean): Promise<boolean> {
  return edit({ do: 'setMasterEffects', on });
}
