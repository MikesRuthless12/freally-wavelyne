/**
 * What build this is — read once, for the whole process.
 *
 * ⛔ **One reader.** Three surfaces want the version — the footer's build line,
 * Settings → About, and the agreement, which records it against an acceptance —
 * and each of them fetching it separately means three IPC round trips for a
 * value that cannot change while the process is alive, two of them on the
 * startup path.
 *
 * ⚠ **The version reaches `acceptEula` from here rather than from a prop.** It
 * goes into a legal record, and a caller that had not finished its own fetch was
 * silently writing `"unknown"` into one. A single reader cannot be half-loaded
 * in one place and loaded in another.
 *
 * ⚠ `null` means *not known* — no backend, or the command failed — and is a
 * real state that gets rendered as one. It is not a loading spinner: outside
 * Tauri the answer never arrives, and waiting for it forever is worse than
 * drawing the screen without a build line.
 */

import { create } from 'zustand';

import type { BuildInfo } from '../bindings/BuildInfo';
import { callBackend } from '../lib/backend';

interface BuildState {
  readonly info: BuildInfo | null;
}

export const useBuild = create<BuildState>(() => ({ info: null }));

/** ⚠ Module scope, so a second call cannot start a second round trip. */
let pending: Promise<void> | undefined;

/**
 * Fetches it, once.
 *
 * Started from `main.tsx` alongside the preferences read so the two independent
 * commands overlap rather than queueing behind each other.
 */
export function loadBuildInfo(): Promise<void> {
  pending ??= callBackend<BuildInfo>('build_info').then((info) => {
    useBuild.setState({ info: info ?? null });
  });
  return pending;
}

/** The version to record against an acceptance, or `'unknown'`. */
export function buildVersion(): string {
  return useBuild.getState().info?.version ?? 'unknown';
}

/** ⚠ Tests only — lets a case start from "nothing has been read yet". */
export function resetBuildForTest(): void {
  pending = undefined;
  useBuild.setState({ info: null });
}
