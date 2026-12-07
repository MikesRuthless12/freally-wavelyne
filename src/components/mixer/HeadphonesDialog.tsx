/**
 * ⛔⛔ **CHOOSING THE HEADPHONES** — TASK-868. The dialog the master's
 * Headphones key opens: a curve file of the producer's own, and the phase.
 *
 * ## ⛔ Only a curve file of the producer's own; nothing is downloaded
 *
 * The owner's choice of 2026-12-05 night (*"Your own curve file only"*): the
 * list of published models and its download are gone (Sonarworks' US 10,021,484 B2,
 * an EQ set from a curve averaged over several positions; `docs/legal/decisions-2026-12-05.md`
 * § 15). A curve file never touches the network.
 *
 * ## ⚠ What it does not show
 *
 * The curve's numbers. The page says what is playing (a name, how many bands,
 * how closely a file was fitted); the measurement stays in the backend.
 */

import { useEffect, useId } from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';

import type { CurveRefusal } from '../../bindings/CurveRefusal';
import {
  loadHeadphoneFile,
  loadHeadphones,
  setHeadphonesPhase,
  useHeadphones,
  type HeadphoneProblem,
} from '../../state/headphones';
import { HardButton } from '../hardware/HardButton';
import { Segmented } from '../kit/Segmented';
import { useModalKeys, useModalSound } from '../motion/useModal';

type Phase = 'zero' | 'linear';
const PHASES: readonly Phase[] = ['zero', 'linear'];

/** The key of the sentence that says why a file was refused, and its line where it has one. */
function refusalWords(refusal: CurveRefusal): { key: string; line?: number } {
  switch (refusal.why) {
    case 'tooLarge':
      return { key: 'mixer.headphones.problem.tooLarge' };
    case 'empty':
      return { key: 'mixer.headphones.problem.empty' };
    case 'tooManyBands':
      return { key: 'mixer.headphones.problem.tooManyBands' };
    case 'tooFewPoints':
      return { key: 'mixer.headphones.problem.tooFewPoints' };
    case 'unreadable':
      return { key: 'mixer.headphones.problem.line', line: refusal.line };
    case 'unsupported':
      return { key: 'mixer.headphones.problem.unsupported', line: refusal.line };
    case 'outOfRange':
      return { key: 'mixer.headphones.problem.outOfRange', line: refusal.line };
  }
}

function problemWords(problem: HeadphoneProblem): { key: string; line?: number } {
  switch (problem.kind) {
    case 'unreadable':
      return { key: 'mixer.headphones.problem.unreadable' };
    case 'refused':
      return refusalWords(problem.refusal);
  }
}

export function HeadphonesDialog({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation();
  const title = useId();
  const keys = useModalKeys<HTMLDivElement>(true, onClose);
  // ⚠ Mounted on a press: it opens with its sound, and closes with one as it goes.
  useModalSound(true, true);
  const view = useHeadphones((state) => state.view);
  const busy = useHeadphones((state) => state.busy);
  const problem = useHeadphones((state) => state.problem);

  useEffect(() => {
    void loadHeadphones();
  }, []);

  const phase: Phase = view?.linearPhase === true ? 'linear' : 'zero';
  const said = problem === null ? null : problemWords(problem);

  // ⛔ In `<body>`: inside the mixer's own scroller it would be clipped by it.
  return createPortal(
    <div className="wavelyne-modal-scrim" data-testid="headphones-scrim" onMouseDown={onClose}>
      <div
        ref={keys.ref}
        role="dialog"
        aria-modal="true"
        aria-labelledby={title}
        tabIndex={-1}
        className="wavelyne-modal wavelyne-headphones-dialog"
        data-testid="headphones-dialog"
        // A press inside is the dialog's: only the ground's closes it.
        onMouseDown={(event) => {
          event.stopPropagation();
        }}
        onKeyDown={keys.onKeyDown}
      >
        <header className="wavelyne-modal-header">
          <h2 id={title} className="wavelyne-modal-title">
            {t('mixer.headphones.title')}
          </h2>
          <span className="wavelyne-region-fill" aria-hidden="true" />
          <button
            type="button"
            className="wavelyne-modal-close"
            aria-label={t('mixer.headphones.close')}
            title={t('mixer.headphones.close')}
            data-testid="headphones-close"
            onClick={onClose}
          >
            ✕
          </button>
        </header>
        <div className="wavelyne-headphones-body">
          <div className="wavelyne-headphones-pick">
            <p className="wavelyne-headphones-quiet" data-testid="headphones-own">
              {t('mixer.headphones.own')}
            </p>
            <div className="wavelyne-headphones-keys">
              <HardButton
                primary
                disabled={busy}
                data-testid="headphones-file"
                onClick={() => {
                  void loadHeadphoneFile();
                }}
              >
                {t('mixer.headphones.file')}
              </HardButton>
            </div>
          </div>
          <div className="wavelyne-headphones-side">
            <p
              className="wavelyne-headphones-problem"
              aria-live="polite"
              data-testid="headphones-problem"
            >
              {said !== null && t(said.key, { line: said.line })}
            </p>
            <p className="wavelyne-headphones-playing" data-testid="headphones-playing">
              {view?.hasCurve === true && view.name !== null
                ? t('mixer.headphones.playing', { name: view.name, bands: view.bands })
                : t('mixer.headphones.choose')}
            </p>
            {view?.worstDb != null && (
              <p className="wavelyne-headphones-quiet" data-testid="headphones-fitted">
                {t('mixer.headphones.fitted', { db: view.worstDb.toFixed(1) })}
              </p>
            )}
            <Segmented
              label={t('mixer.headphones.phase')}
              value={phase}
              options={PHASES.map((each) => ({
                value: each,
                label: t(`mixer.headphones.phaseStyle.${each}`),
              }))}
              onChange={(next) => {
                void setHeadphonesPhase(next === 'linear');
              }}
              hint={t('mixer.headphones.phaseHint')}
              testId="headphones-phase"
            />
            <p className="wavelyne-headphones-quiet">{t('mixer.headphones.badgeHint')}</p>
          </div>
        </div>
      </div>
    </div>,
    document.body,
  );
}
