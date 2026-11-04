/**
 * The arrangement view — the surface a producer lives in.
 *
 * ```
 * ┌────────────┬──────────────────────────────────────────────┐
 * │  toolbar   │  snap · zoom · tool · length                 │
 * ├────────────┼──────────────────────────────────────────────┤
 * │  (corner)  │  Ruler — bars, markers, loop, end, playhead   │
 * ├────────────┼──────────────────────────────────────────────┤
 * │  Track     │                                              │
 * │  headers   │  Timeline canvas — grid, clips, playhead      │
 * │  (DOM)     │                                              │
 * └────────────┴──────────────────────────────────────────────┘
 * ```
 *
 * ⛔ **The headers scroll with the canvas and the canvas scrolls with the
 * ruler.** One scroll position, held in the store, rather than three elements
 * kept in step by three listeners — which is how a ruler ends up a few pixels
 * out from the clips it is measuring.
 *
 * ⚠ **The empty state is honest.** Outside Tauri there is no project, so it says
 * so rather than drawing an arrangement of nothing.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { SNAP_MODES, type SnapMode } from '../../lib/bars';
import type { PointerDrag } from '../../lib/pointerDrag';
import {
  MAX_PIXELS_PER_TICK,
  MIN_PIXELS_PER_TICK,
  SUBTICKS_PER_TICK,
  addMarker,
  removeMarker,
  dismissArrangementProblem,
  importAudio,
  refreshArrangement,
  setFollowPlayhead,
  setSnap,
  setTempo,
  rerollSeed,
  scrollTracksTo,
  setTimeSignature,
  setTool,
  setTrackParent,
  useFollowPlayhead,
  zoomAt,
  zoomToFit,
} from '../../state/arrangement';
import { playheadNow, watchMeters } from '../../state/meters';
import { TOOLS, useArrangement, useMixer } from '../../state/seam';

import { ConvertBar } from './ConvertBar';
import { DropNotice } from './DropNotice';
import { bounceToAudio } from '../../state/convert';
import { CompanionDone, ExportBar } from './ExportBar';
import { DismissButton } from './StatusBar';
import { IntakeBar } from './IntakeBar';
import { Readout } from './Readout';
import { revealing, rowsIn, rowsOf, totalHeight } from './layout';
import { Ruler } from './Ruler';
import { Scrollbar } from './Scrollbar';
import { reportCursor } from '../../lib/room/cursor';
import { Glyph } from '../glyphs/Glyph';
import { LyricLane } from '../lyrics/LyricLane';
import { PeerCursors } from '../room/PeerCursors';
import { Timeline } from './Timeline';
import { TrackHeader } from './TrackHeader';
import { TrackScrollbar } from './TrackScrollbar';
import { wheelTheArrangement } from './wheel';
import { useWheel } from '../../lib/useWheel';
import { DragOutBar } from './DragOut';
import { loadDragSupport } from '../../state/dragout';
import { followLyricLaneAsks, useLyricLaneAsk } from '../../state/lyricLane';
import { HardButton, HardToggle } from '../hardware/HardButton';

/**
 * ⛔ **The metres a producer can choose from.**
 *
 * ⚠ A short list rather than two free number fields. `check` refuses a
 * denominator that is not a power of two, so a field that let a producer type
 * 4/5 would be a field whose job was to tell them no — and the metres a DAW
 * actually gets asked for fit on one screen. ⚠ A project file may carry
 * anything, so a metre that is not on this list is added to it below rather than
 * silently redrawn as one that is.
 */
const STOCK_METRES = [
  '4/4',
  '3/4',
  '2/4',
  '6/8',
  '9/8',
  '12/8',
  '5/4',
  '7/8',
  '5/8',
  '2/2',
  '3/8',
  '7/4',
];

export function Arrangement() {
  const { t } = useTranslation();
  // ⚠ The element peers' cursors are measured against — see `PeerCursors`.
  const surface = useRef<HTMLDivElement>(null);
  const view = useArrangement((state) => state.view);
  // ⚠ The project's opening metre. `setTimeSignature` writes mark zero, which
  // is what this field edits — a metre change part-way through is a ruler
  // gesture and is not built (see HANDOFF).
  const signature = view?.timeSigMap[0] ?? { tick: 0, numerator: 4, denominator: 4 };
  const METRES = STOCK_METRES.includes(`${signature.numerator}/${signature.denominator}`)
    ? STOCK_METRES
    : [`${signature.numerator}/${signature.denominator}`, ...STOCK_METRES];
  const scrollY = useArrangement((state) => state.scrollY);
  const snap = useArrangement((state) => state.snap);
  const tool = useArrangement((state) => state.tool);
  const zoom = useArrangement((state) => state.pixelsPerTick);
  const problem = useArrangement((state) => state.problem);
  // ⛔⛔ **OWNER-D3 — THE WHOLE SELECTION, NOT A FILTERED ONE.**
  //
  // ▶ This used to reuse `selectedMidiClips`, which answers nothing below TWO
  // clips — a threshold written for B5-8's transform semantics. So selecting a
  // single MIDI clip made the Bounce button **disappear**, and a producer had to
  // select a second one to bounce the first.
  //
  // ⚠ **And it must not filter by `content` here either**: `state.clips` holds
  // only the visible window, so a selection scrolled off screen would silently
  // shrink. ▶ The model already skips clips that hold audio and refuses when
  // none hold notes — it is the only place that can see all of them.
  const bounceSelection = useArrangement((state) => state.selection);
  const bounceable = bounceSelection.length;
  /**
   * ⛔⛔ **IS THE VIEW FOLLOWING RIGHT NOW** — which is not the same question as
   * *did the producer switch following on*.
   *
   * ▶ Found by the adversarial review. Following steps aside whenever the
   * producer moves the view themselves and stays aside until the playhead comes
   * back to them (`keepPlayheadInView`'s re-catch, which replaced a 1 200 ms
   * timer that undid their scroll). ⛔ A toggle that went on reading *pressed*
   * through all of that would be hidden state: the producer sees a lit control
   * and a view that is not following, and has no way to tell that from the
   * feature being broken.
   *
   * ⚠ So the button draws — and toggles — **`following && !suspended`**. That
   * makes one press mean *follow, now* in every state it can be in: pressing it
   * while the view is held switches following on again, which is exactly what
   * `setFollowPlayhead(true)` does to the latch. It is Live's Follow, which
   * unlights when you scroll the arrangement.
   *
   * ⚠ Subscribed here and nowhere else: the canvas's frame loop reads the store
   * with `getState`, so flipping it does not re-render a surface that redraws
   * itself sixty times a second anyway.
   */
  const following = useFollowPlayhead((state) => state.following && !state.suspended);
  // ⚠ The same selection the mixer's strips use. Two selections would be two
  // answers to "which track am I working on".
  const selected = useMixer((state) => state.selected);
  /**
   * Which header is being dragged, and which one it would fold into.
   *
   * ⚠ **State, and it is affordable.** This was a ref while the gesture was an
   * HTML5 drag, because `dragover` fires many times a second over the same id
   * and nothing drew the value. `startPointerDrag` reports a target only when
   * it *changes*, and folding a track into a group is a gesture a producer has
   * to be able to aim.
   */
  const [draggingHeader, setDraggingHeader] = useState<string | null>(null);
  const [overHeader, setOverHeader] = useState<string | null>(null);

  /**
   * ⛔⛔ **WHETHER THE LYRIC LANE IS DRAWN** — TASK-118, FR-025, § F-14.
   *
   * ⛔ **This is the whole reachability of the feature, and it is deliberately
   * NOT a `contentFor('lyrics')` case.** ▶ `regionContent.tsx` records what
   * happened the last time a phase's surface was written as a panel nothing
   * mounted: `contentFor('room')` had no caller and **all of Phase 9 was
   * unreachable** while every gate stayed green. The lane is a row of a
   * component that is already on screen in every session, and
   * `lyricwiring.test.tsx` renders this component and asserts the
   * `lyrics_view` call actually happens.
   *
   * ⚠ Off by default: a producer who is not writing words should not lose a
   * strip of timeline to them, and § F-14's *"never require the second window"*
   * only asks that every mode work on one screen.
   */
  const [showLyrics, setShowLyrics] = useState(false);
  // ⛔ A lesson's making step asks for the lane (TASK-402, `state/lyricLane.ts`): each new ask
  // shows it, and this toggle still hides it again.
  //
  // ⛔ **Only an ask made since this arrangement mounted** — 425.2 (F2R7). ▶ Every ask ever made
  // counted, so the arrangement mounting again (docked back from a window of its own) showed a
  // lane the producer had hidden, from an ask long gone. ⚠ The count as it stood at mount is the
  // last ask seen.
  const laneAsked = useLyricLaneAsk((state) => state.asked);
  const laneSeen = useRef(laneAsked);
  useEffect(() => {
    if (laneAsked === laneSeen.current) return;
    laneSeen.current = laneAsked;
    setShowLyrics(true);
  }, [laneAsked]);
  // ⛔ **And an ask made in another window** — 425.2 (F2R6): the Lessons panel is always in the
  // application window, and this arrangement may be in a window of its own.
  useEffect(() => followLyricLaneAsks(), []);

  useEffect(() => {
    // ⚠ `refreshArrangement` reads the clips too — see its note.
    void refreshArrangement();
  }, []);

  // ⛔ Whether this build can drag a file out at all — Rust's answer, asked
  // before a single drag handle is drawn (TASK-367).
  useEffect(() => {
    void loadDragSupport();
  }, []);

  // ⛔ **The playhead comes from the meter snapshot**, so the poller has to be
  // running for the arrangement even when the mixer panel is hidden. It is
  // reference-counted, so both surfaces asking for it is one loop.
  useEffect(() => watchMeters(), []);

  // ⚠ **Memoised on the tracks, above the early return.** This component is
  // subscribed to `scrollY`, so every wheel notch re-rendered it — and
  // `rowsOf` rebuilt a `Row` per track, two hundred of them at FR-013's size,
  // for a list that had not changed.
  const tracks = view?.tracks;
  const rows = useMemo(() => (tracks === undefined ? [] : rowsOf(tracks)), [tracks]);

  /**
   * ⛔⛔ **THE HEADER COLUMN SCROLLS THE TRACKS, AND IS THEIR VIEWPORT** — M3's
   * closeout (2026-10-31).
   *
   * ▶ Held to its region, the arrangement no longer scrolls natively, and the
   * wheel over the timeline was the only way to a track below the fold. ⚠ The
   * wheel over the headers is the timeline's own (`wheel.ts`) — the same step
   * and the same position — anchored at the timeline's start for a zoom.
   * ⚠ And the column's height, measured, is how tall the tracks' viewport is:
   * the vertical bar's whole question (`TrackScrollbar`).
   */
  const headers = useRef<HTMLDivElement>(null);
  /** ⚠ A pointer is down in the column — its focus is not the keyboard's. */
  const pressed = useRef(false);
  const shown = view !== undefined;
  const [viewport, setViewport] = useState(0);
  useEffect(() => {
    const element = headers.current;
    if (!shown || element === null) return undefined;
    const observer = new ResizeObserver((entries) => {
      setViewport(entries[0]?.contentRect.height ?? element.clientHeight);
    });
    observer.observe(element);
    setViewport(element.clientHeight);
    return () => {
      observer.disconnect();
    };
  }, [shown]);
  useWheel(
    headers,
    (event) => {
      event.preventDefault();
      wheelTheArrangement(event, {
        x: 0,
        height: headers.current?.clientHeight ?? 0,
        rows,
        pixelsPerTick: zoom,
      });
    },
    shown,
  );

  if (view === undefined) {
    return (
      <p className="wavelyne-region-empty" data-testid="arrangement-empty">
        {t('arrangement.noProject')}
      </p>
    );
  }

  const visible = rowsIn(rows, scrollY, 4096);
  /**
   * Where the playhead is, in ticks — where an import or a marker lands.
   *
   * ⛔ **Read, not subscribed.** This is used by two `onClick` handlers and
   * nothing else, and `usePlayhead()` here re-rendered the whole arrangement
   * subtree at frame rate: `rowsOf` rebuilding two hundred `Row` objects twelve
   * thousand times a second, every visible `TrackHeader` re-rendered with fresh
   * closures, and both canvases re-registering their `requestAnimationFrame`
   * loops — for a number nothing was drawing. See `playheadNow`.
   *
   * ⚠ A function rather than a value: it is called when a button is pressed,
   * which is the only moment it is needed and the only moment it is right.
   */
  const atTick = (): number => {
    const now = playheadNow();
    return now === null ? 0 : now.position / SUBTICKS_PER_TICK;
  };
  const selectedIsAudio = view.tracks.find((track) => track.id === selected)?.kind === 'audio';

  /**
   * ⛔ **Folding a track into a group, on pointer events** — see
   * `lib/pointerDrag.ts`. The HTML5 version this replaces never fired inside
   * WebView2, which gives every in-page drag to Tauri's file-drop handler.
   */
  const regroup: PointerDrag = {
    group: 'track-header',
    onStart: setDraggingHeader,
    onOver: setOverHeader,
    onEnd: (dragged, onto) => {
      setDraggingHeader(null);
      setOverHeader(null);
      if (onto === null || dragged === onto) return;
      const target = view.tracks.find((entry) => entry.id === onto);
      // ⛔ Onto a group folds it in; onto anything else takes it out. ⚠ A fold
      // that would make a track its own ancestor is refused by the model with a
      // sentence, not by a silent no-op here.
      void setTrackParent(dragged, target?.kind === 'group' ? onto : null);
    },
  };

  return (
    <div className="wavelyne-arrangement" data-testid="arrangement">
      <div data-fluid-row className="wavelyne-arr-toolbar">
        <label className="wavelyne-arr-field">
          <span className="wavelyne-strip-input-label">{t('arrangement.snap')}</span>
          <select
            value={snap}
            aria-label={t('arrangement.snap')}
            data-hint={t('hints.snap')}
            data-testid="arrangement-snap"
            onChange={(event) => {
              setSnap(event.target.value as SnapMode);
            }}
          >
            {SNAP_MODES.map((mode) => (
              <option key={mode} value={mode}>
                {t(`snap.${mode}`)}
              </option>
            ))}
          </select>
        </label>

        <div className="wavelyne-arr-tools" role="group" aria-label={t('arrangement.tool')}>
          {TOOLS.map((option) => (
            <button
              key={option}
              type="button"
              className="wavelyne-strip-button"
              data-role="tool"
              aria-pressed={tool === option}
              aria-label={t(`tool.${option}`)}
              title={t(`tool.${option}`)}
              data-hint={t('hints.tool')}
              data-testid={`arrangement-tool-${option}`}
              onClick={() => {
                setTool(option);
              }}
            >
              {option === 'pointer' ? '⌖' : option === 'blade' ? '⁄' : '✎'}
            </button>
          ))}
        </div>

        {/* ⛔⛔ **BOUNCE THE SELECTION TO AUDIO** — OWNER-D3, owner 2026-09-16:
            *"a button or something to automatically change all midi clips that
            are selected into audio files all at once and only change them back
            to their original midi clips with 'Undo'"*.

            ⛔ **It REPLACES the notes**, which is what *"change them into"*
            says; the right-click *Convert* keeps the older behaviour of putting
            the audio beside them. ⚠ One operation, so one press of undo brings
            every original back.

            ⚠ **Hidden until something is selected**, rather than shown
            disabled: a button that is always there and never works is one a
            producer stops looking at. The count is on it, so the press is never
            a surprise. */}
        {bounceable > 0 && (
          <HardButton
            data-testid="arrangement-bounce"
            aria-label={t('arrangement.bounce', { count: bounceable })}
            title={t('arrangement.bounceWhy')}
            data-hint={t('hints.bounce')}
            onClick={() => {
              void bounceToAudio(bounceSelection);
            }}
          >
            {t('arrangement.bounce', { count: bounceable })}
          </HardButton>
        )}

        <div className="wavelyne-arr-zoom" role="group" aria-label={t('arrangement.zoom')}>
          {/* ⚠ **`title` as well as `aria-label`**, like every other glyph
              button in this row. Without it the only explanation of a bare `−`
              was the status-bar hint, which a producer has to already be
              hovering the right thing to read — and *"i forgot exactly how to
              zoom out"* is what that costs. */}
          <button
            type="button"
            className="wavelyne-strip-button"
            aria-label={t('arrangement.zoomOut')}
            title={t('arrangement.zoomOut')}
            data-hint={t('hints.zoom')}
            data-testid="arrangement-zoom-out"
            disabled={zoom <= MIN_PIXELS_PER_TICK}
            onClick={() => {
              zoomAt(1 / 1.4, 0);
            }}
          >
            −
          </button>
          <button
            type="button"
            className="wavelyne-strip-button"
            aria-label={t('arrangement.zoomIn')}
            title={t('arrangement.zoomIn')}
            data-hint={t('hints.zoom')}
            data-testid="arrangement-zoom-in"
            disabled={zoom >= MAX_PIXELS_PER_TICK}
            onClick={() => {
              zoomAt(1.4, 0);
            }}
          >
            +
          </button>
          {/* ⛔⛔ **FIT THE WHOLE SONG** — owner's report, 2026-09-05:
              *"i need to be able to zoom out farther to see the entire song if
              it is only 3-5 minutes long, i should not be able to see only a
              small portion of the entire track."*

              ⛔ **The floor was never what stopped them** — the arithmetic is
              in `zoomToFit`'s own note, and 0.0008 already shows 8.7 minutes
              across an 800 px canvas. What stopped them is that reaching it is
              twelve presses of the button to the left and *"i forgot exactly
              how to zoom out"*. ⚠ So this is not a bigger zoom range; it is the
              answer that needs no remembered gesture at all. */}
          <button
            type="button"
            className="wavelyne-strip-button"
            aria-label={t('arrangement.fit')}
            title={t('arrangement.fit')}
            data-hint={t('hints.fit')}
            data-testid="arrangement-fit"
            onClick={zoomToFit}
          >
            ↔
          </button>
        </div>

        {/* ⛔⛔ **FOLLOW THE PLAYHEAD, AND A WAY TO STOP IT** — owner's report,
            2026-09-05: *"there should be a way to enable/disable following the
            playahead as it's going through the arrangement view."*

            ⚠ **A toggle with `aria-pressed`, like the tool buttons**, because
            it is a mode and not an action: the producer has to be able to see
            which way it is set without pressing it to find out. ⛔ The scrolling
            itself is in `keepPlayheadInView`, driven from the canvas's frame
            loop — the only place that has the playhead at frame rate.

            ⛔ **And it reads whether the view is following NOW**, not whether
            the setting was ever switched on — see the note on `following`
            above. A press always means *follow, now*.

            ⛔ **The toggle key, as M, S, R and I are** (owner, 2026-10-06:
            Freally Flipcopy's on/off toggles all across the app) — its LED is
            whether the view is following. */}
        <HardToggle
          on={following}
          label={t('arrangement.follow')}
          title={t('arrangement.follow')}
          data-hint={t('hints.follow')}
          data-testid="arrangement-follow"
          onClick={() => {
            setFollowPlayhead(!following);
          }}
        >
          →
        </HardToggle>

        {/* ⛔ **Tempo and metre live on the timeline, not in a dialog.** § 6:
            everything is in ticks and seconds are derived, so this is the one
            number that decides what a bar is worth. */}
        <label className="wavelyne-arr-field">
          <span className="wavelyne-strip-input-label">{t('arrangement.tempo')}</span>
          {/* ⛔ **It commits when the producer has FINISHED typing**, not on
              every keystroke. Retyping 120 as 128 committed three operations —
              three undo presses to take back — and passed through 12 BPM on the
              way. Clearing the field to retype was impossible: `Number('')` is
              0, the model refused it, the refusal re-rendered, and the
              controlled value snapped back mid-keystroke. Found by the Phase
              Gate review. ⚠ `defaultValue` with a key, so the field is the
              producer's while they are in it and re-seeds when the project's
              tempo changes underneath them. */}
          <input
            key={view.tempoMap[0]?.bpm ?? 120}
            type="number"
            className="wavelyne-arr-number"
            min={5}
            max={999}
            step={0.1}
            defaultValue={Math.round((view.tempoMap[0]?.bpm ?? 120) * 10) / 10}
            aria-label={t('arrangement.tempo')}
            data-hint={t('hints.tempo')}
            data-testid="arrangement-tempo"
            onBlur={(event) => {
              const bpm = Number(event.target.value);
              // ⚠ Refused rather than clamped: the model owns the range, and a
              // clamp here would move a producer's number without saying so.
              // ⚠ An empty field is somebody mid-edit, not a request for 0 BPM.
              if (event.target.value.trim() !== '' && Number.isFinite(bpm)) void setTempo(bpm);
            }}
            onKeyDown={(event) => {
              // ⚠ `Enter` commits without leaving the field, which is what a
              // producer expects from a number they just typed.
              if (event.key === 'Enter') event.currentTarget.blur();
            }}
          />
        </label>

        {/* ⛔ **The metre, beside the tempo, because they answer the same
            question.** `setTimeSignature` has existed since TASK-051, the model
            has carried the map since Phase 3, `bars.ts` reads it and the ruler
            draws it — and **nothing in the interface could change it**. TASK-051
            was ticked for both. */}
        <label className="wavelyne-arr-field">
          <span className="wavelyne-strip-input-label">{t('arrangement.metre')}</span>
          {/* ⚠ A picker, not two number fields. The denominators a DAW
              supports are a short list, and free-typing invites 4/5 — which the
              model refuses, so the producer would be told no by a field that let
              them type it. */}
          <select
            className="wavelyne-arr-select"
            value={`${signature.numerator}/${signature.denominator}`}
            aria-label={t('arrangement.metre')}
            data-hint={t('hints.metre')}
            data-testid="arrangement-metre"
            onChange={(event) => {
              const [top, bottom] = event.target.value.split('/');
              const numerator = Number(top);
              const denominator = Number(bottom);
              if (Number.isFinite(numerator) && Number.isFinite(denominator)) {
                void setTimeSignature(numerator, denominator);
              }
            }}
          >
            {METRES.map((metre) => (
              <option key={metre} value={metre}>
                {metre}
              </option>
            ))}
          </select>
        </label>

        {/* ⛔⛔ **THE RE-ROLL, AND IT IS ON THE TIMELINE FOR A REASON.**

            ▶ `ops::reroll_seed` has existed since Phase 3 and **had no
            caller** — the seventh time this project has shipped a mechanism
            nothing calls. Six devices draw every random decision from the
            project's seed, and with no way to change it each of them had
            exactly one behaviour. ⚠ Every gate that hand-made a `Context` was
            green over it, because a hand-made context can carry any seed it
            likes.

            ⚠ **Beside the tempo, not in a dialog**, for the reason § 6 gives
            about tempo and metre: it is a property of the song a producer
            reaches for while listening, and one undoable step. */}
        <button
          type="button"
          className="wavelyne-strip-button"
          aria-label={t('arrangement.reroll')}
          title={t('arrangement.reroll')}
          data-hint={t('hints.reroll')}
          data-testid="arrangement-reroll"
          onClick={() => {
            void rerollSeed();
          }}
        >
          ⚄
        </button>

        {/*
          ⛔⛔ **A TOGGLE, BECAUSE THERE WAS NO WAY TO TAKE A MARKER OFF.**

          ▶ `removeMarker` existed, worked, and had **zero callers** — this
          project's signature defect, and this one was user-visible: a producer
          could put flags on the timeline and never take one off again. Found by
          the whole-tree sweep at TASK-139.

          ⛔ **Decided at PRESS time, not in render, and that is not a shortcut.**
          Knowing whether a marker is under the playhead needs the playhead, and
          subscribing to it here is a measured regression this file already
          records: `usePlayhead()` re-rendered the whole subtree at frame rate —
          two hundred `Row` objects rebuilt twelve thousand times a second for a
          number nothing was drawing. See `atTick`.

          ⚠ **So the LABEL says both things rather than guessing one.** A control
          whose meaning you have to discover by pressing it is worse than two
          controls, and this is the honest way to have one.

          ⚠ **`Math.round`, the same rounding `addMarker` uses** to decide what it
          replaces — so pressing twice at one playhead adds and then removes the
          same marker, rather than leaving one a rounding error away.
        */}
        <button
          type="button"
          className="wavelyne-strip-button"
          aria-label={t('arrangement.markerToggle')}
          title={t('arrangement.markerToggle')}
          data-hint={t('hints.marker')}
          data-testid="arrangement-add-marker"
          onClick={() => {
            const tick = Math.round(atTick());
            const here = view.markers.find((marker) => marker.tick === tick);
            if (here === undefined) {
              // ⛔ **The highest number in use plus one, not the count.**
              //
              // ▶ Found by `/code-review`, and it is the REMOVE half that
              // exposed it: add Marker 1 and Marker 2, take Marker 1 off, add
              // another — the count is 1, so the new one was called "Marker 2"
              // as well, and the timeline carried two markers with one name.
              //
              // ⚠ Reads the trailing number out of whatever the marker is
              // called, so a marker a producer renamed by hand does not reset
              // the sequence.
              const highest = view.markers.reduce((top, marker) => {
                const found = /(\d+)\s*$/u.exec(marker.name);
                return Math.max(top, found === null ? 0 : Number(found[1]));
              }, 0);
              void addMarker(tick, t('arrangement.markerName', { number: highest + 1 }));
            } else {
              void removeMarker(here.tick);
            }
          }}
        >
          ⚑
        </button>

        {/* ⛔ **The import that needs no drag.** A file dropped on the canvas
            lands through TASK-049's drop target (see `Timeline`), and the File
            Explorer auditions a file rather than placing it — so this picker is
            the one way in with nothing to drag from. A picker's result is
            trustworthy for exactly the reason a drop's is: a page can hand a
            command any string, but it cannot pick a file for somebody. */}
        <button
          type="button"
          className="wavelyne-strip-button"
          aria-label={t('arrangement.importAudio')}
          title={t('arrangement.importAudio')}
          data-hint={t('hints.import')}
          disabled={!selectedIsAudio}
          data-testid="arrangement-import"
          onClick={() => {
            if (selected !== null) void importAudio(selected, atTick());
          }}
        >
          ⇱
        </button>

        {/* ⛔⛔ **AND THE WAY OUT** — TASK-367. MIDI or audio, and a handle for
            the whole arrangement; every header carries its own track's. It
            draws nothing where this build has no drag source. */}
        <DragOutBar tracks={view.tracks} />

        {/* ⛔⛔ **THE LYRIC LANE'S ONE AFFORDANCE** — TASK-118, § F-14.

            ⚠ **A toggle with `aria-pressed`, like Follow**, because it is a mode
            and not an action: a producer has to be able to see whether the lane
            is on without pressing it to find out.

            ⛔ **`title` AND `aria-label` AND `data-hint`, like every other
            button in this strip** — the file's own convention, because a bare
            glyph with only an aria-label costs a sighted producer the feature.

            ⚠ The `lyrics` glyph is one of TASK-017A's twelve and has been drawn
            by NOTHING since it was made — silhouette-gated against every other
            glyph at 16 px and never once rendered. This is its first caller.

            ⚠ The toggle key, like Follow: the glyph is its legend and the LED
            says whether the lane is on. */}
        <HardToggle
          on={showLyrics}
          label={t('lyrics.show')}
          title={t('lyrics.show')}
          data-hint={t('hints.lyrics')}
          data-testid="arrangement-lyrics"
          onClick={() => {
            setShowLyrics(!showLyrics);
          }}
        >
          <Glyph name="lyrics" size={14} />
        </HardToggle>

        {/* ⛔ **Where the playhead is, where the track ends, and the ceiling.**
            TASK-045A wants the limit said out loud rather than discovered at a
            refused drop; the owner wanted the other two beside it. It runs its
            own frame loop — see `Readout`. */}
        <Readout view={view} />

        <span className="wavelyne-region-fill" aria-hidden="true" />
      </div>

      {/* ⛔ **What a clip conversion is doing, and what it found** — TASK-099A.
          It draws nothing when none is running and none has finished. */}
      <ConvertBar />

      {/* ⛔ **A file coming in as its parts, and what it found** — TASK-362. */}
      <IntakeBar />

      {/* ⛔ **What a dropped song made, and any part that lost its sound** —
          TASK-361C. It draws nothing for a drop of one loop. */}
      <DropNotice />

      {/* ⛔⛔ **How far through a companion export is** — TASK-097A. It draws
          nothing when none is running, and it is here beside the conversion bar
          because both are long jobs a producer starts from a menu and then
          waits on. */}
      <ExportBar />

      {/* ⛔ **And what a finished one kept back or wrote anyway** — 425.2 (CR10):
          a classic's parts kept in Wavelyne, muted parts written all the same. */}
      <CompanionDone />

      {problem !== undefined && (
        <p className="wavelyne-arr-problem" role="status" data-testid="arrangement-problem">
          {problem}
          <DismissButton onClick={dismissArrangementProblem} />
        </p>
      )}

      {/* ⚠ **The row count is on the element, not in the component.** With the
          lane hidden the grid is the three rows it has always been; with it
          shown a fourth `--lyric-lane-height` row opens under the ruler. Doing
          it by a CSS attribute rather than by an inline style keeps every
          measurement in `tokens.css`, which `tokens.defined.test.ts` checks. */}
      <div className="wavelyne-arr-grid" data-lyrics={showLyrics}>
        <div className="wavelyne-arr-corner" aria-hidden="true" />
        <Ruler />

        {/* ⛔⛔ **THE PRODUCTION CALL SITE OF THE LYRIC LANE** — TASK-118.

            ⚠ **Its own grid row, sized `auto`**, so the lane takes what it needs
            and the timeline keeps the `minmax(0, 1fr)` it had. ⛔ The row is
            inserted between the ruler and the headers rather than anywhere
            below, because `layout.ts`'s `rowAt`, `hitTest` and `dropAt` all
            convert a pointer's y into a track row measured from the top of the
            **canvas** — a row added inside that region would make clips draw one
            place and get grabbed from another, which is the exact failure that
            file's header names. */}
        {showLyrics && (
          <>
            <div className="wavelyne-arr-corner" aria-hidden="true" />
            <LyricLane />
          </>
        )}

        {/* ⛔ **A header control reached from the keyboard brings its track
            into view** — through `scrollY`, so the canvas moves with it. The
            column is `overflow: clip`, so the browser cannot scroll it on its
            own and leave the headers beside the wrong clips.
            ⚠ **Told by the press, never `:focus-visible`** (the fleet's
            rule): a pointer's press focuses what it landed on, already on
            screen, and moving that row would take the button away before the
            release — and the click with it. */}
        <div
          ref={headers}
          className="wavelyne-arr-headers"
          data-testid="arrangement-headers"
          onPointerDownCapture={() => {
            pressed.current = true;
          }}
          onPointerUpCapture={() => {
            pressed.current = false;
          }}
          // ⚠ And a release outside the column cannot leave it pressed: a key
          // in it, or focus leaving it, is the keyboard's turn again.
          onKeyDownCapture={() => {
            pressed.current = false;
          }}
          onBlur={(event) => {
            if (!event.currentTarget.contains(event.relatedTarget)) pressed.current = false;
          }}
          onFocus={(event) => {
            if (pressed.current) return;
            const at = (event.target as HTMLElement).closest<HTMLElement>('[data-row]');
            const row = rows[Number(at?.dataset.row)];
            const height = event.currentTarget.clientHeight;
            if (row === undefined || height <= 0) return;
            const to = revealing(row, scrollY, height);
            if (to !== scrollY) scrollTracksTo(to, Math.max(0, totalHeight(rows) - height));
          }}
        >
          {/* ⚠ Virtualised: only the rows on screen exist as elements, and they
              are offset by the scroll rather than scrolled natively — one
              scroll position for the whole surface. */}
          <div
            className="wavelyne-arr-headers-inner"
            style={{ height: `${totalHeight(rows)}px`, transform: `translateY(${-scrollY}px)` }}
          >
            {visible.map((row) => (
              <div
                key={row.track.id}
                data-row={row.index}
                style={{ position: 'absolute', top: `${row.top}px`, insetInline: 0 }}
              >
                <TrackHeader
                  track={row.track}
                  regroup={regroup}
                  dragging={row.track.id === draggingHeader}
                  dropTarget={row.track.id === overHeader}
                />
              </div>
            ))}
          </div>
        </div>

        {/* ⛔⛔ **THE TIMELINE, AND EVERYBODY ELSE'S POINTER OVER IT** — TASK-105.

            ⚠ **The wrapper exists only so the cursors have something to be
            positioned against.** `PeerCursors` turns the fractions a peer sent
            into pixels of *this* element, which is the one measurement that
            makes a shared position mean the same thing on two different
            screens.

            ⛔ **`onPointerMove` is on the wrapper and not on the canvas**, so it
            keeps working over the clips and the playhead as well — a cursor
            that vanished whenever it crossed a clip would be worse than none.
            ⚠ `reportCursor` throttles and does nothing at all when nobody is in
            the room; see `CURSOR_INTERVAL_MS`. */}
        <div
          ref={surface}
          className="wavelyne-arr-surface"
          onPointerMove={(event) => {
            reportCursor(surface.current, event.clientX, event.clientY);
          }}
        >
          <Timeline />
          <PeerCursors over={surface} />
        </div>

        {/* ⛔ **A real horizontal scrollbar** — owner's requirement:
            *"i need to be able to see the entire workspace if i want to, not
            just with zoom."* ⚠ In the timeline's own grid column, so its
            width is the timeline's width and the thumb cannot be measured
            against anything else. */}
        <div className="wavelyne-arr-corner" aria-hidden="true" />
        <Scrollbar />

        {/* ⛔ **The tracks' own bar**, beside them in a third column that is
            only as wide as the bar — nothing at all while every track fits. */}
        <TrackScrollbar total={totalHeight(rows)} viewport={viewport} />
      </div>
    </div>
  );
}
