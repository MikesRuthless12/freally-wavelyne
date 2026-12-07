/**
 * The File menu — TASK-041 and TASK-041A.
 *
 * ⛔ **Wavelyne draws its own titlebar, so it draws its own menu.** There is no OS
 * menu bar to hang this on: the window is borderless from TASK-016 and every
 * piece of chrome a producer sees is drawn here.
 *
 * ⚠ **The first of the menu bar's six menus**, and drawn by the same `Menu` as
 * the other five — see `MenuBar`. It keeps a component of its own because it
 * also owns the crash-recovery offer and the open-problem notice.
 *
 * ⛔ **All four states are designed**: no project on disk yet, a project with
 * unsaved changes, a read-only project from a newer Wavelyne, and a recovery
 * waiting to be accepted.
 */

import { useEffect } from 'react';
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
import { exportSheetsPdf, printSheets } from '../../pdf/export';
import { usePdfJob } from '../../pdf/job';
import { PdfStatus } from '../../pdf/PdfStatus';
import { useModalKeys, useModalSound } from '../motion/useModal';
import { Menu, MenuItem } from './Menu';

import { RecentProjectsList } from './RecentProjects';
import { HardButton } from '../hardware/HardButton';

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
  // ⛔ Its interface sounds. ⚠ The offer arrives while the window is still
  // opening, before anybody has pressed anything, so it appears silently and
  // closes with `modal.close` once answered — see `lib/interfaceSounds.ts`.
  useModalSound(recovery !== undefined);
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
        <HardButton primary onClick={() => void acceptRecovery()} data-testid="recovery-accept">
          {t('project.recoveryAccept')}
        </HardButton>
        <HardButton onClick={() => void discardRecovery()} data-testid="recovery-discard">
          {t('project.recoveryDiscard')}
        </HardButton>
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
          <HardButton
            onClick={() => void openReadOnly(problem.path as string)}
            data-testid="problem-read-only"
          >
            {t('project.openReadOnly')}
          </HardButton>
        )}
        <HardButton onClick={dismissProblem} data-testid="problem-dismiss">
          {t('project.dismiss')}
        </HardButton>
      </div>
    </div>
  );
}

export function FileMenu() {
  const { t } = useTranslation();
  const summary = useProject((state) => state.summary);

  // ⛔ Read once on mount, and the recovery offer with it. A producer whose
  // machine died mid-take must be told before they touch anything.
  useEffect(() => {
    void refreshProject();
    void refreshRecent();
    void refreshRecovery();
  }, []);

  const readOnly = summary?.readOnly === true;
  // ⛔ The sheets' PDF and print wait while one is being made (TASK-396).
  const pdfBusy = usePdfJob((state) => state.busy !== null);

  return (
    <div className="wavelyne-file-menu">
      {/* ⛔⛔ **THE SAME `Menu` AS THE OTHER FIVE.** ▶ This drew its own
          trigger and popover, with its own `useModalKeys` binding and its own
          outside-press dismissal — and the copy had drifted: its outside press
          did not exclude the trigger, so pressing *File* while the menu was open
          closed it on `pointerdown` and reopened it on `click`. ⚠ Only the
          popover moved; the wrapper stays, because it also positions the
          recovery offer and the problem notice below. */}
      <Menu id="file" label={t('project.file')} hint={t('hints.fileMenu')}>
        {(act) => (
          <>
            <MenuItem onSelect={act(() => void newProject())} testId="menu-new">
              {t('project.new')}
            </MenuItem>
            <MenuItem onSelect={act(() => void openProject())} testId="menu-open">
              {t('project.open')}
            </MenuItem>
            <MenuItem
              onSelect={act(() => void saveProject())}
              // ⛔ Never savable in place when it came from a newer Wavelyne: a
              // save would write this build's schema and drop what it did not
              // understand. *Save As* is still there.
              disabled={readOnly}
              testId="menu-save"
            >
              {t('project.save')}
            </MenuItem>
            <MenuItem onSelect={act(() => void saveProjectAs())} testId="menu-save-as">
              {t('project.saveAs')}
            </MenuItem>

            {/* ⛔⛔ **THE COMPANION EXPORT** — TASK-125, FR-065, § F-29.
                *"Project files are hostage-taking everywhere else."* One press
                turns the session into a folder of ordinary stems, MIDI, a tempo
                map and a README, so a collaborator without Wavelyne is never stuck. */}
            <MenuItem onSelect={act(() => void exportCompanion())} testId="menu-export-companion">
              {t('project.exportCompanion')}
            </MenuItem>

            {/* ⛔ The sheets as a PDF, and printed — TASK-396, FR-110: the cover, the
                credits, every track's sheet and the full score (`src/pdf/`). */}
            <MenuItem
              onSelect={act(() => void exportSheetsPdf())}
              disabled={pdfBusy}
              testId="menu-sheets-pdf"
            >
              {t('menu.sheetsPdf')}
            </MenuItem>
            <MenuItem
              onSelect={act(() => void printSheets())}
              disabled={pdfBusy}
              testId="menu-sheets-print"
            >
              {t('menu.sheetsPrint')}
            </MenuItem>

            {/* ⛔ The session card — TASK-121, § F-31's "File → Session card". */}
            <MenuItem onSelect={act(() => void openSessionCard())} testId="menu-session-card">
              {t('project.sessionCard')}
            </MenuItem>

            {/* ⛔⛔ **THE SESSION TIMELAPSE** — TASK-120, FR-060, § F-25.
                ⚠ Nothing was recorded while the producer worked: every frame is
                rebuilt from the operation log when this runs, which is why it
                works for a session nobody thought to record. */}
            <MenuItem onSelect={act(() => void openTimelapse())} testId="menu-timelapse">
              {t('project.timelapse')}
            </MenuItem>

            {/* ⚠ ONE rule. There were two here, drawing as a double separator. */}
            <hr className="wavelyne-menu-rule" />

            <MenuItem onSelect={act(() => void saveAsDefaultSession())} testId="menu-save-default">
              {t('project.saveAsDefault')}
            </MenuItem>
            <MenuItem onSelect={act(() => void resetDefaultSession())} testId="menu-reset-default">
              {t('project.resetDefault')}
            </MenuItem>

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
          </>
        )}
      </Menu>

      <Recovery />
      <Problem />
      <PdfStatus />
    </div>
  );
}
