/**
 * ⛔ **Session Rewind and Branch** — TASK-063, FR-024, § F-10.
 *
 * *"A second timeline — not of the song, of the session. Drag it and watch the
 * arrangement rebuild itself backwards. Stop anywhere and press Branch to fork
 * the project from that moment into an alternate take, keeping both."*
 *
 * ⛔ **SCRUBBING IS A VIEW.** Dragging asks the backend to replay into a SHADOW
 * project and hands back only its arrangement; the log and the producer's own
 * session are untouched. § F-10: *"Never mutate the log while scrubbing."*
 *
 * ⛔ **RELEASE DOES NOTHING UNTIL A CHOICE IS MADE.** Three actions — *Return to
 * now*, *Undo to here*, *Branch from here* — and the drag itself commits none of
 * them. A scrub that quietly rewound a session would be the most frightening
 * gesture in the product.
 */

import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ArrangementView } from '../../bindings/ArrangementView';
import type { Moment } from '../../bindings/Moment';
import { callBackend, callBackendResult } from '../../lib/backend';
import { refreshArrangement, useArrangement } from '../../state/arrangement';
import { absorb } from '../../state/seam';
import { undo } from '../../state/project';
import { stop } from '../../state/transport';
import { hueOf } from './hueOf';

/** What a release is waiting for a producer to choose. */
type Choice = 'none' | 'chosen';

/**
 * ⛔⛔ **WHY THE READ HAS A STATE OF ITS OWN, AND IS NOT JUST `moments.length`.**
 *
 * ⚠ **`callBackend` folds every failure into `undefined` on purpose** — see its
 * own header, which is right for almost everything. ▶ Here it meant that
 * `setMoments(found ?? [])` rendered *three different situations identically*:
 * the read still in flight, the read having failed, and a session in which
 * nothing has happened. All three read **"0 moments"** over an empty strip.
 *
 * ⛔ **That is not a cosmetic gap — it is a wrong answer.** A producer whose read
 * failed was shown a truthful-looking history of a session that had none, on the
 * one surface whose entire job is to say what happened. Build Philosophy §9 asks
 * for all four states designed; this had one drawn four times.
 */
type Reading = 'asking' | 'settled' | 'noEngine';

export function SessionRewind() {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [moments, setMoments] = useState<Moment[]>([]);
  const [reading, setReading] = useState<Reading>('asking');
  const [at, setAt] = useState<number | null>(null);
  const [choice, setChoice] = useState<Choice>('none');

  // ⚠ Re-read when the arrangement changes, so an edit made since the strip
  // was opened appears in it without a second gesture.
  const view = useArrangement((state) => state.view);

  useEffect(() => {
    let alive = true;
    if (!open) return;
    setReading('asking');
    void callBackend<Moment[]>('session_moments', {}).then((found) => {
      if (!alive) return;
      setMoments(found ?? []);
      // ⚠ `undefined` is "no engine, or the read failed" — the two are one
      // situation for a producer, and neither is "nothing happened".
      setReading(found === undefined ? 'noEngine' : 'settled');
    });
    return () => {
      alive = false;
    };
  }, [open, view]);

  /**
   * ⛔⛔ **WHICH REBUILD IS THE CURRENT ONE.**
   *
   * ▶ `session_rewind` replays the log into a shadow project, so its cost
   * grows with how far back the handle is. ⛔ Dragging BACKWARDS therefore
   * issues requests that get progressively **cheaper**, and a cheap later one
   * can answer before an expensive earlier one — leaving the arrangement
   * showing a moment the handle is not on, for as long as the producer looks at
   * it. Nothing recovers from that except moving the handle again.
   *
   * ⚠ The same shape `state/audition.ts` and `state/preview.ts` already use,
   * and for the same reason: each scrub takes a ticket, and an answer that is
   * not the newest is dropped. ⚠ A `ref` rather than a `useState` because
   * nothing on screen depends on the ticket — rendering on it would be a
   * re-render per pointer move.
   */
  const ticket = useRef(0);

  /** ⛔ Rebuilds the arrangement behind the handle. A VIEW, not an edit. */
  const scrubTo = (lamport: number): void => {
    setAt(lamport);
    const mine = ++ticket.current;
    void callBackend<ArrangementView>('session_rewind', { lamport }).then((rebuilt) => {
      // ⛔ A newer scrub has been asked for, so this answer is about a moment
      // the handle has already left.
      if (mine !== ticket.current) return;
      if (rebuilt !== undefined) useArrangement.setState({ view: rebuilt });
    });
  };

  const returnToNow = (): void => {
    setAt(null);
    setChoice('none');
    // ⛔ **And it takes a ticket too.** *Return to now* is losable the same
    // way: a scrub still in flight would land after it and put the producer
    // back in the past they just left. ⚠ Claiming the ticket without using it
    // is what invalidates every outstanding scrub.
    ticket.current += 1;
    void refreshArrangement();
  };

  if (!open) {
    return (
      <div className="wavelyne-rewind" data-testid="session-rewind">
        <button
          type="button"
          className="wavelyne-roll-button"
          aria-expanded={false}
          data-testid="rewind-toggle"
          onClick={() => {
            setOpen(true);
          }}
        >
          {t('history.sessionRewind')}
        </button>
      </div>
    );
  }

  return (
    <div className="wavelyne-rewind" data-testid="session-rewind">
      <div data-fluid-row className="wavelyne-rewind-head">
        <button
          type="button"
          className="wavelyne-roll-button"
          aria-expanded
          data-testid="rewind-toggle"
          onClick={() => {
            returnToNow();
            setOpen(false);
          }}
        >
          {t('history.sessionRewind')}
        </button>

        <span className="wavelyne-rewind-count" data-testid="rewind-count">
          {/* ⛔ The count is only the truth once the read has settled. */}
          {reading === 'settled'
            ? t('history.moments', { count: moments.length })
            : t('history.reading')}
        </span>

        {/* ⛔ **The three actions § F-10 names**, and none of them happens on
            release. A scrub that quietly rewound a session would be the most
            frightening gesture in the product. */}
        {choice === 'chosen' && at !== null && (
          <>
            <button
              type="button"
              className="wavelyne-roll-button"
              data-testid="rewind-return"
              onClick={returnToNow}
            >
              {t('history.returnToNow')}
            </button>

            <button
              type="button"
              className="wavelyne-roll-button"
              data-testid="rewind-undo"
              onClick={() => {
                // ⚠ **An ordinary undo**, which is redoable — § F-10. Nothing
                // here is a second way to change history.
                void undo();
                returnToNow();
              }}
            >
              {t('history.undoToHere')}
            </button>

            <button
              type="button"
              className="wavelyne-roll-button"
              data-testid="rewind-branch"
              onClick={() => {
                void callBackendResult<Parameters<typeof absorb>[0]>('session_branch', {
                  name: t('history.branchName', { lamport: at }),
                  lamport: at,
                }).then(({ value }) => {
                  absorb(value);
                  returnToNow();
                });
              }}
            >
              {t('history.branchFromHere')}
            </button>
          </>
        )}

        <span className="wavelyne-region-fill" aria-hidden="true" />
      </div>

      {/* ⛔⛔ **THE FOUR STATES, EACH DRAWN AS ITSELF** — Build Philosophy §9.
          ▶ A scrubber over nothing is not a neutral thing to leave on screen:
          it is a control that answers every gesture with silence, on the one
          surface a producer opens to find out what happened. */}
      {reading === 'asking' ? (
        <p className="wavelyne-region-empty" data-testid="rewind-asking" aria-live="polite">
          {t('history.reading')}
        </p>
      ) : reading === 'noEngine' ? (
        <p className="wavelyne-region-empty" data-testid="rewind-no-engine" role="alert">
          {t('history.noEngine')}
        </p>
      ) : moments.length === 0 ? (
        <p className="wavelyne-region-empty" data-testid="rewind-empty">
          {t('history.nothingYet')}
        </p>
      ) : (
        <>
          {/* ⛔ **A track of operations, clustered by time, coloured by author.**
              § F-10. ⚠ A range input rather than a canvas: it is one dimension,
              it is keyboard-reachable for free, and the strip beneath it is what
              carries the colour. */}
          <input
            type="range"
            className="wavelyne-rewind-slider"
            min={0}
            max={moments.length - 1}
            value={
              at === null
                ? moments.length - 1
                : moments.findIndex((moment) => moment.lamport === at)
            }
            aria-label={t('history.scrub')}
            data-testid="rewind-slider"
            onChange={(event) => {
              const moment = moments[Number(event.target.value)];
              if (moment === undefined) return;
              // ⛔ **Playback stops while scrubbing** — § F-10. A transport
              // rolling through a session being rebuilt behind it would play
              // clips that are about to stop existing.
              void stop();
              scrubTo(moment.lamport);
            }}
            onPointerUp={() => {
              if (at !== null) setChoice('chosen');
            }}
            onKeyUp={() => {
              if (at !== null) setChoice('chosen');
            }}
          />

          <div className="wavelyne-rewind-strip" data-testid="rewind-strip">
            {moments.map((moment) => (
              <span
                key={moment.id}
                className="wavelyne-rewind-moment"
                data-testid={`rewind-moment-${moment.lamport}`}
                data-here={moment.lamport === at ? 'true' : 'false'}
                // ⚠ Coloured by author, from the id itself: two peers get two
                // colours without a table anybody has to keep in step.
                style={{ '--rewind-hue': hueOf(moment.author) } as React.CSSProperties}
                title={moment.kind}
              />
            ))}
          </div>
        </>
      )}
    </div>
  );
}
