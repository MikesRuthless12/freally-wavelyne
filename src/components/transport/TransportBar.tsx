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
 *
 * # ⛔ Instantaneous, without lying
 *
 * **Owner's requirement, 2026-08-26:** Play, Stop and Record must feel
 * instantaneous. Two things do it, and only one of them touches what is drawn:
 *
 * 1. **One round trip.** Each command answers with the transport *and* the
 *    recorder, so a press is a single hop rather than a command followed by two
 *    reads — and, failing those, by the next one-second poll.
 * 2. **The press acknowledges itself.** `data-pending` lights the moment the
 *    button is pressed and clears when the engine publishes a state that
 *    matches. ⛔ That is an acknowledgement of the *press*, not a claim about
 *    the *engine* — the state readout, `aria-pressed` and the playhead all
 *    still come from what the audio thread published. The two are different
 *    claims and only the second one could be wrong.
 *
 * ⚠ The engine's answer arrives within one audio block, because the transport
 * state rides in the meter snapshot at frame rate rather than on the one-second
 * `audio_status` poll. See `lib/meterBridge.ts`.
 *
 * # ⛔ Record is a toggle, and it starts on the press
 *
 * Pressing Record while a take is being written stops it, exactly as Stop does.
 * There is **no count-in** unless a producer has switched one on in Settings —
 * Record means record, on the press.
 */

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import { useAudioStatus } from '../../state/audio';
import { useTransportPhase } from '../../state/meters';
import {
  abandonPending,
  openTakesFolder,
  record,
  refreshRecord,
  settlePending,
  stop,
  play,
  useTransport,
} from '../../state/transport';

/** ⚠ How often the take's size and drop count are re-read while it writes. */
const POLL_MS = 1_000;

/**
 * How long a press's acknowledgement waits for the engine before it gives up.
 *
 * ⛔ **It has to give up.** With no device open the engine never publishes the
 * state that was asked for, and a button that stayed lit for ever would be
 * claiming something that is not happening. Half a second is far longer than
 * one audio block and short enough that a producer reads it as "that did not
 * work" rather than as a stuck control.
 */
const PENDING_MS = 500;

export function TransportBar() {
  const { t } = useTranslation();
  const state = useAudioStatus((status) => status.status?.transport ?? 'stopped');
  const running = useAudioStatus((status) => status.status?.running ?? false);
  const take = useTransport((store) => store.record);
  const error = useTransport((store) => store.error);
  const pending = useTransport((store) => store.pending);
  // ⚠ **The phase, not the whole reading.** This only ever settles the
  // pending flag, and subscribing to the reading re-rendered the transport bar
  // sixty times a second for a value that changes on a press.
  const phase = useTransportPhase();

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

  // ⛔ **The engine's answer, at frame rate.** The meter snapshot carries the
  // transport state, so a press is acknowledged and then confirmed within one
  // audio block rather than within one second.
  useEffect(() => {
    if (pending === null || phase === null) return;
    settlePending(phase);
  }, [pending, phase]);

  // ⚠ And it gives up rather than staying lit — see `PENDING_MS`.
  useEffect(() => {
    if (pending === null) return undefined;
    const timer = setTimeout(abandonPending, PENDING_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [pending]);

  const rolling = state === 'playing' || state === 'recording' || state === 'countingIn';
  const capturing = state === 'recording' || state === 'countingIn';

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
          // ⚠ The press, acknowledged. Not a claim about the engine — see the
          // module comment.
          data-pending={pending === 'playing'}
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
          data-pending={pending === 'stopped'}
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
          aria-pressed={capturing}
          // ⛔ **A toggle.** Pressing it while a take is being written stops
          // that take, so the label has to say which of the two it will do —
          // a button whose name is wrong half the time is worse than no label.
          aria-label={capturing ? t('transport.stopRecording') : t('transport.record')}
          title={capturing ? t('transport.stopRecording') : t('transport.record')}
          data-hint={t('hints.record')}
          disabled={!running}
          data-pending={pending === 'recording'}
          // ⛔ **Everything in this button is red; while it is recording the dot
          // is the ONE element that is not** — owner's requirement, 2026-08-26.
          // The inversion is what makes "armed" and "running" different at a
          // glance rather than two shades of the same red.
          data-capturing={capturing}
          data-testid="transport-record"
          onClick={() => {
            void record();
          }}
        >
          <span className="ronin-transport-dot" aria-hidden="true" />
        </button>
        {/* ⚠ **Still useful now the arrangement exists.** A take that has been
            recorded but not yet placed on a track is a file, and a producer who
            wants it in another application needs to find it. */}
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
      {take?.writing === true && (
        <output className="ronin-transport-take" data-testid="transport-take">
          {t('transport.writing', { dropped: take.dropped })}
        </output>
      )}

      {/* ⚠ The finished take names its file, so it can be found on disk. */}
      {take != null && !take.writing && take.lastTake !== null && (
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
