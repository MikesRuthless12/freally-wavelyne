/**
 * The build Handscore's page is running in (`app_info`), asked once when the
 * score page is mounted — where Handscore's `App.tsx` asked it.
 *
 * ⚠ Its session refusals and its missing style were a host's and generation's
 * (`score/app_info.rs` says why they are gone); what is left is the build's own
 * facts, read by the views that come with Phases M3 to M5.
 */

import { create } from 'zustand';

import type { AppInfo } from '../lib/bridge-types';
import { invoke } from '../lib/ipc';

interface AppState {
  /** The build's facts, or `null` before the bridge answers — and for ever outside Tauri. */
  readonly info: AppInfo | null;
}

export const useScoreApp = create<AppState>(() => ({ info: null }));

/** ⛔ Asks `app_info` and keeps the answer; a refusal keeps what was known. */
export async function readAppInfo(): Promise<void> {
  const info = await invoke<AppInfo>('app_info').catch(() => null);
  if (info !== null) useScoreApp.setState({ info });
}
