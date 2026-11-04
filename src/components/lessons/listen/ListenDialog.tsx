/**
 * ⛔⛔ **THE LISTEN DIALOG** — Phase M5, TASK-405 (Handscore's PRD FR-157, FR-159, FR-162, FR-163,
 * FR-165): the input — a device and its channel — the chord it hears, the tuner, the latency
 * calibration, its level, the light's promise and, when nothing comes in, why. Wavelyne's glass
 * dialog over the window (`.wavelyne-modal`), as Settings is.
 *
 * ⛔ **Opening it opens the input — for the dialog, the tuner or a calibration, as its view asks;
 * closing it closes it** — but never a lesson's listening, which it only shows (and while a lesson
 * listens, the tuner and the calibration wait). `Esc`, its ✕ or a press on the ground closes it.
 * ⛔ **No audio is ever saved** (TASK-405): everything here reads the bridge's statuses.
 *
 * ▶ Carried from Freally Handscore's `src/components/Listen/ListenDialog.tsx` at `7949472`. ⚠ What
 * changed:
 *
 * - **Wavelyne's modal contract** (`motion/useModal.ts`): focus taken in and given back, `Tab`
 *   held inside, `Esc` closes it and no key reaches the window's shortcuts behind it; its sounds.
 *   Handscore's `L` closed it as well, its own shortcut; Wavelyne's opener is the lesson bar's,
 *   and whatever key opens it is that bar's to close it with.
 * - **The views are command keys** (`hardware/HardButton.tsx`, the chosen one pressed and lit
 *   Freally green), where Handscore drew a segmented control.
 * - **A refusal is said here** (`problem`, `score/state/listen.ts`), where Handscore said it in its
 *   session's toast, which did not come — until the next answer, or its dismiss key.
 * - ⛔⛔ **Drawn in `<body>`, never in the panel that opens it** — the closeout's release-window
 *   probe (425.5b, `@listen.input`). ▶ Mounted in the lesson bar, it opened the input (the light
 *   read Listening) and showed nothing: the Lessons region wears the wipe's `mask-image`
 *   (`.wavelyne-cut[data-cut]`, `motion/Cut.tsx`' note — kept after the wipe ends), which makes
 *   the region a stacking context and clips its painting to its own box, so the `position: fixed`
 *   scrim was confined to the 380 px column and the centre column painted over its ✕. ⚠ Portalled
 *   as the walkthrough, the menus and the flow grid are: React's events still bubble through the
 *   lesson bar, so `useModalKeys`' focus, `Tab` trap and `Esc` cross with it unchanged.
 */

import { useEffect, useId, useState } from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';

import {
  clearListenProblem,
  closeListening,
  loadDevices,
  openListening,
  useListen,
  watchListen,
} from '../../../score/state/listen';
import { DismissButton } from '../../arrangement/StatusBar';
import { HardButton } from '../../hardware/HardButton';
import { useModalKeys, useModalSound } from '../../motion/useModal';
import { problemOf } from '../said';
import { Calibrate } from './Calibrate';
import { ChordReadout } from './ChordReadout';
import { InputMeter } from './InputMeter';
import { InputPicker } from './InputPicker';
import { VIEW_KEYS, VIEWS, type View } from './keys';
import { ListenLight } from './ListenLight';
import { PrivacyNote } from './PrivacyNote';
import { Tuner } from './Tuner';
import './listen.css';

/**
 * The last refusal, said — always in the page, empty while there is none — and, while there is
 * one, its dismiss key: the Lessons panel's own (`DismissButton`), letting it go
 * (`clearListenProblem`; 425.2, it had no control). ⚠ Beside the live region, not in it: the
 * region speaks the sentence, never the key's name.
 */
function Problem() {
  const { i18n } = useTranslation('score');
  const problem = useListen((s) => s.problem);
  return (
    <div className="wavelyne-listen-problem-row">
      <p className="wavelyne-listen-problem" aria-live="polite" data-testid="listen-problem">
        {problem && problemOf(problem, i18n)}
      </p>
      {problem && <DismissButton testId="listen-problem-dismiss" onClick={clearListenProblem} />}
    </div>
  );
}

export function ListenDialog({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation('score');
  const title = useId();
  const keys = useModalKeys<HTMLDivElement>(true, onClose);
  // ⚠ Mounted on a press: it opens with its sound, and closes with one as it goes.
  useModalSound(true, true);
  const [view, setView] = useState<View>('input');
  // A lesson listening keeps the input: the tuner and the calibration wait for it.
  const lesson = useListen((s) => s.status.open && s.status.purpose === 'lesson');
  const shown: View = lesson ? 'input' : view;

  // Its meter asked for quicker while it shows, the inputs and the settings loaded once; closing
  // it closes the input it opened (the bridge keeps a lesson's).
  useEffect(() => {
    watchListen(true);
    void loadDevices();
    return () => {
      watchListen(false);
      void closeListening('dialog');
    };
  }, []);

  // The input and the calibration's views listen for the dialog; the tuner opens its own (a
  // lesson listening, the bridge leaves the input the lesson's).
  useEffect(() => {
    if (shown !== 'tuner') void openListening('dialog');
  }, [shown]);

  // ⛔ In `<body>` — see the module note: inside the region's wipe it is drawn under the centre.
  return createPortal(
    <div className="wavelyne-modal-scrim" data-testid="listen-scrim" onMouseDown={onClose}>
      <div
        ref={keys.ref}
        role="dialog"
        aria-modal="true"
        aria-labelledby={title}
        tabIndex={-1}
        className="wavelyne-modal wavelyne-listen-dialog"
        data-testid="listen-dialog"
        // A press inside is the dialog's: only the ground's closes it.
        onMouseDown={(event) => {
          event.stopPropagation();
        }}
        onKeyDown={keys.onKeyDown}
      >
        <header className="wavelyne-modal-header" data-fluid-row>
          <h2 id={title} className="wavelyne-modal-title">
            {t('listen.title')}
          </h2>
          <ListenLight testId="listen-dialog-light" />
          <span className="wavelyne-region-fill" aria-hidden="true" />
          <button
            type="button"
            className="wavelyne-modal-close"
            aria-label={t('listen.close')}
            title={t('listen.close')}
            data-testid="listen-close"
            onClick={onClose}
          >
            ✕
          </button>
        </header>
        <div className="wavelyne-listen-body">
          <div className="wavelyne-listen-views">
            <div
              className="wavelyne-listen-keys"
              role="group"
              aria-label={t('listen.views.label')}
              data-testid="listen-view"
            >
              {VIEWS.map((each) => (
                <HardButton
                  key={each}
                  // ⛔ The toggles' rule: the view shown is pressed, its label Freally green —
                  // none while a lesson listens, whose input the dialog only shows.
                  aria-pressed={!lesson && shown === each}
                  data-testid={`listen-view-${each}`}
                  onClick={() => {
                    setView(each);
                  }}
                >
                  {t(VIEW_KEYS[each])}
                </HardButton>
              ))}
            </div>
            {lesson && <p className="wavelyne-listen-quiet">{t('listen.lessonListening')}</p>}
          </div>
          <Problem />
          <div className="wavelyne-listen-columns">
            <div className="wavelyne-listen-input">
              {shown === 'input' && (
                <>
                  <InputPicker />
                  <ChordReadout />
                </>
              )}
              {shown === 'tuner' && <Tuner />}
              {shown === 'calibrate' && <Calibrate />}
              <PrivacyNote />
            </div>
            <InputMeter />
          </div>
        </div>
      </div>
    </div>,
    document.body,
  );
}
