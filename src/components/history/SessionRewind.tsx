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
 *
 * ⛔⛔ **LAID OUT IN THE PASS'S STYLE** — TASK-437I (the owner, 2026-11-04: *"the
 * whole layout of all panels could be "WAAAAYYYY better"*): the strip opens from
 * an icon toggle (its LED lit while open) beside its engraved name; once the
 * handle is released, *Undo to here* and *Branch from here* are icons and
 * **Return to now** is the strip's ONE rendered key, at the end of its head —
 * the safe way out reads last.
 */

import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ArrangementView } from '../../bindings/ArrangementView';
import type { Moment } from '../../bindings/Moment';
import type { SeamState } from '../../bindings/SeamState';
import { callBackend, callBackendResult } from '../../lib/backend';
import {
  forgetLoadedContent,
  projectChanged,
  refreshArrangement,
  useArrangement,
} from '../../state/arrangement';
import { undoTo, useProject } from '../../state/project';
import { stop } from '../../state/transport';
import { HardButton } from '../hardware/HardButton';
import { Range } from '../hardware/Range';
import { IconButton, IconToggle } from '../kit/IconButton';
import { hueOf } from './hueOf';

/**
 * ⚠ **Template scaffolding is nobody's.** A new project's tracks are committed
 * as the nil author (`AuthorId::nil`), and colouring them by that id drew them
 * as a person's work — item 20 of the RC review. They are drawn uncoloured.
 */
const NOBODY = '00000000-0000-0000-0000-000000000000';

/** What a release is waiting for a producer to choose. */
type Choice = 'none' | 'chosen';

/**
 * ⛔ **The live arrangement, held while the strip shows the past.** `null` when
 * nothing is being scrubbed. ⚠ Boxed, because the live view itself may be
 * `undefined` (no project yet) and that is still a view to put back.
 */
type Held = { current: { view: ArrangementView | undefined } | null };

/**
 * ⛔⛔ **CRB1 — PUTS THE LIVE ARRANGEMENT BACK, AND DOES NOT ASK `absorb` TO.**
 *
 * ▶ A scrub writes the replay straight into the store. *Return to now* used to
 * re-read the live session and hand it to `absorb` — whose serial guard drops
 * any answer not newer than the last one taken, and ⛔ **a scrub is not an
 * edit**, so the live answer carried the very serial the window already held and
 * was thrown away. The producer "returned" and went on looking at the past.
 * ⚠ The re-read still happens after this — it is what brings in anything newer.
 */
function putBack(held: Held): void {
  const saved = held.current;
  if (saved === null) return;
  held.current = null;
  useArrangement.setState({ view: saved.view });
}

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
  /** ⛔ Why the last action did not happen, said rather than swallowed. */
  const [problem, setProblem] = useState<string | null>(null);

  // ⛔⛔ **SB3 — RE-READ WHEN THE LOG MOVES, NOT WHEN THE VIEW DOES.** ▶ This
  // depended on the arrangement view, and a scrub REPLACES the view: every step
  // of a drag re-read the whole log, flipped the strip back to *"Reading…"* and
  // unmounted the range input under the producer's pointer. ⚠ `summary` is
  // replaced by `absorb` and by nothing a scrub does, so an edit made since the
  // strip opened — this producer's or a peer's — still appears without a
  // second gesture.
  const summary = useProject((state) => state.summary);

  useEffect(() => {
    let alive = true;
    if (!open) return;
    // ⚠ **No `setReading('asking')` here.** A refresh keeps the moments already
    // drawn until the new ones land; only opening the strip starts from
    // *"Reading…"* — see the toggle.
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
  }, [open, summary]);

  /** ⛔ The live arrangement while a scrub is showing the past — see [[putBack]]. */
  const live = useRef<Held['current']>(null);
  /** The replay this strip last put on screen, so its own write is not "live". */
  const shown = useRef<ArrangementView | undefined>(undefined);

  useEffect(() => {
    const held: Held = live;
    // ⚠ **A live edit that lands DURING a scrub** — a peer's, absorbed — is the
    // arrangement *now*, so it replaces what will be put back. Anything else
    // writing the view while the handle is in the past is the scrub itself.
    const unsubscribe = useArrangement.subscribe((state, before) => {
      if (held.current === null || state.view === before.view || state.view === shown.current) {
        return;
      }
      held.current = { view: state.view };
    });
    return () => {
      unsubscribe();
      // ⛔ **And the strip going away mid-scrub puts it back too** — a region
      // closed with the handle in the past must not leave the past on screen.
      putBack(held);
    };
  }, []);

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
    setProblem(null);
    // ⛔ CRB1: the live view is saved BEFORE the first replay lands on it.
    live.current ??= { view: useArrangement.getState().view };
    const mine = ++ticket.current;
    void callBackend<ArrangementView>('session_rewind', { lamport }).then((rebuilt) => {
      // ⛔ A newer scrub has been asked for, so this answer is about a moment
      // the handle has already left.
      if (mine !== ticket.current) return;
      if (rebuilt === undefined) return;
      shown.current = rebuilt;
      useArrangement.setState({ view: rebuilt });
    });
  };

  const returnToNow = (): void => {
    setAt(null);
    setChoice('none');
    setProblem(null);
    // ⛔ **And it takes a ticket too.** *Return to now* is losable the same
    // way: a scrub still in flight would land after it and put the producer
    // back in the past they just left. ⚠ Claiming the ticket without using it
    // is what invalidates every outstanding scrub.
    ticket.current += 1;
    shown.current = undefined;
    // ⛔ CRB1: put the live view back ourselves — `absorb` drops the re-read.
    putBack(live);
    void refreshArrangement();
  };

  /**
   * ⛔ **The way in and out, an icon toggle** (TASK-437I): lit while the strip is
   * open. ⚠ Its engraved name beside it is drawn, not said — the toggle carries
   * the name, so a screen reader hears it once.
   */
  const toggle = (
    <>
      <IconToggle
        glyph="rewind"
        size="sm"
        label={t('history.sessionRewind')}
        on={open}
        testId="rewind-toggle"
        onChange={(opening) => {
          if (opening) {
            // ⚠ Opening is the one place the strip starts from *"Reading…"*; a
            // refresh while open keeps what is drawn (SB3).
            setReading('asking');
            setOpen(true);
          } else {
            returnToNow();
            setOpen(false);
          }
        }}
      />
      <span className="wavelyne-kit-eng" aria-hidden="true">
        {t('history.sessionRewind')}
      </span>
    </>
  );

  if (!open) {
    return (
      <div className="wavelyne-rewind" data-testid="session-rewind">
        <div data-fluid-row className="wavelyne-rewind-head">
          {toggle}
        </div>
      </div>
    );
  }

  return (
    <div className="wavelyne-rewind" data-testid="session-rewind">
      <div data-fluid-row className="wavelyne-rewind-head">
        {toggle}

        <span className="wavelyne-rewind-count" data-testid="rewind-count">
          {/* ⛔ The count is only the truth once the read has settled. */}
          {reading === 'settled'
            ? t('history.moments', { count: moments.length })
            : t('history.reading')}
        </span>

        <span className="wavelyne-region-fill" aria-hidden="true" />

        {/* ⛔ **The three actions § F-10 names**, and none of them happens on
            release. A scrub that quietly rewound a session would be the most
            frightening gesture in the product. ⚠ TASK-437I: Undo and Branch are
            icons; *Return to now*, the safe way out, is the ONE rendered key and
            reads last. */}
        {choice === 'chosen' && at !== null && (
          <>
            {/* ⛔⛔ **CRB10 — UNDO TO HERE, FOR REAL.** ▶ This ran ONE ordinary
                undo whichever moment the handle was on, and was then disabled.
                ⚠ `project_undo_to` undoes this producer's operations newer than
                the moment, each an ordinary undo on the redo stack — § F-10's
                *"a normal undo, redoable"* — and a peer's work in between stays,
                because undo never reaches into somebody else's edits. */}
            <IconButton
              glyph="undo"
              size="sm"
              label={t('history.undoToHere')}
              testId="rewind-undo"
              onClick={() => {
                const target = at;
                // ⚠ Back to now FIRST, then the undo's answer: the other order
                // puts the pre-undo view back over it — see Branch below.
                returnToNow();
                void undoTo(target).then((refused) => {
                  // ⛔ A refusal is said, never swallowed. `undefined` is no
                  // engine: nothing left the page.
                  if (refused === null) return;
                  setProblem(refused ?? t('history.noEngine'));
                });
              }}
            />

            <IconButton
              glyph="branch"
              size="sm"
              label={t('history.branchFromHere')}
              testId="rewind-branch"
              onClick={() => {
                setProblem(null);
                void callBackendResult<SeamState>('session_branch', {
                  name: t('history.branchName', { lamport: at }),
                  lamport: at,
                }).then(({ value, error }) => {
                  // ⛔ CRB10: **a refused branch is said, and the handle stays
                  // put.** It used to return to now either way, so a refusal
                  // looked exactly like success. ⚠ `undefined` with no error
                  // is no engine — nothing was branched then either.
                  if (error !== undefined || value === undefined) {
                    setProblem(
                      t('history.branchFailed', { reason: error ?? t('history.noEngine') }),
                    );
                    return;
                  }
                  // ⚠ Back to now FIRST, then the branch's answer: the other
                  // order would put the pre-branch view back over it.
                  returnToNow();
                  // ⛔ A branch is a whole other project, so its clips are
                  // fetched and whatever is open follows (`/code-review`,
                  // 2026-10-28). ⚠ The answer lands before the first await.
                  //
                  // ⛔ **And what was fetched for the project it left is
                  // forgotten first**, as an open does. Its patterns keep their
                  // source ids, so the outline cached under one held the notes
                  // written after the moment, and the branch drew them.
                  forgetLoadedContent();
                  void projectChanged(value);
                });
              }}
            />

            <HardButton primary data-testid="rewind-return" onClick={returnToNow}>
              {t('history.returnToNow')}
            </HardButton>
          </>
        )}
      </div>

      {problem !== null && (
        <p className="wavelyne-region-empty" role="alert" data-testid="rewind-problem">
          {problem}
        </p>
      )}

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
          <Range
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
                // ⚠ Template scaffolding is nobody's, so it gets no person's hue.
                data-nobody={moment.author === NOBODY ? 'true' : undefined}
                style={
                  moment.author === NOBODY
                    ? undefined
                    : ({ '--rewind-hue': hueOf(moment.author) } as React.CSSProperties)
                }
                // ⚠ What it was, through the window's one tooltip layer (TASK-437I).
                data-tip={moment.kind}
              />
            ))}
          </div>
        </>
      )}
    </div>
  );
}
