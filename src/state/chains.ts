/**
 * ⛔⛔ **THE FACTORY CHAINS — A WHOLE RACK, READY, ON THE BROWSER'S SHELF** —
 * TASK-374A.
 *
 * ▶ The rock guitars as a ready chain: the factory Electric Guitar with its own
 * delay and reverb off, into the Wavelyne Guitar Amp, then a delay and a room after the
 * amp (`wavelyne_app::chains`). The shelf lists what Rust ships and loading one
 * is **Rust's gesture**: `chain_factory_load` puts the whole chain on the track
 * through the door a recalled `.oscillaterack` takes (`chain::replace_chain`) —
 * one undo step, every device as a drop makes it.
 *
 * ⚠ **It replaces the track's rack**, as *Recall chain* does: a chain is the
 * whole sound, and an instrument chain merged into another instrument's rack
 * would be neither. The button's hint says so before it is pressed.
 */

import { create } from 'zustand';

import type { ChainRow } from '../bindings/ChainRow';
import { callBackend } from '../lib/backend';

import { commitSeam } from './commit';
import { revealDeviceRack } from './layout';
import { refreshRack, refuseRack } from './plugins';

interface ChainsStore {
  /** What Rust said the shelf holds. ⚠ Empty until the place is first opened. */
  readonly rows: readonly ChainRow[];
}

export const useChains = create<ChainsStore>(() => ({ rows: [] }));

/** ⛔ Read the shelf — what this build ships, so it is read once and kept. */
export async function refreshChains(): Promise<void> {
  const rows = await callBackend<ChainRow[]>('browser_chains', {});
  if (rows !== undefined) useChains.setState({ rows });
}

/**
 * ⛔⛔ **LOAD A FACTORY CHAIN ONTO A TRACK** — one undo step, then the rack it
 * built shown.
 *
 * ⚠ A refusal — an audio track, which an instrument cannot play on — lands
 * where every rack gesture's does (`refuseRack`, so `commitSeam` orders it
 * with them), which the browser draws beside the list: the load was clicked
 * here, so the reason is shown here.
 */
export async function loadChain(track: string, chain: string): Promise<boolean> {
  if (!(await commitSeam('chain_factory_load', { track, chain }, refuseRack))) return false;
  await refreshRack(track);
  revealDeviceRack();
  return true;
}

/** ⚠ For a test that needs the shelf not to leak between cases. */
export function resetChainsForTest(): void {
  useChains.setState({ rows: [] });
}
