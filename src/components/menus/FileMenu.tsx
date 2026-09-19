/**
 * The File menu — TASK-041 and TASK-041A.
 *
 * ⛔ **Wavelyne draws its own titlebar, so it draws its own menu.** There is no OS
 * menu bar to hang this on: the window is borderless from TASK-016 and every
 * piece of chrome a producer sees is drawn here.
 *
 * ⚠ **A popover, not a menu bar.** One button in the titlebar with everything
 * under it, because Phase 3 has one menu — File — and a bar with a single word
 * on it reads as a mistake. When Edit and View arrive (Phase 4) this becomes
 * the first of several buttons in the same row and nothing about the popover
 * changes.
 *
 * ⛔ **All four states are designed**: no project on disk yet, a project with
 * unsaved changes, a read-only project from a newer Wavelyne, and a recovery
 * waiting to be accepted.
 */

import { useCallback, useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import {
  acceptRecovery,
  discardRecovery,
  dismissProblem,
  newProject,
  openProject,
  openReadOnly,
  refreshProject,
  refreshRecent,
  refreshRecovery,
  resetDefaultSession,
  saveAsDefaultSession,
  saveProject,
  saveProjectAs,
  useProject,
  exportCompanion,
} from '../../state/project';

import { openSessionCard } from '../../state/sessionCard';
import { openTimelapse } from '../../state/timelapse';
import { useModalKeys } from '../motion/useModal';
import { closeMenus, hoverMenu, toggleMenu, useOpenMenu } from './openMenu';

import { RecentProjectsList } from './RecentProjects';

/**
 * ⛔ The recovery offer, and it is an **offer**.
 *
 * The producer accepts or discards. Replaying a journal over somebody's saved
 * file without asking is the version of this feature that destroys work instead
 * of saving it — `wavelyne_project::journal` says so at length.
 */
function Recovery() {
  const { t } = useTranslation();
  const recovery = useProject((state) => state.recovery);
  // ⛔ **`alertdialog` promises focus containment**, so it gets the same
  // contract every other dialog has. ⚠ No `onClose`: the producer must choose
  // between recovering and discarding, and `Esc` is not a third answer — the
  // same shape as the first-run gate.
  const keys = useModalKeys<HTMLDivElement>(recovery !== undefined);
  if (recovery === undefined) return null;

  return (
    <div
      className="wavelyne-recovery"
      role="alertdialog"
      ref={keys.ref}
      onKeyDown={keys.onKeyDown}
      data-testid="recovery-offer"
    >
      <h2 className="wavelyne-recovery-title">{t('project.recoveryTitle')}</h2>
      {/* ⛔⛔ **AN ORPHAN IS A DIFFERENT SENTENCE** — OWNER-C2. ▶ The ordinary
          offer hands back the project the producer already has open; this one
          hands back a session that was NEVER SAVED, so there is no file it
          belongs to. ⚠ The note below is the part that would otherwise lie
          outright: *"Your saved project has not been changed"* describes a saved
          project that does not exist. */}
      <p className="wavelyne-recovery-body" data-testid="recovery-body">
        {recovery.fromUnsavedSession
          ? t('project.recoveryBodyUnsaved', { count: Number(recovery.replayed) })
          : t('project.recoveryBody', { name: recovery.name, count: Number(recovery.replayed) })}
      </p>
      {/* ⚠ Said out loud, because the producer is about to decide. */}
      <p className="wavelyne-recovery-note" data-testid="recovery-note">
        {recovery.fromUnsavedSession
          ? t('project.recoveryUntouchedUnsaved')
          : t('project.recoveryUntouched')}
      </p>
      <div className="wavelyne-recovery-actions">
        <button
          type="button"
          className="wavelyne-button-primary"
          onClick={() => void acceptRecovery()}
          data-testid="recovery-accept"
        >
          {t('project.recoveryAccept')}
        </button>
        <button
          type="button"
          className="wavelyne-button"
          onClick={() => void discardRecovery()}
          data-testid="recovery-discard"
        >
          {t('project.recoveryDiscard')}
        </button>
      </div>
    </div>
  );
}

/**
 * ⛔ What went wrong, with the action attached.
 *
 * A newer-schema refusal names both versions **and** offers read-only, because
 * a refusal with no way forward is a dead end rather than an error.
 */
function Problem() {
  const { t } = useTranslation();
  const problem = useProject((state) => state.problem);
  if (problem === undefined) return null;

  return (
    <div className="wavelyne-problem" role="alert" data-testid="project-problem">
      <p className="wavelyne-problem-message">{problem.message}</p>
      <div className="wavelyne-problem-actions">
        {problem.path !== undefined && (
          <button
            type="button"
            className="wavelyne-button"
            onClick={() => void openReadOnly(problem.path as string)}
            data-testid="problem-read-only"
          >
            {t('project.openReadOnly')}
          </button>
        )}
        <button
          type="button"
          className="wavelyne-button"
          onClick={dismissProblem}
          data-testid="problem-dismiss"
        >
          {t('project.dismiss')}
        </button>
      </div>
    </div>
  );
}

export function FileMenu() {
  const { t } = useTranslation();
  const summary = useProject((state) => state.summary);
  // ⛔⛔ **THE BAR'S STATE, SHARED WITH EVERY OTHER MENU.** ▶ This held its
  // own `useState`, so moving the pointer between File and Edit did nothing:
  // neither could see that the other was open. Owner, 2026-09-17 — *"move the
  // mouse to the left or right to the next menu and it opens it up"*. See
  // `openMenu.ts`.
  //
  // ⚠ **Only the open state is shared.** This component keeps its own popover
  // because it also owns the crash-recovery offer and the open-problem notice,
  // which are not menu concerns and must render whether or not the menu is open.
  const open = useOpenMenu((state) => state.id) === 'file';

  // ⛔ **The shared keyboard contract, not a hand-rolled `Esc` handler.**
  // `useModal.ts` exists because the agreement and the crash report each
  // re-implemented only the `Esc` half and got no `Tab` trap and no focus
  // return — a keyboard user could tab out of a surface still covering the
  // window and have nothing to tab back to. ⚠ This popover was about to be the
  // fourth surface and the third to make the same mistake.
  const close = useCallback(() => closeMenus(), []);
  const keys = useModalKeys<HTMLDivElement>(open, close);

  // ⛔ Read once on mount, and the recovery offer with it. A producer whose
  // machine died mid-take must be told before they touch anything.
  useEffect(() => {
    void refreshProject();
    void refreshRecent();
    void refreshRecovery();
  }, []);

  // ⚠ Dismissing by pressing outside is the one thing a popover needs that a
  // modal does not — a modal has a scrim to catch it. That half stays here.
  useEffect(() => {
    if (!open) return undefined;
    const onPointerDown = (event: PointerEvent) => {
      if (!(event.target instanceof Node)) return;
      if (keys.ref.current?.contains(event.target) === true) return;
      close();
    };
    document.addEventListener('pointerdown', onPointerDown);
    return () => document.removeEventListener('pointerdown', onPointerDown);
  }, [open, close, keys.ref]);

  const act = useCallback(
    (run: () => Promise<void>) => () => {
      close();
      void run();
    },
    [close],
  );

  const readOnly = summary?.readOnly === true;

  return (
    <div className="wavelyne-file-menu">
      <button
        type="button"
        className="wavelyne-menu-button"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => toggleMenu('file')}
        // ⚠ Hover switches only while a menu is already open — see `hoverMenu`.
        onPointerEnter={() => hoverMenu('file')}
        data-hint={t('hints.fileMenu')}
        data-testid="file-menu-button"
      >
        {t('project.file')}
      </button>

      {open && (
        <div
          className="wavelyne-menu-popover"
          role="menu"
          ref={keys.ref}
          onKeyDown={keys.onKeyDown}
          data-testid="file-menu"
        >
          <button type="button" role="menuitem" onClick={act(newProject)} data-testid="menu-new">
            {t('project.new')}
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={act(() => openProject())}
            data-testid="menu-open"
          >
            {t('project.open')}
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={act(saveProject)}
            // ⛔ Never savable in place when it came from a newer Wavelyne: a save
            // would write this build's schema and drop what it did not
            // understand. *Save As* is still there.
            disabled={readOnly}
            data-testid="menu-save"
          >
            {t('project.save')}
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={act(saveProjectAs)}
            data-testid="menu-save-as"
          >
            {t('project.saveAs')}
          </button>

          {/* ⛔⛔ **THE COMPANION EXPORT** — TASK-125, FR-065, § F-29.
              *"Project files are hostage-taking everywhere else."* One press
              turns the session into a folder of ordinary stems, MIDI, a tempo
              map and a README, so a collaborator without Wavelyne is never stuck. */}
          <button
            type="button"
            role="menuitem"
            onClick={act(exportCompanion)}
            data-testid="menu-export-companion"
          >
            {t('project.exportCompanion')}
          </button>

          {/* ⛔ The session card — TASK-121, § F-31's "File → Session card". */}
          <button
            type="button"
            role="menuitem"
            onClick={act(openSessionCard)}
            data-testid="menu-session-card"
          >
            {t('project.sessionCard')}
          </button>

          {/* ⛔⛔ **THE SESSION TIMELAPSE** — TASK-120, FR-060, § F-25.
              ⚠ Nothing was recorded while the producer worked: every frame is
              rebuilt from the operation log when this runs, which is why it
              works for a session nobody thought to record. */}
          <button
            type="button"
            role="menuitem"
            onClick={act(openTimelapse)}
            data-testid="menu-timelapse"
          >
            {t('project.timelapse')}
          </button>

          {/* ⚠ ONE rule. There were two here, drawing as a double separator. */}
          <hr className="wavelyne-menu-rule" />

          <button
            type="button"
            role="menuitem"
            onClick={act(async () => {
              await saveAsDefaultSession();
            })}
            data-testid="menu-save-default"
          >
            {t('project.saveAsDefault')}
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={act(async () => {
              await resetDefaultSession();
            })}
            data-testid="menu-reset-default"
          >
            {t('project.resetDefault')}
          </button>

          <hr className="wavelyne-menu-rule" />

          <h3 className="wavelyne-menu-heading">{t('project.recent')}</h3>
          <RecentProjectsList />

          {/* ⚠ **The size of the asterisk on "your work is always saved"**,
              stated rather than implied — the number comes from Rust so it
              cannot drift from what the journal actually does. */}
          {summary !== undefined && (
            <p className="wavelyne-menu-note" data-testid="flush-window">
              {t('project.flushWindow', {
                seconds: Math.round(Number(summary.flushIntervalMs) / 1000),
              })}
            </p>
          )}
        </div>
      )}

      <Recovery />
      <Problem />
    </div>
  );
}
