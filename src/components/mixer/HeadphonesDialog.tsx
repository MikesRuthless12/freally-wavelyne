/**
 * ⛔⛔ **CHOOSING THE HEADPHONES** — TASK-868. The dialog the master's
 * Headphones key opens: the models a correction curve is published for, a
 * curve file of the producer's own, the phase, and the one permission the
 * feature needs.
 *
 * ## ⛔ Nothing is downloaded until the producer says so
 *
 * Wavelyne carries only the NAMES of headphones. Picking a model fetches that
 * model's one small text file from the open AutoEq project — and only once the
 * producer has allowed it, here, in words that say what is fetched and that
 * nothing about them is sent (his answer of 2026-11-16: *"Opt-in download +
 * files"*). ⚠ The page does not decide: `headphones_pick` reads the stored
 * preference itself and answers `downloadsOff` when it is off, which is when
 * the question is put. A curve file of their own never touches the network.
 *
 * ## ⚠ What it does not show
 *
 * The curve's numbers. The page says what is playing (a name, how many bands,
 * how closely a file was fitted); the measurement stays in the backend.
 */

import { useEffect, useId, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';

import type { CurveRefusal } from '../../bindings/CurveRefusal';
import {
  allowHeadphoneDownloads,
  loadHeadphoneFile,
  loadHeadphones,
  pickHeadphones,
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
    case 'unreachable':
      return { key: 'mixer.headphones.problem.unreachable' };
    case 'notListed':
      return { key: 'mixer.headphones.problem.notListed' };
    case 'unreadable':
      return { key: 'mixer.headphones.problem.unreadable' };
    case 'refused':
      return refusalWords(problem.refusal);
  }
}

export function HeadphonesDialog({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation();
  const title = useId();
  const list = useId();
  const keys = useModalKeys<HTMLDivElement>(true, onClose);
  // ⚠ Mounted on a press: it opens with its sound, and closes with one as it goes.
  useModalSound(true, true);
  const view = useHeadphones((state) => state.view);
  const models = useHeadphones((state) => state.models);
  const busy = useHeadphones((state) => state.busy);
  const problem = useHeadphones((state) => state.problem);
  const [search, setSearch] = useState('');
  const [picked, setPicked] = useState<string | null>(view?.fromFile === false ? view.name : null);
  // ⛔ The model the question is being put about: set when a pick came back
  // `downloadsOff`, and only then.
  const [asking, setAsking] = useState<string | null>(null);
  const listbox = useRef<HTMLDivElement>(null);

  useEffect(() => {
    void loadHeadphones();
  }, []);

  const shown = useMemo(() => {
    const words = search.trim().toLowerCase().split(/\s+/).filter(Boolean);
    if (words.length === 0) return models;
    return models.filter((model) => {
      const name = model.toLowerCase();
      return words.every((word) => name.includes(word));
    });
  }, [models, search]);

  // The picked model kept in view as the arrows move it.
  useEffect(() => {
    if (picked === null) return;
    const row = listbox.current?.querySelector<HTMLElement>('[aria-selected="true"]');
    row?.scrollIntoView?.({ block: 'nearest' });
  }, [picked]);

  const use = async (model: string) => {
    const outcome = await pickHeadphones(model);
    // ⛔ The backend said the producer has not allowed downloads: put the
    // question. Nothing was asked of the network.
    setAsking(outcome === 'downloadsOff' ? model : null);
  };

  const move = (by: number | 'first' | 'last') => {
    if (shown.length === 0) return;
    const at = picked === null ? -1 : shown.indexOf(picked);
    const next =
      by === 'first'
        ? 0
        : by === 'last'
          ? shown.length - 1
          : Math.min(Math.max(at + by, 0), shown.length - 1);
    setPicked(shown[next] ?? null);
  };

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
            <input
              type="search"
              className="wavelyne-headphones-search"
              value={search}
              placeholder={t('mixer.headphones.search')}
              aria-label={t('mixer.headphones.search')}
              aria-controls={list}
              data-testid="headphones-search"
              onChange={(event) => {
                setSearch(event.target.value);
              }}
            />
            {shown.length === 0 ? (
              <p className="wavelyne-headphones-quiet" data-testid="headphones-no-match">
                {t('mixer.headphones.noMatch')}
              </p>
            ) : (
              <div
                ref={listbox}
                id={list}
                role="listbox"
                tabIndex={0}
                aria-label={t('mixer.headphones.search')}
                aria-activedescendant={
                  picked !== null && shown.includes(picked)
                    ? `${list}-${String(shown.indexOf(picked))}`
                    : undefined
                }
                className="wavelyne-headphones-models"
                data-testid="headphones-models"
                onKeyDown={(event) => {
                  if (event.key === 'ArrowDown') move(1);
                  else if (event.key === 'ArrowUp') move(-1);
                  else if (event.key === 'Home') move('first');
                  else if (event.key === 'End') move('last');
                  else if (event.key === 'Enter' && picked !== null && !busy) void use(picked);
                  else return;
                  event.preventDefault();
                  event.stopPropagation();
                }}
              >
                {shown.map((model, index) => (
                  <div
                    key={model}
                    id={`${list}-${String(index)}`}
                    role="option"
                    aria-selected={model === picked}
                    className="wavelyne-headphones-model"
                    onClick={() => {
                      setPicked(model);
                    }}
                    onDoubleClick={() => {
                      if (!busy) void use(model);
                    }}
                  >
                    {model}
                  </div>
                ))}
              </div>
            )}
            <div className="wavelyne-headphones-keys">
              <HardButton
                primary
                disabled={picked === null || busy}
                data-testid="headphones-use"
                onClick={() => {
                  if (picked !== null) void use(picked);
                }}
              >
                {busy ? t('mixer.headphones.busy') : t('mixer.headphones.use')}
              </HardButton>
              <HardButton
                disabled={busy}
                data-testid="headphones-file"
                onClick={() => {
                  setAsking(null);
                  void loadHeadphoneFile();
                }}
              >
                {t('mixer.headphones.file')}
              </HardButton>
            </div>
          </div>
          <div className="wavelyne-headphones-side">
            {/* ⛔ The question, put only when a pick came back refused for it. */}
            {asking !== null && (
              <div
                className="wavelyne-headphones-consent"
                role="group"
                aria-label={t('mixer.headphones.allow')}
                data-testid="headphones-consent"
              >
                <p>{t('mixer.headphones.consent')}</p>
                <HardButton
                  primary
                  disabled={busy}
                  data-testid="headphones-allow"
                  onClick={() => {
                    const model = asking;
                    void allowHeadphoneDownloads(true).then(() => use(model));
                  }}
                >
                  {t('mixer.headphones.allow')}
                </HardButton>
              </div>
            )}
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
            <label className="wavelyne-field-inline">
              <input
                type="checkbox"
                checked={view?.downloads === true}
                data-testid="headphones-downloads"
                onChange={(event) => {
                  void allowHeadphoneDownloads(event.target.checked);
                }}
              />
              {t('mixer.headphones.allowed')}
            </label>
            <p className="wavelyne-headphones-quiet">{t('mixer.headphones.badgeHint')}</p>
            <p className="wavelyne-headphones-quiet">{t('mixer.headphones.credit')}</p>
          </div>
        </div>
      </div>
    </div>,
    document.body,
  );
}
