/**
 * The open project, as the UI sees it.
 *
 * ⛔ **Rust owns the project and this holds a projection of it.** Every change
 * is posted and the answer comes back; nothing here edits a local copy and hopes
 * the two agree. Same rule as `state/mixer.ts`, and for the same reason —
 * Build Philosophy §5 is resolved by not having two answers to one question.
 *
 * ⚠ **A summary, not the model.** The arrangement view (Phase 4) will read
 * tracks and clips; a File menu needs a name, a dirty flag and whether undo is
 * available, and pushing four hundred thousand clips through `invoke` to decide
 * whether to grey out a menu item is exactly the shape `prd.md` § 2.4 warns
 * about for meters.
 */

import type { ProjectSummary } from '../bindings/ProjectSummary';
import type { RecentProjects } from '../bindings/RecentProjects';
import type { FlushReason } from '../bindings/FlushReason';
import type { RecoveryOffer } from '../bindings/RecoveryOffer';
import type { SeamState } from '../bindings/SeamState';
import { callBackend, callBackendResult } from '../lib/backend';

import { forgetLoadedContent } from './arrangement';
import { absorb, useProject } from './seam';

export { useProject } from './seam';

/** Reads the summary back from Rust. */
export async function refreshProject(): Promise<void> {
  const summary = await callBackend<ProjectSummary>('project_summary');
  if (summary === undefined) return;
  useProject.setState({ summary });
}

/** Reads the recent list, which Rust re-checks against the disk as it answers. */
export async function refreshRecent(): Promise<void> {
  const recent = await callBackend<RecentProjects>('project_recent');
  if (recent === undefined) return;
  useProject.setState({ recent });
}

/** Asks whether a previous session left something to recover. */
export async function refreshRecovery(): Promise<void> {
  const recovery = await callBackend<RecoveryOffer | null>('project_recovery_offer');
  useProject.setState({ recovery: recovery ?? undefined });
}

/** Clears whatever went wrong last. */
export function dismissProblem(): void {
  useProject.setState({ problem: undefined });
}

/**
 * Posts a command and reads the project back.
 *
 * ⛔ **`callBackendResult`, not `callBackend`** — the narrow second door. Every
 * failure here is a sentence a producer can act on: *"this project was saved by
 * Wavelyne 9.9.9 using project format 2, and this Wavelyne reads format 1"* tells them
 * to open it read-only, and *"the file ends before its directory does"* tells
 * them the file is damaged. Folding those into `undefined` leaves a menu item
 * that appears to do nothing, which is the failure mode this application is
 * least allowed to have with somebody's session.
 */
async function post(
  command: string,
  args?: Record<string, unknown>,
  /**
   * ⛔ **Whether this command can have changed the recent list.**
   *
   * ⚠ Only the file commands can. It used to refresh after *every* post,
   * including undo and redo — and `project_recent` stats every row on the disk
   * while holding the session lock, so `Mod+Z` held down issued thirty extra
   * round trips a second and six hundred `is_file()` calls. With one recent
   * entry on a disconnected network share, each of those blocks for the SMB
   * timeout and every project command freezes behind it. FR-012 wants undo
   * under 16 ms.
   */
  touchesRecent = false,
): Promise<SeamState | undefined> {
  const { value, error } = await callBackendResult<SeamState | null>(command, args);
  if (error !== undefined) {
    useProject.setState({
      problem: { message: error, path: typeof args?.path === 'string' ? args.path : undefined },
    });
    return undefined;
  }
  // ⚠ `null` is a **cancelled dialog**, not a failure. It must clear no state
  // and raise nothing: the producer changed their mind.
  if (value === undefined || value === null) return undefined;
  // ⛔ **The whole seam, in one answer.** Undoing *Add track* has to take the
  // strip out of the rack and the header out of the arrangement, not only flip
  // the dirty marker — see `state/seam.ts`.
  absorb(value);
  // ⚠ **Cleared here rather than in `absorb`.** A project command succeeding is
  // the producer moving on from the last project refusal; a fader move is not.
  // See the note on `absorb` — the read-only offer is a sentence with a button.
  useProject.setState({ problem: undefined });
  if (touchesRecent) await refreshRecent();
  return value;
}

/**
 * ⛔ **Everything the arrangement had cached belongs to the project that is
 * going away.**
 *
 * ⚠ The outline and peak caches are keyed by source id and live for the
 * process. Nothing cleared them when the open project changed, so a source id
 * fetched once was never fetched again — and because an id is recorded as
 * *asked* before the answer arrives, one refused fetch marked it for ever and
 * the clip drew blank with no way back. Found by the Phase Gate 4 code review.
 */
async function replacing(command: string, args?: Record<string, unknown>): Promise<void> {
  const answered = await post(command, args, true);
  if (answered !== undefined) forgetLoadedContent();
}

/** Opens a new session from the default template. */
export async function newProject(): Promise<void> {
  await replacing('project_new', {});
}

/** Opens a project — from a path, or from a picker when none is given. */
export async function openProject(path?: string): Promise<void> {
  await replacing('project_open', path === undefined ? {} : { path });
}

/**
 * Opens a project a newer Wavelyne wrote, read-only.
 *
 * ⚠ Reachable only from the problem the refusal produced, which is what stops a
 * newer project being opened, edited and saved back with half its fields gone.
 */
export async function openReadOnly(path: string): Promise<void> {
  await replacing('project_open_read_only', { path });
}

/** Writes the project back where it came from. */
export async function saveProject(): Promise<void> {
  await post('project_save', {}, true);
}

/** Writes the project somewhere the producer chooses. */
export async function saveProjectAs(): Promise<void> {
  await post('project_save_as', {}, true);
}

/** Undoes this author's last operation. ⛔ Never anybody else's. */
export async function undo(): Promise<void> {
  await post('project_undo');
}

/** Redoes this author's last undo. */
export async function redo(): Promise<void> {
  await post('project_redo');
}

/** Takes one row out of the recent list. ⚠ The list is the user's to edit. */
export async function forgetRecent(path: string): Promise<void> {
  const recent = await callBackend<RecentProjects>('project_recent_remove', { path });
  if (recent !== undefined) useProject.setState({ recent });
}

/** Empties the recent list. */
export async function clearRecent(): Promise<void> {
  const recent = await callBackend<RecentProjects>('project_recent_clear');
  if (recent !== undefined) useProject.setState({ recent });
}

/**
 * Shows a project in the operating system's file manager.
 *
 * ⚠ Rust refuses a path it has no record of, so this cannot become a way for
 * the page to hand an arbitrary string to Explorer or Finder.
 */
export async function revealProject(path: string): Promise<void> {
  const { error } = await callBackendResult('project_reveal', { path });
  if (error !== undefined) useProject.setState({ problem: { message: error, path } });
}

/** Takes the crash recovery. ⚠ The `.wavelyne` on disk is untouched until a save. */
export async function acceptRecovery(): Promise<void> {
  // ⚠ A recovery replaces the model wholesale, so the caches go with it.
  if ((await post('project_recovery_accept')) !== undefined) forgetLoadedContent();
  useProject.setState({ recovery: undefined });
}

/** Throws the crash recovery away. ⛔ Discard means discard. */
export async function discardRecovery(): Promise<void> {
  await post('project_recovery_discard');
  useProject.setState({ recovery: undefined });
}

/** Saves the current arrangement as what `New Project` opens. */
export async function saveAsDefaultSession(): Promise<boolean> {
  return (await callBackend<boolean>('project_save_default')) ?? false;
}

/** ⛔ *Reset to the factory default* — forgets the producer's own. */
export async function resetDefaultSession(): Promise<boolean> {
  return (await callBackend<boolean>('project_reset_default')) ?? false;
}

/**
 * Tells Rust something finished, so the journal reaches the platter now.
 *
 * ⚠ The front end names the **boundary**; the interval is Rust's business. See
 * `wavelyne_project::journal::FlushReason` for which reasons sync and why an
 * `fsync` per operation would stall the UI during exactly the gesture the
 * journal protects.
 */
export async function flushJournal(reason: FlushReason): Promise<void> {
  await callBackend('project_flush', { reason });
}

/**
 * ⛔ **Exports the session as a folder any DAW can open** — TASK-125, § F-29.
 *
 * ▶ *"A collaborator without Wavelyne must never be stuck."* The backend asks for
 * the destination through the operating system's own picker, renders every part,
 * and writes the stems, the MIDI, a tempo map and a README beside them.
 *
 * ⚠ **Cancelling the picker is not a failure**, and this does not report one:
 * the command answers `null` and nothing happens, which is what a producer who
 * pressed Escape meant.
 */
export async function exportCompanion(): Promise<void> {
  await callBackendResult<unknown>('export_companion');
}
