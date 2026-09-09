/**
 * The File menu — TASK-041 and TASK-041A.
 *
 * ⛔ **Ronin draws its own titlebar, so it draws its own menu.** There is no OS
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
 * unsaved changes, a read-only project from a newer Ronin, and a recovery
 * waiting to be accepted.
 */

import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import {
  acceptRecovery,
  discardRecovery,
  dismissProblem,
  newProject,
  openProject,
  openReadOnly,
  redo,
  refreshProject,
  refreshRecent,
  refreshRecovery,
  resetDefaultSession,
  saveAsDefaultSession,
  saveProject,
  saveProjectAs,
  undo,
  useProject,
  exportCompanion,
} from '../../state/project';

import { openSessionCard } from '../../state/sessionCard';
import { useModalKeys } from '../motion/useModal';

import { RecentProjectsList } from './RecentProjects';

/**
 * The gesture an undo would reverse, in the producer's language.
 *
 * ⚠ Rust sends a **key**, not a sentence. It has no locale, and eighteen
 * catalogues live on this side of the seam.
 */
function useGesture(): (key: string | null | undefined, fallback: string) => string {
  const { t } = useTranslation();
  return useCallback(
    (key, fallback) => {
      // ⛔ **A separate key when there is no gesture, not an empty one.**
      // `project.undo` is a *sentence about a gesture* — `"Undo {{gesture}}"` in
      // English, `"Отменить: {{gesture}}"` in Russian, `"{{gesture}} を元に戻す"` in
      // Japanese. Rendering it with nothing to name leaves a dangling colon, a
      // stranded object particle, or a lowercase fragment, in fourteen of the
      // eighteen catalogues.
      //
      // ⚠ Interpolating an empty string and collapsing whitespace was tried
      // first and is not enough: it removes the space and never the
      // punctuation, so Russian read `"Отменить:"` and Japanese `"を元に戻す"`.
      // ⛔ The label a menu item carries when it names nothing is its own
      // string in every language, and eighteen translations is the price.
      if (key === null || key === undefined) return t(`${fallback}Plain`);
      return t(fallback, { gesture: t(key) });
    },
    [t],
  );
}

/**
 * ⛔ The recovery offer, and it is an **offer**.
 *
 * The producer accepts or discards. Replaying a journal over somebody's saved
 * file without asking is the version of this feature that destroys work instead
 * of saving it — `ronin_project::journal` says so at length.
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
      className="ronin-recovery"
      role="alertdialog"
      ref={keys.ref}
      onKeyDown={keys.onKeyDown}
      data-testid="recovery-offer"
    >
      <h2 className="ronin-recovery-title">{t('project.recoveryTitle')}</h2>
      <p className="ronin-recovery-body">
        {t('project.recoveryBody', { name: recovery.name, count: Number(recovery.replayed) })}
      </p>
      {/* ⚠ Said out loud, because the producer is about to decide. */}
      <p className="ronin-recovery-note">{t('project.recoveryUntouched')}</p>
      <div className="ronin-recovery-actions">
        <button
          type="button"
          className="ronin-button-primary"
          onClick={() => void acceptRecovery()}
          data-testid="recovery-accept"
        >
          {t('project.recoveryAccept')}
        </button>
        <button
          type="button"
          className="ronin-button"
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
    <div className="ronin-problem" role="alert" data-testid="project-problem">
      <p className="ronin-problem-message">{problem.message}</p>
      <div className="ronin-problem-actions">
        {problem.path !== undefined && (
          <button
            type="button"
            className="ronin-button"
            onClick={() => void openReadOnly(problem.path as string)}
            data-testid="problem-read-only"
          >
            {t('project.openReadOnly')}
          </button>
        )}
        <button
          type="button"
          className="ronin-button"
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
  const gesture = useGesture();
  const summary = useProject((state) => state.summary);
  const [open, setOpen] = useState(false);

  // ⛔ **The shared keyboard contract, not a hand-rolled `Esc` handler.**
  // `useModal.ts` exists because the agreement and the crash report each
  // re-implemented only the `Esc` half and got no `Tab` trap and no focus
  // return — a keyboard user could tab out of a surface still covering the
  // window and have nothing to tab back to. ⚠ This popover was about to be the
  // fourth surface and the third to make the same mistake.
  const close = useCallback(() => setOpen(false), []);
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

  const dirty = summary?.dirty === true;
  const readOnly = summary?.readOnly === true;

  return (
    <div className="ronin-file-menu">
      <button
        type="button"
        className="ronin-menu-button"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((was) => !was)}
        data-hint={t('hints.fileMenu')}
        data-testid="file-menu-button"
      >
        {t('project.file')}
      </button>

      {/* ⛔ **The dirty marker is a shape as well as a colour** — Part D: no
          colour-only meaning. The bullet is what a producer reads at a glance
          and it is the same mark every editor uses. */}
      <span className="ronin-project-name" data-testid="project-name">
        {summary?.name ?? t('project.untitled')}
        {dirty && (
          <span
            className="ronin-dirty"
            aria-label={t('project.unsaved')}
            data-testid="project-dirty"
          >
            {'•'}
          </span>
        )}
        {readOnly && (
          <span className="ronin-read-only" data-testid="project-read-only">
            {t('project.readOnly')}
          </span>
        )}
      </span>

      {open && (
        <div
          className="ronin-menu-popover"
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
            // ⛔ Never savable in place when it came from a newer Ronin: a save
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
              map and a README, so a collaborator without Ronin is never stuck. */}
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

          <hr className="ronin-menu-rule" />

          <button
            type="button"
            role="menuitem"
            onClick={act(undo)}
            disabled={summary?.canUndo !== true}
            data-testid="menu-undo"
          >
            {gesture(summary?.undoLabelKey, 'project.undo')}
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={act(redo)}
            disabled={summary?.canRedo !== true}
            data-testid="menu-redo"
          >
            {gesture(summary?.redoLabelKey, 'project.redo')}
          </button>

          <hr className="ronin-menu-rule" />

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

          <hr className="ronin-menu-rule" />

          <h3 className="ronin-menu-heading">{t('project.recent')}</h3>
          <RecentProjectsList />

          {/* ⚠ **The size of the asterisk on "your work is always saved"**,
              stated rather than implied — the number comes from Rust so it
              cannot drift from what the journal actually does. */}
          {summary !== undefined && (
            <p className="ronin-menu-note" data-testid="flush-window">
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
