/**
 * ⛔⛔ **WHAT A CLIP CONVERSION IS DOING, AND WHAT IT DID** — TASK-099A.
 *
 * ⛔ **Determinate, which the task asks for in as many words:** *"One undo step
 * for the whole conversion, and determinate progress."* ⚠ The figure is the
 * engine's, carried on the meter snapshot; nothing here predicts it.
 *
 * ⛔⛔ **AND IT SAYS WHAT IT FOUND, INCLUDING WHAT IT COULD NOT.** FR-054: the
 * conversion will be imperfect and must **say so** rather than fabricate. A
 * transcription that pitched four of eleven onsets is not a failure and is not a
 * success — it is a result the producer has to be told about before they build
 * on it.
 *
 * ⚠ **The bar goes away when the pass finishes**, rather than sitting full: a
 * full bar that never leaves is a control saying *something happened once*.
 */

import { useTranslation } from 'react-i18next';

import { dismiss, useConvert } from '../../state/convert';

import { percentOf } from './layout';
import { ProgressBar } from './ProgressBar';

export function ConvertBar() {
  const { t } = useTranslation();
  const step = useConvert((state) => state.step);
  const progress = useConvert((state) => state.progress);
  const result = useConvert((state) => state.result);
  const error = useConvert((state) => state.error);

  if (step !== null) {
    return (
      <p className="wavelyne-convert" role="status" data-testid="convert-progress">
        <span className="wavelyne-convert-what">{t(`convert.${step}`)}</span>
        <ProgressBar percent={percentOf(progress)} label={t(`convert.${step}`)} />
      </p>
    );
  }

  if (error !== null) {
    return (
      <p className="wavelyne-convert" role="status" data-testid="convert-error">
        <span className="wavelyne-convert-what">{error}</span>
        <button
          type="button"
          className="wavelyne-strip-button"
          aria-label={t('project.dismiss')}
          onClick={dismiss}
        >
          ✕
        </button>
      </p>
    );
  }

  if (result === null) return null;

  return (
    <p className="wavelyne-convert" role="status" data-testid="convert-result">
      <span className="wavelyne-convert-what">
        {result.voice === null
          ? t('convert.heard', { count: result.notes })
          : t('convert.rendered', { name: result.name })}
      </span>

      {/* ⛔⛔ **FR-054, on screen.** What could not be pitched is said out loud;
          the tempting failure is a fallback pitch, which hands a producer a
          melody their recording does not contain. */}
      {result.unpitched > 0 && (
        <span className="wavelyne-convert-note" data-testid="convert-unpitched">
          {t('convert.unpitched', { count: result.unpitched })}
        </span>
      )}

      {/* ⛔ **Which instrument made the sound, and whether it was the track's
          own.** A render that silently chose a different sound from the one on
          the track is a bug the producer cannot see. */}
      {result.voice !== null && (
        <span className="wavelyne-convert-note" data-testid="convert-voice">
          {result.voiceIsDefault
            ? t('convert.substituted', { voice: result.voice })
            : t('convert.through', { voice: result.voice })}
        </span>
      )}

      {result.effects.length > 0 && (
        <span className="wavelyne-convert-note" data-testid="convert-effects">
          {t('convert.effects', { effects: result.effects.join(', ') })}
        </span>
      )}

      <button
        type="button"
        className="wavelyne-strip-button"
        aria-label={t('project.dismiss')}
        onClick={dismiss}
      >
        ✕
      </button>
    </p>
  );
}
