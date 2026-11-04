/**
 * The latency calibration — Phase M5, TASK-405 (Handscore's PRD FR-162), in the Listen dialog: how
 * long a sound takes to leave Wavelyne and come back in, measured one of two ways — eight clicks
 * looped back (a cable from the output to the input, or the speakers into the microphone), or the
 * learner playing along with them — its progress, the result with its spread, and Keep or Try
 * again. Kept, the number belongs to this input on this computer and is taken off everything
 * heard; the number kept for the input open now is shown.
 *
 * ▶ Carried from Freally Handscore's `src/components/Listen/Calibrate.tsx` at `7949472`, on
 * Wavelyne's command keys (`hardware/HardButton.tsx`, every key one width) and with each way's
 * sentences from a written-out table (`keys.ts`).
 */

import { useTranslation } from 'react-i18next';
import { useShallow } from 'zustand/react/shallow';

import { calibrate, keepCalibration, useListen } from '../../../score/state/listen';
import { HardButton } from '../../hardware/HardButton';
import { METHOD_KEYS, METHODS } from './keys';
import './listen.css';

/** A day kept (days since 1970 in the learner's time zone) as the learner reads a date. */
function dateOf(day: number, language: string): string {
  return new Date(day * 86_400_000).toLocaleDateString(language, {
    timeZone: 'UTC',
    dateStyle: 'medium',
  });
}

export function Calibrate() {
  const { t, i18n } = useTranslation('score');
  // Each poll's status is a new object: drawn again only when the calibration has moved.
  const { state, method, sent, found, of, ms, spreadMs } = useListen(
    useShallow((s) => s.status.calibration),
  );
  const input = useListen((s) => s.status.input);
  // The settings, loaded as the Listen dialog opens.
  const kept = useListen((s) => (input ? s.devices?.settings.latency[input] : undefined));

  return (
    <section className="wavelyne-listen-calibrate" data-testid="listen-calibrate">
      <p className="wavelyne-listen-calibrate-intro">{t('listen.calibrate.intro')}</p>

      {(state === 'idle' || state === 'refused') && (
        <div className="wavelyne-listen-calibrate-methods">
          {METHODS.map((way) => (
            <div key={way} className="wavelyne-listen-calibrate-method">
              <HardButton
                data-testid={`listen-calibrate-${way}`}
                onClick={() => void calibrate(way)}
              >
                {t(METHOD_KEYS[way].label)}
              </HardButton>
              <p className="wavelyne-listen-quiet">{t(METHOD_KEYS[way].how)}</p>
            </div>
          ))}
        </div>
      )}

      {state === 'running' && (
        <div className="wavelyne-listen-calibrate-running">
          <div
            className="wavelyne-listen-calibrate-bar"
            role="progressbar"
            aria-label={t('listen.calibrate.progress')}
            aria-valuemin={0}
            aria-valuemax={of}
            aria-valuenow={sent}
            data-testid="listen-calibrate-progress"
          >
            <span style={{ inlineSize: `${(sent / Math.max(1, of)) * 100}%` }} />
          </div>
          <p className="wavelyne-listen-quiet">
            {t('listen.calibrate.running', { sent, of, found })}
          </p>
        </div>
      )}

      {/* ⚠ Always in the page: a live region must be there before it speaks. */}
      <div className="wavelyne-listen-calibrate-outcome" aria-live="polite">
        {state === 'done' && ms !== null && (
          <div className="wavelyne-listen-calibrate-result" data-testid="listen-calibrate-result">
            <p className="wavelyne-listen-calibrate-ms">{t('listen.calibrate.result', { ms })}</p>
            <p className="wavelyne-listen-quiet">
              {t('listen.calibrate.spread', { spread: spreadMs ?? 0 })}
            </p>
            <div className="wavelyne-listen-keys">
              <HardButton
                primary
                data-testid="listen-calibrate-keep"
                onClick={() => void keepCalibration()}
              >
                {t('listen.calibrate.keep')}
              </HardButton>
              <HardButton
                data-testid="listen-calibrate-again"
                onClick={() => void calibrate(method ?? 'loop')}
              >
                {t('listen.calibrate.again')}
              </HardButton>
            </div>
          </div>
        )}
        {state === 'refused' && (
          <p className="wavelyne-listen-calibrate-refused" data-testid="listen-calibrate-refused">
            {t(METHOD_KEYS[method ?? 'loop'].refused, { found, of })}
          </p>
        )}
      </div>

      <p className="wavelyne-listen-quiet" data-testid="listen-calibrate-kept">
        {kept
          ? t('listen.calibrate.kept', {
              ms: kept.ms,
              how: t(METHOD_KEYS[kept.method].kept),
              date: dateOf(kept.day, i18n.language),
            })
          : t('listen.calibrate.none')}
      </p>
    </section>
  );
}
