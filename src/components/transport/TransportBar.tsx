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

import { refusalText } from '../../lib/refusal';
import { useAudioStatus } from '../../state/audio';
import { useTransportPhase } from '../../state/meters';
import { detachPanel } from '../../state/panels';
import { toggleFloatingPrompter, usePrompter } from '../../state/prompter';
import { useMixer } from '../../state/seam';
import { Glyph } from '../glyphs/Glyph';
import { IconButton, IconToggle } from '../kit/IconButton';
import { LedWord, VRule, type LedState } from '../kit/Panel';

import { Beat } from './Beat';
import { CountIn } from './CountIn';
import { ListenSwitch } from './ListenSwitch';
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
 * How often the recorder is asked while a take is being closed.
 *
 * ⚠ Faster than {@link POLL_MS}, and it is a short window: closing a file and
 * scanning it takes a moment, and at the end of it a clip appears in the
 * arrangement. A producer is watching for exactly that.
 */
const FINISH_POLL_MS = 200;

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

  /**
   * ⛔ **Which track a take would land on** — owner's requirement,
   * 2026-08-26: *"if you go to record you don't record into a track you didn't
   * expect to record into."*
   *
   * ⛔ **The ARMED track, not the selected one, and the difference is the
   * whole point.** Selecting a strip says *this is what I am working on*;
   * arming it says *record this*. They are deliberately separate — collapsing
   * them is how a producer tracking a loud source in a small room gets feedback
   * the instant they click a strip — so the one that decides where the audio
   * goes has to be said out loud, next to the button that starts it.
   *
   * ⚠ Read from the rack rather than kept beside it: `armed` is the engine's
   * answer, and a second copy here would be a second opinion about what is
   * about to be recorded.
   */
  const armed = useMixer((store) => store.strips.find((strip) => strip.armed)?.name ?? null);

  // ⚠ Polled only while a take is open. A stopped recorder has nothing that
  // changes, and this goes through `invoke` — see `state/audio.ts` on why the
  // meters deliberately do not.
  //
  // ⛔ **Through the finish, not only through the writing.** `writing` goes
  // false the instant Stop is pressed, because the file is closed on a worker
  // thread — and it is that worker that puts the take on the track. Polling
  // that stopped at `writing` would stop one poll before the clip existed, so
  // the arrangement would not learn about it until something else happened to
  // ask. ⚠ Faster while finishing: this is a producer waiting to see their
  // take appear, not a background number.
  const writing = take?.writing ?? false;
  const finishing = take?.finishing ?? false;
  useEffect(() => {
    if (!writing && !finishing) return undefined;
    const timer = setInterval(
      () => {
        void refreshRecord();
      },
      finishing ? FINISH_POLL_MS : POLL_MS,
    );
    return () => {
      clearInterval(timer);
    };
  }, [writing, finishing]);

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

  // ⚠ Read here rather than inside the button, so the label and `aria-pressed`
  // are the same fact — § F-34's *"the button IS the state"*.
  const floating = usePrompter((store) => store.floating);

  const rolling = state === 'playing' || state === 'recording' || state === 'countingIn';
  const capturing = state === 'recording' || state === 'countingIn';
  // ⚠ The state's LED: lit while it plays, the record red while it captures.
  const lit: LedState = capturing ? 'stop' : state === 'playing' ? 'on' : 'off';
  const recordName = capturing ? t('transport.stopRecording') : t('transport.record');

  return (
    <section
      className="wavelyne-transport"
      aria-label={t('transport.label')}
      data-testid="transport"
    >
      {/* ⛔⛔ **THE LAYOUT PASS** — TASK-437I (the owner's pick, direction C):
          Play, Stop and Record are the transport's own caps, side by side in one
          recessed well — each its glyph, its name and the kit's tooltip. ⚠ They
          keep their own class, because Record is red (owner, 2026-08-26) and a
          kit cap's on look is green; the press acknowledgement is theirs too. */}
      <div
        className="wavelyne-transport-buttons wavelyne-kit-well"
        data-testid="transport-cluster"
      >
        <button
          type="button"
          className="wavelyne-transport-button"
          data-role="play"
          // ⚠ `aria-pressed`, so the state is carried to a screen reader by the
          // same fact a sighted user sees lit. ⛔ TASK-902: lit while the transport
          // ROLLS — playing, and through a take (it went dark the moment Record
          // began, with the song still playing under the take). ⚠ Not while it
          // counts in: nothing rolls yet.
          aria-pressed={state === 'playing' || state === 'recording'}
          aria-label={t('transport.play')}
          data-tip={t('transport.play')}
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
          <Glyph name="play" size={16} />
          {/* ⛔ TASK-902: the kit's LED pip — a hollow ring off, a lit dot on: a
              second cue beside the colour, the look every latching cap has. */}
          <span className="wavelyne-kit-pip" aria-hidden="true" />
        </button>
        <button
          type="button"
          className="wavelyne-transport-button"
          data-role="stop"
          // ⛔⛔ **STOP IS LIT WHILE THE TRANSPORT IS STOPPED** — TASK-902 (the
          // owner, 2026-11-16: *"when you hit the play/stop/record buttons that
          // there is a toggled look to them so you know what it's doing"*). ▶ It
          // had no state at all, so a stopped transport was three keys with
          // nothing lit. ⚠ From what the ENGINE published, like Play: a press is
          // acknowledged by `data-pending` and lights nothing by itself.
          aria-pressed={state === 'stopped'}
          aria-label={t('transport.stop')}
          data-tip={t('transport.stop')}
          data-hint={t('hints.stop')}
          disabled={!running && !rolling}
          data-pending={pending === 'stopped'}
          data-testid="transport-stop"
          onClick={() => {
            void stop();
          }}
        >
          <Glyph name="stop" size={16} />
          <span className="wavelyne-kit-pip" aria-hidden="true" />
        </button>
        <button
          type="button"
          className="wavelyne-transport-button"
          data-role="record"
          // ⚠ Lit through the count-in as well: the take is committed the
          // moment Record is pressed, even though nothing is written yet.
          aria-pressed={capturing}
          // ⛔ **A toggle.** Pressing it while a take is being written stops
          // that take, so the label has to say which of the two it will do —
          // a button whose name is wrong half the time is worse than no label.
          aria-label={recordName}
          data-tip={recordName}
          data-hint={t('hints.record')}
          disabled={!running}
          data-pending={pending === 'recording'}
          // ⛔ **Everything in this button is red; while it is recording the dot
          // is the ONE element that is not** — owner's requirement, 2026-08-26.
          // The inversion is what makes "armed" and "running" different at a
          // glance rather than two shades of the same red.
          // ⛔ TASK-902: the fill is a take being WRITTEN. Counting in has a look
          // of its own (`data-counting`, the thick ring): it was the filled key
          // too, so a count-in read as a take already under way.
          data-capturing={state === 'recording'}
          data-counting={state === 'countingIn'}
          data-testid="transport-record"
          onClick={() => {
            void record();
          }}
        >
          <span className="wavelyne-transport-dot" aria-hidden="true" />
        </button>
      </div>

      <VRule />

      <div className="wavelyne-transport-tools">
        {/* ⚠ **Still useful now the arrangement exists.** A take that has been
            recorded but not yet placed on a track is a file, and a producer who
            wants it in another application needs to find it. */}
        <IconButton
          glyph="folder"
          label={t('transport.showTakes')}
          data-hint={t('hints.showTakes')}
          testId="transport-takes"
          onClick={() => {
            void openTakesFolder();
          }}
        />

        {/* ⛔⛔ **THE PROMPTER'S TWO AFFORDANCES, AND THEY LIVE HERE ON
            PURPOSE** — TASK-119, § F-14.

            ▶ § F-14's three display modes are *inline in the lane*, *a large
            floating prompter* and *a detached window*. The first is the lyrics
            glyph in the arrangement's own toolbar (TASK-118); these are the
            other two.

            ⛔ **They are in the transport bar rather than in the Lyric Lane, and
            the reason is reachability.** The lane is a row of the arrangement
            that only exists once a project is open and the toggle has been
            pressed — so a prompter opened from inside it would be a prompter a
            vocalist could not reach with the session already rolling, and
            `detach-prompter` would not exist for `panels.test.tsx`'s
            *"offers every detachable region a way out"* loop to find. This bar
            is drawn in every session, which is exactly the claim § F-14's ⛔
            *"never require the second window"* needs: **Float** is the full-size
            prompter on one screen and it is one press away, always.

            ⚠ **Neither is disabled with the engine closed**, unlike Play and
            Record. Reading the words is not making a sound. */}
        <IconToggle
          glyph="lyrics"
          on={floating}
          label={floating ? t('prompter.close') : t('prompter.open')}
          data-hint={t('hints.prompter')}
          testId="prompter-float"
          onChange={toggleFloatingPrompter}
        />
        {/* ⛔ **`detach-prompter` is the id `Region` gives every other detachable
            region's button**, and `panels.test.tsx` loops `DETACHABLE_IDS`
            looking for exactly that name. ⚠ Deliberately the same convention:
            the prompter has no `Region` header to carry one, and inventing a
            second name would have taken it out of that loop — which is the one
            gate that can see a region nobody can get out of. */}
        <IconButton
          glyph="detach"
          label={t('prompter.window')}
          data-hint={t('hints.prompterWindow')}
          testId="detach-prompter"
          onClick={() => {
            void detachPanel('prompter');
          }}
        />

        {/* ⛔ **The metronome, which had no control anywhere.** The project
            has carried `settings.metronome` since Phase 3 and
            `ArrangementEdit::SetMetronome` has committed it — with nothing in the
            interface able to send one and nothing in the seam pushing it to the
            engine. The `M` toggles it and the dots beside it swap on the beat,
            as the owner drew it. See `Beat`. */}
        <Beat />
      </div>

      <VRule />

      {/* ⛔⛔ **PATTERN / SONG** — TASK-387C, FL Studio's switch: what Play
          plays. Beside the buttons it changes the meaning of. */}
      <ListenSwitch />

      {/* ⛔ **How long before the vocal starts.** Owner's requirement — see
          `CountIn`. */}
      <CountIn />

      {/* ⚠ An LED word: the LED is never alone, the state is always said. */}
      <output className="wavelyne-transport-state" data-testid="transport-state">
        <LedWord state={lit}>{t(`transport.state.${state}`)}</LedWord>
      </output>

      {/* ⛔ **What Record will capture, said before it is pressed.** ⚠ It
          reads *no track is armed* rather than disappearing: a readout that is
          only there when something is armed is one a producer does not think to
          look for when nothing is. */}
      <output
        className="wavelyne-transport-armed"
        data-armed={armed !== null}
        data-testid="transport-armed"
      >
        <LedWord state={armed === null ? 'off' : 'stop'}>
          {armed === null
            ? t('transport.nothingArmed')
            : t('transport.armedTrack', { track: armed })}
        </LedWord>
      </output>

      {/* ⛔ **Never hidden at zero.** A producer needs to know the drop count is
          zero as much as they need to know it is four hundred — a number that
          only appears when something is wrong is one nobody trusts when it is
          absent. */}
      {take?.writing === true && (
        <output className="wavelyne-transport-take" data-testid="transport-take">
          {t('transport.writing', { dropped: take.dropped })}
        </output>
      )}

      {/* ⚠ The finished take names its file, so it can be found on disk. */}
      {take != null && !take.writing && take.lastTake !== null && (
        <output className="wavelyne-transport-take" data-testid="transport-last-take">
          {t('transport.lastTake', { path: take.lastTake })}
        </output>
      )}

      {/* ⛔ **A take that reached the disk and not the arrangement says so.**
          The recorder used to write a file and stop there, and a producer had
          no way at all to tell that their performance had not been placed. */}
      {take?.placementProblem != null && (
        <output
          className="wavelyne-transport-warning"
          role="alert"
          data-testid="transport-unplaced"
        >
          {/* ⛔ A keyed refusal (a locked track's) said in the producer's language (398.2 T6). */}
          {t('transport.notPlaced', { reason: refusalText(take.placementProblem) })}
        </output>
      )}

      {/* ⛔ Truncation is reported, never silently swallowed. The take is still
          valid and still playable; this says what happened to it. */}
      {take?.truncatedBy != null && (
        <output className="wavelyne-transport-warning" data-testid="transport-truncated">
          {t('transport.truncated', { reason: take.truncatedBy })}
        </output>
      )}

      {error !== null && (
        <output className="wavelyne-transport-warning" role="alert" data-testid="transport-error">
          {error}
        </output>
      )}
    </section>
  );
}
