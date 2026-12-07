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
import type { CompanionReport } from '../bindings/CompanionReport';
import type { RecentProjects } from '../bindings/RecentProjects';
import type { FlushReason } from '../bindings/FlushReason';
import type { RecoveryOffer } from '../bindings/RecoveryOffer';
import { callBackend, callBackendResult } from '../lib/backend';

import { forgetLoadedContent, projectChanged } from './arrangement';
import { commitSeam } from './commit';
import { seamSerial, useProject } from './seam';

export { useProject } from './seam';

/** The newest [[refreshProject]] asked for. ⚠ Module scope: nothing renders it. */
let summaryAsked = 0;

/**
 * Reads the summary back from Rust.
 *
 * ⛔⛔ **ONLY IF NOTHING NEWER LANDED WHILE IT WAS OUT** — found by reading,
 * 2026-09-24. This wrote `project_summary` straight into the store, around
 * `absorb`'s serial ordering, so a File menu opened while an edit was in flight
 * could land its read after the edit's answer and put the OLD summary back —
 * Undo greyed out over an edit that had happened, the unsaved dot dark over
 * unsaved work. ⚠ A bare `ProjectSummary` carries no serial, so the rule is the
 * one it can keep: the reply is dropped if `absorb` took anything since it was
 * asked, or if a later read was asked after it.
 */
export async function refreshProject(): Promise<void> {
  const ticket = ++summaryAsked;
  const serial = seamSerial();
  const summary = await callBackend<ProjectSummary>('project_summary');
  if (summary === undefined) return;
  if (ticket !== summaryAsked || seamSerial() !== serial) return;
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
 * Posts a command and reads the project back. Answers `true` when it landed.
 *
 * ⛔ **`callBackendResult`, not `callBackend`** — the narrow second door, taken
 * through `commitSeam`. Every failure here is a sentence a producer can act
 * on: *"this project was saved by Wavelyne 9.9.9 using project format 2, and
 * this Wavelyne reads format 1"* tells them to open it read-only, and *"the
 * file ends before its directory does"* tells them the file is damaged.
 * Folding those into `undefined` leaves a menu item that appears to do nothing,
 * which is the failure mode this application is least allowed to have with
 * somebody's session.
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
): Promise<boolean> {
  // ⚠ `null` is a **cancelled dialog**, not a failure. It must clear no state
  // and raise nothing: the producer changed their mind — `commitSeam` answers
  // `false` for it without calling `refuse`.
  //
  // ⛔ **The whole seam, in one answer.** Undoing *Add track* has to take the
  // strip out of the rack and the header out of the arrangement, not only flip
  // the dirty marker — see `state/seam.ts`.
  const landed = await commitSeam(command, args, (message) => {
    // ⚠ **Cleared here rather than in `absorb`.** A project command succeeding
    // is the producer moving on from the last project refusal; a fader move is
    // not. See the note on `absorb` — the read-only offer is a sentence with a
    // button.
    useProject.setState({
      problem:
        message === undefined
          ? undefined
          : { message, path: typeof args?.path === 'string' ? args.path : undefined },
    });
  });
  if (landed && touchesRecent) await refreshRecent();
  return landed;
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
  if (!(await post(command, args, true))) return;
  forgetLoadedContent();
  // ⛔⛔ **WHAT THE OPEN REPAIRED IS SAID** — CRPA14, RC review of 2026-09-24.
  // ▶ Rust now clamps a value outside its range as a file opens — a fader at
  // +1000 dB, an automation point past its lane — and names each change. ⚠ A
  // mix that quietly sounds different from the last time it was saved is the
  // failure; the sentence goes where the other open notices go, dismissable.
  // ⚠ Said before the clips are read, so it does not wait a round trip.
  const repaired = useProject.getState().summary?.repaired;
  if (repaired !== undefined) useProject.setState({ problem: { message: repaired } });
  // ⛔ And the new project's clips are fetched, and whatever is open follows —
  // IT1. See [[undo]].
  await projectChanged();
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

/**
 * Undoes this author's last operation. ⛔ Never anybody else's.
 *
 * ⛔⛔ **AND THE OPEN EDITORS AND DEVICE PANEL FOLLOW** — IT1/CRA1/CRA9,
 * 2026-09-24. An undo changes the project without going through any editor's
 * own door, so the roll, the audio editor and a device's panel went on drawing
 * what was undone — and the audio editor's next trim was computed from it.
 *
 * ⛔⛔ **AND THE CLIP WINDOW IS FETCHED** — `/code-review`, 2026-10-28. ▶ An undo
 * that answers within a frame is absorbed before the next snapshot, so the
 * seam counter `state/windows.ts` watches is never ahead of this window and
 * nothing re-read the clips: undoing a clip move put its track header right and
 * left the clip drawn where it had been moved to. ⚠ `projectChanged` does both,
 * for every door that changes the project.
 */
export async function undo(): Promise<void> {
  if (await post('project_undo')) await projectChanged();
}

/**
 * ⛔⛔ **UNDO TO HERE** — CRB10, § F-10's *"a normal undo, redoable"*.
 *
 * ▶ Session Rewind's button ran ONE undo whichever moment the handle was on.
 * ⚠ Rust undoes this producer's operations newer than `lamport`, each an
 * ordinary undo on the redo stack; a peer's work in between stays where it is.
 */
export async function undoTo(lamport: number): Promise<string | null | undefined> {
  // ⚠ The strip's own refusal slot rather than the File menu's banner: the
  // producer is looking at the strip, and the sentence belongs beside the
  // button they pressed. `null` landed, a string was refused, `undefined` is
  // no engine — nothing left the page.
  let refused: string | undefined;
  const landed = await commitSeam('project_undo_to', { lamport }, (message) => {
    refused = message;
  });
  if (landed) {
    // ⚠ The clip window and the open editors, as for [[undo]].
    await projectChanged();
    return null;
  }
  return refused;
}

/** Redoes this author's last undo. ⚠ The clips and the editors follow, as for [[undo]]. */
export async function redo(): Promise<void> {
  if (await post('project_redo')) await projectChanged();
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
  // ⚠ A recovery replaces the model wholesale, so the caches go with it — and
  // the clip window is fetched and whatever is open follows (IT1), as for an
  // open: it had the same pair, without the fetch.
  if (await post('project_recovery_accept')) {
    forgetLoadedContent();
    await projectChanged();
  }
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
 * ⛔⛔ **THE PAGE GOING AWAY IS `closing`** — SS4, 2026-09-24.
 *
 * ▶ `flushJournal` had no caller at all, and Rust's own exit path flushes
 * nothing either, so the last few seconds of a session reached the disk only if
 * the interval happened to fire first. ⚠ `pagehide`, for the reason
 * `preferences.ts` gives: it fires on the paths that actually happen here — the
 * window closing, a reload, the webview torn down. A detached panel's close is a
 * HIDE (`main.rs`'s `prevent_close`), so this fires for a window that is really
 * going. ⚠ Module scope, because a React cleanup does not run when the process
 * goes.
 */
if (typeof window !== 'undefined') {
  window.addEventListener('pagehide', () => {
    void flushJournal('closing');
  });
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
 *
 * ⛔⛔ **A REFUSAL IS SAID, WHERE THE FILE MENU SAYS A PROBLEM** — review item
 * 9, 2026-09-25. ▶ This threw the `{ error }` away, so every refusal the export
 * makes — a song past ten minutes, more than the machine can set aside, a
 * folder that cannot be written, a full disk — was a sentence nobody read: the
 * producer pressed the menu item and nothing happened. ⚠ No `path`: it is not a
 * project file, so there is no *open read-only* to offer. An export that lands
 * clears the refusal before it, as a project command does.
 *
 * ⛔⛔ **AND WHAT IT KEPT BACK IS SAID, BESIDE THE EXPORT BAR** — 425.2 (CR10).
 * ▶ The answer — a `CompanionReport` — was thrown away, so a classic's parts kept
 * in Wavelyne (`keptInApp`) and muted parts written anyway (`renderedMuted`)
 * were said only in the folder's README.txt. ⚠ Kept in the store for
 * `CompanionDone` to word as it draws; the last one goes at the next press.
 */
export async function exportCompanion(): Promise<void> {
  useProject.setState({ companion: null });
  const { value, error } = await callBackendResult<CompanionReport | null>('export_companion');
  if (error !== undefined) {
    useProject.setState({ problem: { message: error } });
  } else if (value !== undefined && value !== null) {
    useProject.setState({ problem: undefined, companion: value });
  }
}

/** ✕ on the line a finished companion export left — the producer has read it. */
export function dismissCompanionReport(): void {
  useProject.setState({ companion: null });
}
