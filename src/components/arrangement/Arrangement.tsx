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

import type { PointerDrag } from '../../lib/pointerDrag';
import {
  SUBTICKS_PER_TICK,
  addMarker,
  removeMarker,
  dismissArrangementProblem,
  importAudio,
  nextNumber,
  refreshArrangement,
  scrollTracksTo,
  setTrackParent,
} from '../../state/arrangement';
import { playheadNow, watchMeters } from '../../state/meters';
import { useLaunch } from '../../state/launch';
import { usePicker } from '../../state/picker';
import { Launcher } from '../launch/Launcher';
import { useArrangement, useMixer } from '../../state/seam';

import { ArrangementToolbar } from './ArrangementToolbar';
import { ClipPicker } from './ClipPicker';
import { ConvertBar } from './ConvertBar';
import { DropNotice } from './DropNotice';
import { CompanionDone, ExportBar } from './ExportBar';
import { DismissButton } from './StatusBar';
import { IntakeBar } from './IntakeBar';
import { revealing, rowsIn, rowsOf, totalHeight } from './layout';
import { Ruler } from './Ruler';
import { Scrollbar } from './Scrollbar';
import { SelectionSaid } from './SelectionSaid';
import { reportCursor } from '../../lib/room/cursor';
import { LyricLane } from '../lyrics/LyricLane';
import { PeerCursors } from '../room/PeerCursors';
import { Timeline } from './Timeline';
import { TrackHeader } from './TrackHeader';
import { TrackScrollbar } from './TrackScrollbar';
import { wheelTheArrangement } from './wheel';
import { useWheel } from '../../lib/useWheel';
import { loadDragSupport } from '../../state/dragout';
import { followLyricLaneAsks, useLyricLaneAsk } from '../../state/lyricLane';

export function Arrangement() {
  const { t } = useTranslation();
  // ⚠ The element peers' cursors are measured against — see `PeerCursors`.
  const surface = useRef<HTMLDivElement>(null);
  const view = useArrangement((state) => state.view);
  const scrollY = useArrangement((state) => state.scrollY);
  const zoom = useArrangement((state) => state.pixelsPerTick);
  const problem = useArrangement((state) => state.problem);
  // ⛔ OWNER-D3's whole selection and the follow toggle's *following now* are
  // the toolbar's own reads since TASK-437I — see `ArrangementToolbar`.
  // ⚠ The same selection the mixer's strips use. Two selections would be two
  // answers to "which track am I working on".
  const selected = useMixer((state) => state.selected);
  const pickerShown = usePicker((state) => state.shown);
  const launcherShown = useLaunch((state) => state.shown);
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
    // ⛔ The arrangement's own keys — FL Studio's tool letters, copy and paste — answer while the
    // focus is in here (`lib/shortcuts.ts`'s `arrangement` scope, TASK-437S).
    <div
      className="wavelyne-arrangement"
      data-testid="arrangement"
      data-shortcut-scope="arrangement"
    >
      {/* ⛔⛔ **THE TOOLBAR, IN THE LAYOUT PASS'S STYLE** — TASK-437I. Every
          control it had keeps its function, name and test id; see
          `ArrangementToolbar`. */}
      <ArrangementToolbar
        view={view}
        atTick={atTick}
        showLyrics={showLyrics}
        onLyrics={setShowLyrics}
        canImport={selectedIsAudio}
        onImport={() => {
          if (selected !== null) void importAudio(selected, atTick());
        }}
        onMarker={() => {
          // ⛔ A toggle, because `removeMarker` once had no caller: a marker
          // at the playhead comes off, else one goes on — decided at the PRESS.
          // ⚠ `Math.round`, the rounding `addMarker` replaces by, so two
          // presses at one playhead add and then take off the same marker.
          const tick = Math.round(atTick());
          const here = view.markers.find((marker) => marker.tick === tick);
          if (here !== undefined) {
            void removeMarker(here.tick);
            return;
          }
          // ⛔ The highest number in use plus one, not the count — a marker
          // taken off must not make the next one's name a duplicate.
          const number = nextNumber(view.markers.map((marker) => marker.name));
          void addMarker(tick, t('arrangement.markerName', { number }));
        }}
      />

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

      {/* ⛔⛔ **THE CLIP LAUNCHER, ABOVE THE TIMELINE** — TASK-437S. The
          toolbar's toggle shows it. */}
      {launcherShown && <Launcher atTick={atTick} />}

      {/* ⚠ **The row count is on the element, not in the component.** With the
          lane hidden the grid is the three rows it has always been; with it
          shown a fourth `--lyric-lane-height` row opens under the ruler. Doing
          it by a CSS attribute rather than by an inline style keeps every
          measurement in `tokens.css`, which `tokens.defined.test.ts` checks. */}
      {/* ⛔⛔ **THE PICKER, BESIDE THE TRACKS** — TASK-437O. What can be
          painted, the current one lit; the toolbar's toggle hides it. */}
      <div className="wavelyne-arr-body">
        {pickerShown && <ClipPicker />}
        <div className="wavelyne-arr-grid" data-lyrics={showLyrics}>
          {/* ⛔⛔ **THE ZOOM BAR, ABOVE THE TIMELINE** — TASK-437P (owner,
            2026-11-04). It was the scrollbar under the tracks (*"i need to be
            able to see the entire workspace if i want to, not just with
            zoom"*); it moved up and its thumb's ends zoom. ⚠ Still in the
            timeline's own column, so its width is the timeline's width. */}
          <div className="wavelyne-arr-corner" aria-hidden="true" />
          <Scrollbar />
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
            {/* ⛔ TASK-1343: what is selected, said to a screen reader as it changes. */}
            <SelectionSaid />
            <PeerCursors over={surface} />
          </div>

          {/* ⛔ **The tracks' own bar**, beside them in a third column that is
            only as wide as the bar — nothing at all while every track fits. */}
          <TrackScrollbar total={totalHeight(rows)} viewport={viewport} />
        </div>
      </div>
    </div>
  );
}
