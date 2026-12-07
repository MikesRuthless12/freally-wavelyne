/**
 * ⛔⛔ **THE INDICATOR THAT CANNOT BE HIDDEN** — TASK-482 (PRD FR-145; the plan's FR-023:
 * *"recording indicator always visible while listening … cannot be hidden"*).
 *
 * While Retro Record captures, waits or still holds what it heard, this pill is drawn — in the
 * main window and in every detached panel's — above everything else on the page, the modal scrims
 * included. ⛔ **It has no close, no setting turns it off, and nothing may cover it**: its layer is
 * the page's highest (`retro.css`), it is portalled to the body so no panel's stacking context can
 * clip it, and it is not colour alone — an LED with a word, the time held and the memory it takes.
 * Pressing it opens the panel, where capture is turned off or wiped.
 *
 * ⚠ It also says the last save, for a few seconds, wherever it was pressed from — the key, the
 * foot-switch, the global hotkey or the tray — so a save from outside the window is never silent.
 */

import { useEffect, useState } from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';

import { clock, isLive, memory, openRetro, savedSaying, useRetro } from '../../retro/state';
import { STATE_KEYS, ledOf } from './led';
import { LedWord } from '../kit/Panel';
import './retro.css';

/** How long a save is said (ms). */
const SAID_MS = 4000;

/**
 * @param opens Whether its click opens the Retro panel. ⛔ Gemini's review, B-17: `false` in a
 *   detached panel window, which draws no Retro panel: there the pill shows the state and is no
 *   button, so a click can neither do nothing nor set the window polling five times a second.
 */
export function RetroIndicator({ opens = true }: { readonly opens?: boolean } = {}) {
  const { t } = useTranslation();
  const status = useRetro((s) => s.status);
  // ⛔ R6-6: every save ASKED, refused ones too — a refusal counts no save and names nothing, so
  // the same refusal twice was said once.
  const attempts = status?.attempts ?? 0;
  const last = status?.lastSaved ?? null;
  const [toast, setToast] = useState<string | null>(null);
  // ⚠ `undefined` until the first status: what was saved before this window opened is not news.
  const [seen, setSeen] = useState<string | null | undefined>(undefined);

  // ⛔ A save, said — once per save asked, however it was pressed.
  const key = last === null ? null : `${attempts}:${last.name}:${last.problem ?? ''}`;
  if (status !== null && key !== seen) {
    setSeen(key);
    if (seen !== undefined && last !== null) setToast(savedSaying(last));
  }
  useEffect(() => {
    if (toast === null) return;
    const timer = setTimeout(() => setToast(null), SAID_MS);
    return () => clearTimeout(timer);
  }, [toast]);

  if (!isLive(status) && toast === null) return null;
  const state = status?.state ?? 'off';
  const word = t(STATE_KEYS[state]);
  const held = clock(status?.heldSeconds ?? 0);
  const ram = memory(status?.ramBytes ?? 0);
  const label = t('retro.indicator', { state: word, clock: held, memory: ram });
  return createPortal(
    <div className="wavelyne-retro-indicator" data-testid="retro-indicator" data-state={state}>
      {isLive(status) && opens && (
        <button
          type="button"
          className="wavelyne-retro-pill"
          aria-label={label}
          data-tip={t('retro.indicatorOpen')}
          data-testid="retro-indicator-open"
          onClick={openRetro}
        >
          <LedWord state={ledOf(status)}>{word}</LedWord>
          <span className="wavelyne-retro-pill-figure">{held}</span>
          <span className="wavelyne-retro-pill-figure">{ram}</span>
        </button>
      )}
      {isLive(status) && !opens && (
        <span className="wavelyne-retro-pill" role="status" aria-label={label}>
          <LedWord state={ledOf(status)}>{word}</LedWord>
          <span className="wavelyne-retro-pill-figure">{held}</span>
          <span className="wavelyne-retro-pill-figure">{ram}</span>
        </span>
      )}
      {toast !== null && (
        <p className="wavelyne-retro-pill-toast" role="status" data-testid="retro-indicator-said">
          {toast}
        </p>
      )}
    </div>,
    document.body,
  );
}
