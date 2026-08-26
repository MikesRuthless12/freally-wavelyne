/**
 * Play, stop and record.
 *
 * ⛔ **The buttons read the engine's answer, never their own click.**
 * `AudioStatus.transport` is published by the audio thread *after* the block
 * that acted on the request, so Record lights when the engine agrees it is
 * recording. Build Philosophy §5 — a button that lights on click is a button
 * that lies for one block, and that block is the one being listened to.
 *
 * ⛔ **`countingIn` is its own state and the button says so.** During a count-in
 * the metronome clicks and the recorder does **not** write. A transport that
 * showed "recording" through the count would have a producer believe the first
 * bar was captured when it was not.
 *
 * ⚠ **Record can refuse, and the reason is shown.** Nothing armed, an
 * unwritable folder, a previous take still closing — each is a sentence a
 * producer can act on, and each would otherwise be a button that appears dead.
 */

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import { useAudioStatus } from '../../state/audio';
import {
  openTakesFolder,
  record,
  refreshRecord,
  stop,
  play,
  useTransport,
} from '../../state/transport';

/** ⚠ How often the take's size and drop count are re-read while it writes. */
const POLL_MS = 1_000;

export function TransportBar() {
  const { t } = useTranslation();
  const state = useAudioStatus((status) => status.status?.transport ?? 'stopped');
  const running = useAudioStatus((status) => status.status?.running ?? false);
  const take = useTransport((store) => store.record);
  const error = useTransport((store) => store.error);

  // ⚠ Polled only while a take is open. A stopped recorder has nothing that
  // changes, and this goes through `invoke` — see `state/audio.ts` on why the
  // meters deliberately do not.
  const writing = take?.writing ?? false;
  useEffect(() => {
    if (!writing) return undefined;
    const timer = setInterval(() => {
      void refreshRecord();
    }, POLL_MS);
    return () => {
      clearInterval(timer);
    };
  }, [writing]);

  const rolling = state === 'playing' || state === 'recording' || state === 'countingIn';

  return (
    <section className="ronin-transport" aria-label={t('transport.label')} data-testid="transport">
      <div className="ronin-transport-buttons">
        <button
          type="button"
          className="ronin-transport-button"
          data-role="play"
          // ⚠ `aria-pressed`, so the state is carried to a screen reader by the
          // same fact a sighted user sees lit.
          aria-pressed={state === 'playing'}
          aria-label={t('transport.play')}
          title={t('transport.play')}
          data-hint={t('hints.play')}
          // ⛔ Disabled when no device is open. A transport that rolls with
          // nothing to render is a playhead moving in silence.
          disabled={!running}
          data-testid="transport-play"
          onClick={() => {
            void play();
          }}
        >
          ▶
        </button>
        <button
          type="button"
          className="ronin-transport-button"
          data-role="stop"
          aria-label={t('transport.stop')}
          title={t('transport.stop')}
          data-hint={t('hints.stop')}
          disabled={!running && !rolling}
          data-testid="transport-stop"
          onClick={() => {
            void stop();
          }}
        >
          ■
        </button>
        <button
          type="button"
          className="ronin-transport-button"
          data-role="record"
          // ⚠ Lit through the count-in as well: the take is committed the
          // moment Record is pressed, even though nothing is written yet.
          aria-pressed={state === 'recording' || state === 'countingIn'}
          aria-label={t('transport.record')}
          title={t('transport.record')}
          data-hint={t('hints.record')}
          disabled={!running}
          data-testid="transport-record"
          onClick={() => {
            void record();
          }}
        >
          ●
        </button>
        {/* ⛔ **Because Phase 2 has nowhere to DRAW a take.** The arrangement
            view and its clips are TASK-045 to TASK-047 in Phase 4, so a
            recording is a file on disk and nothing else — and a file a
            producer cannot find is indistinguishable from a recording that
            never happened. This is the shortest path from "I pressed record"
            to "here it is". */}
        <button
          type="button"
          className="ronin-transport-button"
          data-role="takes"
          aria-label={t('transport.showTakes')}
          title={t('transport.showTakes')}
          data-hint={t('hints.showTakes')}
          data-testid="transport-takes"
          onClick={() => {
            void openTakesFolder();
          }}
        >
          …
        </button>
      </div>

      <output className="ronin-transport-state" data-testid="transport-state">
        {t(`transport.state.${state}`)}
      </output>

      {/* ⛔ **Never hidden at zero.** A producer needs to know the drop count is
          zero as much as they need to know it is four hundred — a number that
          only appears when something is wrong is one nobody trusts when it is
          absent. */}
      {take !== null && take.writing && (
        <output className="ronin-transport-take" data-testid="transport-take">
          {t('transport.writing', { dropped: take.dropped })}
        </output>
      )}

      {/* ⚠ The finished take names its file, so it can be found on disk. */}
      {take !== null && !take.writing && take.lastTake !== null && (
        <output className="ronin-transport-take" data-testid="transport-last-take">
          {t('transport.lastTake', { path: take.lastTake })}
        </output>
      )}

      {/* ⛔ Truncation is reported, never silently swallowed. The take is still
          valid and still playable; this says what happened to it. */}
      {take?.truncatedBy != null && (
        <output className="ronin-transport-warning" data-testid="transport-truncated">
          {t('transport.truncated', { reason: take.truncatedBy })}
        </output>
      )}

      {error !== null && (
        <output className="ronin-transport-warning" role="alert" data-testid="transport-error">
          {error}
        </output>
      )}
    </section>
  );
}
