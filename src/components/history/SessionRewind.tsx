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

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ArrangementView } from '../../bindings/ArrangementView';
import type { Moment } from '../../bindings/Moment';
import { callBackend, callBackendResult } from '../../lib/backend';
import { refreshArrangement, useArrangement } from '../../state/arrangement';
import { absorb } from '../../state/seam';
import { undo } from '../../state/project';
import { stop } from '../../state/transport';

/** What a release is waiting for a producer to choose. */
type Choice = 'none' | 'chosen';

export function SessionRewind() {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [moments, setMoments] = useState<Moment[]>([]);
  const [at, setAt] = useState<number | null>(null);
  const [choice, setChoice] = useState<Choice>('none');

  // ⚠ Re-read when the arrangement changes, so an edit made since the strip
  // was opened appears in it without a second gesture.
  const view = useArrangement((state) => state.view);

  useEffect(() => {
    let alive = true;
    if (!open) return;
    void callBackend<Moment[]>('session_moments', {}).then((found) => {
      if (alive) setMoments(found ?? []);
    });
    return () => {
      alive = false;
    };
  }, [open, view]);

  /** ⛔ Rebuilds the arrangement behind the handle. A VIEW, not an edit. */
  const scrubTo = (lamport: number): void => {
    setAt(lamport);
    void callBackend<ArrangementView>('session_rewind', { lamport }).then((rebuilt) => {
      if (rebuilt !== undefined) useArrangement.setState({ view: rebuilt });
    });
  };

  const returnToNow = (): void => {
    setAt(null);
    setChoice('none');
    void refreshArrangement();
  };

  if (!open) {
    return (
      <div className="ronin-rewind" data-testid="session-rewind">
        <button
          type="button"
          className="ronin-roll-button"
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
    <div className="ronin-rewind" data-testid="session-rewind">
      <div data-fluid-row className="ronin-rewind-head">
        <button
          type="button"
          className="ronin-roll-button"
          aria-expanded
          data-testid="rewind-toggle"
          onClick={() => {
            returnToNow();
            setOpen(false);
          }}
        >
          {t('history.sessionRewind')}
        </button>

        <span className="ronin-rewind-count" data-testid="rewind-count">
          {t('history.moments', { count: moments.length })}
        </span>

        {/* ⛔ **The three actions § F-10 names**, and none of them happens on
            release. A scrub that quietly rewound a session would be the most
            frightening gesture in the product. */}
        {choice === 'chosen' && at !== null && (
          <>
            <button
              type="button"
              className="ronin-roll-button"
              data-testid="rewind-return"
              onClick={returnToNow}
            >
              {t('history.returnToNow')}
            </button>

            <button
              type="button"
              className="ronin-roll-button"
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
              className="ronin-roll-button"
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

        <span className="ronin-region-fill" aria-hidden="true" />
      </div>

      {/* ⛔ **A track of operations, clustered by time, coloured by author.**
          § F-10. ⚠ A range input rather than a canvas: it is one dimension, it
          is keyboard-reachable for free, and the strip beneath it is what
          carries the colour. */}
      <input
        type="range"
        className="ronin-rewind-slider"
        min={0}
        max={Math.max(0, moments.length - 1)}
        value={
          at === null
            ? Math.max(0, moments.length - 1)
            : moments.findIndex((moment) => moment.lamport === at)
        }
        aria-label={t('history.scrub')}
        data-testid="rewind-slider"
        onChange={(event) => {
          const moment = moments[Number(event.target.value)];
          if (moment === undefined) return;
          // ⛔ **Playback stops while scrubbing** — § F-10. A transport rolling
          // through a session being rebuilt behind it would play clips that are
          // about to stop existing.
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

      <div className="ronin-rewind-strip" data-testid="rewind-strip">
        {moments.map((moment) => (
          <span
            key={moment.id}
            className="ronin-rewind-moment"
            data-testid={`rewind-moment-${moment.lamport}`}
            data-here={moment.lamport === at ? 'true' : 'false'}
            // ⚠ Coloured by author, from the id itself: two peers get two
            // colours without a table anybody has to keep in step.
            style={{ '--rewind-hue': hueOf(moment.author) } as React.CSSProperties}
            title={moment.kind}
          />
        ))}
      </div>
    </div>
  );
}

/**
 * A stable hue for one author.
 *
 * ⚠ **From the id**, so the same person is the same colour in every session and
 * on every machine — with no table to keep in step and no round trip to ask.
 */
export function hueOf(author: string): string {
  let hash = 0;
  for (const character of author) {
    hash = (hash * 31 + character.charCodeAt(0)) % 360;
  }
  return `${hash}`;
}
