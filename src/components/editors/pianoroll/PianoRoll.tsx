/**
 * ⛔ **The piano roll** — TASK-055, FR-021.
 *
 * ⛔ **Its gestures are TASK-054's, not a second set.** The marquee, `Shift`+
 * click, edge-drag and copy-drag mean the same thing over a note grid as over a
 * timeline, and the roadmap is explicit that a second implementation of any of
 * them is a defect. This file hit-tests its own content and converts its own
 * units; what a press MEANS comes from `editors/gestures`.
 *
 * ⛔ **One canvas.** 128 rows times a screenful of notes is more DOM nodes than
 * a browser lays out in a frame, and a roll that stutters while you are writing
 * a part is a roll you stop writing parts in.
 *
 * ⚠ **Everything it edits is in ticks from the start of the SOURCE.** A pattern
 * placed thirty-two times is one source — see `wavelyne_app::editor`.
 */

import { useCallback, useEffect, useMemo, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import { prepareCanvas } from '../../arrangement/draw';
import { PIXELS_PER_LINE } from '../../arrangement/wheel';
import {
  afterClick,
  afterMarquee,
  marqueeRect,
  NO_MODIFIERS,
  PointerGesture,
  targetsOf,
  type Motion,
} from '../gestures';
import {
  NEW_NOTE,
  copyNotes,
  drawNotes,
  drawnLength,
  editNotes,
  gridSnap,
  muteChance,
  scrollRollBy,
  scrollRollTicksBy,
  selectNotes,
  selectPitch,
  setRollSurface,
  gridStep,
  snapCell,
  snapTick,
  stampedOn,
  toggleMute,
  useEditor,
  zoomRows,
  // ⛔ TASK-437T
  landOnMagnet,
  rollFollow,
  openProperties,
  withGroups,
  zoomTicks,
  type Drawn,
} from '../../../state/editor';

import { usePaintGate, useFrameLoop } from '../../../lib/paintGate';
import { useWheel } from '../../../lib/useWheel';
import { silence, sound } from '../../../state/audition';
import { playheadNow } from '../../../state/meters';

import type { EditorNote } from '../../../bindings/EditorNote';
import { THRESHOLD_PX } from '../gestures/pointer';

import {
  paintRoll,
  readRollGrid,
  readRollPalette,
  rollPlayhead,
  type RollGrid,
  type RollPalette,
} from './draw';
import { SUBTICKS_PER_TICK, useArrangement, useFollowPlayhead } from '../../../state/arrangement';
import { pressOf } from './press';
import { clearRollPreview, previewNotes, setRollPreview, type RollPreview } from './preview';
import { NotesSaid } from './NotesSaid';
import {
  GUTTER_WIDTH,
  hitTest,
  notesInBox,
  rollHeight,
  rowOf,
  rowsOf,
  xToTick,
  yToPitch,
  type RollLayout,
} from './layout';

/** A point in the surface's pixels, the gutter taken off. */
type Point = { x: number; y: number };

/** ⛔ TASK-437E: a press the roll runs itself rather than through `PointerGesture`. */
type Held =
  | { kind: 'draw'; from: Point; to: Point; dragging: boolean }
  | {
      kind: 'sweep';
      from: Point;
      last: Point;
      swept: Set<string>;
      dragging: boolean;
      /** The Erase tool's left press: released unmoved, it is a click (it draws). */
      clickDraws?: boolean;
      /** ⛔ TASK-437R: the Mute tool's sweep mutes what it crosses rather than erasing it. */
      mutes?: boolean;
    }
  | { kind: 'box-click'; from: Point }
  /** ⛔ TASK-437R: a paint stroke — a note in every snap step crossed, by where it starts. */
  | { kind: 'paint'; from: Point; last: Point; cells: Map<string, Drawn>; dragging: boolean }
  /** ⛔ TASK-437R: a slice — the line drawn, cut where it crosses notes. */
  | { kind: 'slice'; from: Point; to: Point; dragging: boolean };

/** ⛔ What a grab drag would do — the preview's and the commit's one answer. */
type Plan =
  | {
      kind: 'lengths';
      lengths: { note: string; startTick?: number; lengthTicks: number }[];
    }
  | {
      kind: 'move' | 'copy';
      deltaTicks: number;
      rowsMoved: number;
      landedPitch: (pitch: number) => number;
      moves: { note: string; startTick: number; pitch: number }[];
    };

/**
 * ⛔ **Every point along a line, at most `spacing` px apart, both ends included** — so a fast
 * stroke (a paint, a sweep, a slice) skips nothing it crossed.
 */
function along(
  from: Point,
  to: Point,
  spacing: number,
  visit: (x: number, y: number) => void,
): void {
  const steps = Math.max(1, Math.ceil(Math.hypot(to.x - from.x, to.y - from.y) / spacing));
  for (let i = 0; i <= steps; i += 1) {
    visit(from.x + ((to.x - from.x) * i) / steps, from.y + ((to.y - from.y) * i) / steps);
  }
}

export function PianoRoll() {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<RollPalette | null>(null);
  /** ⛔ TASK-437F: the roll's own grid colours, re-read with the theme like the palette. */
  const grid = useRef<RollGrid | null>(null);
  const gesture = useRef(new PointerGesture());
  const motion = useRef<Motion | null>(null);
  /** ⛔ TASK-437E: a draw-drag, an erase sweep, or Select's press on empty grid. */
  const held = useRef<Held | null>(null);
  // ⛔ TASK-679D: the roll paints when its picture changed — see the key in `frame`.
  const gate = usePaintGate();

  const view = useEditor((state) => state.view);
  const selection = useEditor((state) => state.selection);
  const rowHeight = useEditor((state) => state.rowHeight);
  const scrollY = useEditor((state) => state.scrollY);
  const scrollTicks = useEditor((state) => state.scrollTicks);
  const pixelsPerTick = useEditor((state) => state.pixelsPerTick);
  const folded = useEditor((state) => state.folded);
  const tool = useEditor((state) => state.tool);
  /** ⛔ TASK-437T: the ruler's time selection, washed over the grid. */
  const timeSelection = useEditor((state) => state.timeSelection);

  // ⚠ **The rows in a memo of their own**, so scrolling and zooming keep the
  // same list — and with it the pitch→row table `rowOf` builds for that list.
  const rows = useMemo(
    () => rowsOf(view?.scale ?? { root: 0, kind: 'major' }, folded),
    [view?.scale, folded],
  );

  // ⛔ **Memoised, and not for tidiness.** `frame` closes over this, and a
  // fresh object every render makes its `useCallback` useless — the effect
  // below would tear down and re-register the animation loop sixty times a
  // second. That is precisely what Phase Gate 4 found in four places at once.
  const layout: RollLayout = useMemo(
    () => ({ rows, rowHeight, scrollY, scrollTicks, pixelsPerTick }),
    [rows, rowHeight, scrollY, scrollTicks, pixelsPerTick],
  );

  // ⚠ **A `Set`, not `Array.includes` per note per frame** — the rule the lanes
  // under the roll already follow; see `NoteLane`.
  const selected = useMemo(() => new Set(selection), [selection]);

  /** Where a pointer is, in surface pixels with the gutter taken off. */
  const local = (event: React.MouseEvent): Point => {
    const rect = event.currentTarget.getBoundingClientRect();
    return { x: event.clientX - rect.left - GUTTER_WIDTH, y: event.clientY - rect.top };
  };

  const frame = useCallback((): void => {
    const element = canvas.current;
    const holder = box.current;
    if (element === null || holder === null || view === undefined) return;
    const prepared = prepareCanvas(element, holder);
    if (prepared === null) return;
    const { ctx, width, height } = prepared;
    // ⛔ TASK-437R: the zoom to the notes fits them into what is drawn.
    setRollSurface(width, height);
    if (palette.current === null) palette.current = readRollPalette(holder);
    if (grid.current === null) grid.current = readRollGrid(holder);
    // ⛔ TASK-437F: the bar is the metre's — the song's map, moved to this source: its
    // tick 0 sits at the open clip's start less its window (a rack part sits at 0).
    const arrangement = useArrangement.getState();
    const placed =
      view.clip === null ? undefined : arrangement.clips.find((clip) => clip.id === view.clip);
    const offset = placed === undefined ? 0 : placed.startTick - view.windowStartTick;
    // ⛔ TASK-437R: the playhead, read in the frame (never subscribed to — React must not
    // re-render sixty times a second for a moving line), moved to this source.
    const now = playheadNow();
    const playheadTick =
      now === null
        ? null
        : rollPlayhead(view, now.position / SUBTICKS_PER_TICK, placed?.lengthTicks);
    // ⛔⛔ TASK-437T — **THE ROLL FOLLOWS THE PLAYHEAD**, by the arrangement's own Follow (one
    // preference for both): rolling, with the playhead off the roll's screen, the view pages to
    // it. ⚠ Never under a press in flight — a gesture is measured against the scroll it began on.
    // ⛔ R3-4: and never over the producer's own scroll — `rollFollow` keeps the arrangement's
    // latch: the view they moved is theirs until the playhead comes back to it. ⚠ The view as
    // the STORE has it, never this frame's `layout`: a frame queued before React re-rendered
    // for a wheel notch would read the old scroll, find the playhead on it, and lift the hold.
    const rolling = now !== null && (now.state === 'playing' || now.state === 'recording');
    const shown = useEditor.getState();
    const next = rollFollow(
      rolling && useFollowPlayhead.getState().following,
      playheadTick,
      shown.scrollTicks,
      (width - GUTTER_WIDTH) / Math.max(shown.pixelsPerTick, 1e-9),
    );
    if (next !== null && held.current === null && !gesture.current.active) {
      useEditor.setState({ scrollTicks: next });
    }
    const mine = held.current;
    const slice =
      mine !== null && mine.kind === 'slice' && mine.dragging
        ? {
            from: { x: mine.from.x + GUTTER_WIDTH, y: mine.from.y },
            to: { x: mine.to.x + GUTTER_WIDTH, y: mine.to.y },
          }
        : null;

    const drag = motion.current;
    const marquee =
      drag !== null && drag.kind === 'marquee' && drag.dragging
        ? (() => {
            const rect = marqueeRect(drag);
            return { ...rect, x: rect.x + GUTTER_WIDTH };
          })()
        : null;

    // ⛔ TASK-437E: in flight, the notes where they are going (`preview.ts`) — ⚠ the same
    // array as `view.notes` while nothing is in flight, so the key below holds still.
    const notes = previewNotes(view.notes);
    const gridTicks = gridStep();
    // ⛔⛔ **PAINTED ONLY WHEN THE PICTURE CHANGED** — TASK-679D: the roll was painted sixty
    // times a second while open, nothing moving. Everything the paint reads that `frame`'s own
    // dependencies do not carry is in this key (the arrangement whole: its clips, its metre
    // and its markers); the gesture refs move only under a pointer, which the gate also hears.
    if (
      !gate.due([
        width,
        height,
        window.devicePixelRatio,
        palette.current,
        grid.current,
        arrangement,
        playheadTick,
        notes,
        gridTicks,
        mine,
        drag,
      ])
    ) {
      return;
    }

    paintRoll(ctx, {
      layout,
      palette: palette.current,
      width,
      height,
      notes,
      // ⛔ **B5-1.** ⚠ Straight off the view — the roll never assembles its own
      // list of somebody else's notes. See `EditorView::ghosts`.
      ghosts: view.ghosts,
      selection: selected,
      scale: view.scale,
      lengthTicks: view.lengthTicks,
      ppq: view.ppq,
      // ⛔ R3-8: the steps the snap lands on, and only those.
      gridTicks,
      signatures: arrangement.view?.timeSigMap ?? [],
      offset,
      grid: grid.current,
      marquee,
      windowStartTick: view.windowStartTick,
      windowLengthTicks: view.windowLengthTicks,
      playheadTick,
      slice,
      timeSelection,
      // ⛔ TASK-437T: the song's markers, moved to this source (none for a rack part).
      markers:
        placed === undefined
          ? []
          : (arrangement.view?.markers ?? []).map((marker) => ({ tick: marker.tick - offset })),
    });
  }, [view, selected, layout, timeSelection, gate]);

  // ⛔ One loop for the surface, like the arrangement's — a gesture in flight
  // moves every frame whether or not React re-renders. ⚠ The gate decides what paints.
  useFrameLoop(frame, gate);

  // ⛔⛔ **B5-7: THE ROLL CLOSING IS THE FOURTH WAY A PRESS ENDS.**
  //
  // ▶ A producer can press a note and then have the panel taken out from under
  // them — closing the clip, switching to the device rack, detaching the region
  // into another window. No `pointerup` reaches a component that is gone, so
  // without this the note sounds until its own length runs out. ⚠ It is the
  // same reason the virtual keyboard sends its all-notes-off on unmount, and it
  // is one line for the same class of bug.
  useEffect(() => silence, []);

  // ⚠ The theme can change under it, and a canvas cannot read a custom
  // property after the fact — the palette is re-read rather than recomputed.
  useEffect(() => {
    const observer = new MutationObserver(() => {
      palette.current = null;
      grid.current = null;
    });
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme'],
    });
    return () => {
      observer.disconnect();
    };
  }, []);

  // ⛔⛔ **A WHEEL OVER THE ROLL IS THE ROLL'S, AND ONLY ITS** — M3's closeout
  // (2026-10-31), the timeline's lesson. ▶ `onWheel` is passive in React, so
  // nothing stopped the native scroll: in an editor taller than its region every
  // notch also scrolled the region, the toolbar and the lanes sliding away with
  // the notes. A native listener (`useWheel`), bound once the roll is drawn —
  // and above the early return, so the hook is always called.
  useWheel(
    box,
    (event) => {
      event.preventDefault();
      // ⚠ `deltaMode`, and sideways travel read first — the same lesson the
      // arrangement paid for at Phase Gate 4. See `Timeline`.
      const scale = event.deltaMode === 1 ? PIXELS_PER_LINE : 1;
      const sideways = event.deltaX !== 0 ? event.deltaX : event.shiftKey ? event.deltaY : 0;

      if (event.ctrlKey || event.metaKey) {
        if (event.deltaY !== 0) zoomTicks(event.deltaY < 0 ? 1.15 : 1 / 1.15);
        return;
      }
      if (event.altKey) {
        if (event.deltaY !== 0) zoomRows(event.deltaY < 0 ? 1.15 : 1 / 1.15);
        return;
      }
      if (sideways !== 0) {
        scrollRollTicksBy((sideways * scale) / Math.max(pixelsPerTick, 1e-9));
        return;
      }
      if (event.deltaY !== 0) {
        const holder = box.current;
        const visible = holder?.clientHeight ?? 0;
        scrollRollBy(event.deltaY * scale, Math.max(0, rollHeight(layout) - visible));
      }
    },
    view !== undefined,
  );

  if (view === undefined) return null;

  /**
   * ⛔⛔ **WHAT A GRAB DRAG WOULD DO** — one plan for the preview (each move) and the
   * commit (the release), so what is drawn in flight is what lands. `null` when it
   * changes nothing.
   */
  const planOf = (ended: Motion): Plan | null => {
    if (ended.grab === null) return null;
    const grabbed = view.notes.find((note) => note.id === ended.grab?.id);
    if (grabbed === undefined) return null;
    const moving = new Set(targetsOf(grabbed.id, selection));
    const chosen = view.notes.filter((note) => moving.has(note.id));
    const travel = xToTick(ended.to.x, layout) - xToTick(ended.from.x, layout);
    /**
     * ⛔ R3-7: with a magnet snap, the GRABBED note's start — or its end, or the edge being
     * dragged — lands on the magnet (`landOnMagnet`, the arrangement's rule), never on its own
     * edges. ⛔ VC-1 (488.2): otherwise, and with no magnet in reach, that same anchor lands on
     * the grid drawn (`gridSnap`) — the arrangement's `landedTick(anchor, …)`. ▶ The pointer's
     * two snapped places were subtracted: pulled to a magnet, or to the dragged note's own
     * edges, and blind to R3-8's uneven cells, so a note landed on no line.
     */
    const landed = (start: number, length: number): number | undefined => {
      const at = landOnMagnet(start + travel, length, moving);
      return at === undefined ? undefined : at - start;
    };
    const grabbedEnd = grabbed.startTick + grabbed.lengthTicks;
    const anchor = ended.kind === 'resize-end' ? grabbedEnd : grabbed.startTick;
    const resizing = ended.kind === 'resize-end' || ended.kind === 'resize-start';
    const deltaTicks =
      landed(anchor, resizing ? 0 : grabbed.lengthTicks) ?? gridSnap(anchor + travel) - anchor;

    if (ended.kind === 'resize-end') {
      // ⛔⛔ IB1 — **the end edge changes the LENGTH, and only the length.** ⚠ Never
      // shorter than one tick: an edge dragged past the other asked for the shortest note.
      if (deltaTicks === 0) return null;
      return {
        kind: 'lengths',
        lengths: chosen.map((note) => ({
          note: note.id,
          lengthTicks: Math.max(1, note.lengthTicks + deltaTicks),
        })),
      };
    }
    if (ended.kind === 'resize-start') {
      // ⛔⛔ IB1 — **the start edge moves the START, and the end stays put.**
      if (deltaTicks === 0) return null;
      return {
        kind: 'lengths',
        lengths: chosen.map((note) => {
          const end = note.startTick + note.lengthTicks;
          const startTick = Math.min(end - 1, Math.max(0, note.startTick + deltaTicks));
          return { note: note.id, startTick, lengthTicks: end - startTick };
        }),
      };
    }

    // A move or a copy: the pitch changes with the row, the start with the tick.
    const fromPitch = yToPitch(ended.from.y, layout);
    const toPitch = yToPitch(ended.to.y, layout);
    const rowsMoved =
      fromPitch === null || toPitch === null
        ? 0
        : rowOf(toPitch, layout.rows) - rowOf(fromPitch, layout.rows);
    /** Where a pitch lands after the drag's rows. ⚠ Clamped, never wrapped. */
    const landedPitch = (pitch: number): number => {
      const at = rowOf(pitch, layout.rows);
      if (at === -1) return pitch;
      return layout.rows[Math.min(Math.max(0, at + rowsMoved), layout.rows.length - 1)] ?? pitch;
    };
    if (deltaTicks === 0 && rowsMoved === 0) return null;
    return {
      kind: ended.kind === 'copy' ? 'copy' : 'move',
      deltaTicks,
      rowsMoved,
      landedPitch,
      moves: chosen.map((note) => ({
        note: note.id,
        startTick: Math.max(0, note.startTick + deltaTicks),
        pitch: landedPitch(note.pitch),
      })),
    };
  };

  /** ⛔ The preview of a plan — see `preview.ts`. */
  const previewOf = (plan: Plan | null): RollPreview | null => {
    if (plan === null) return null;
    if (plan.kind === 'lengths') {
      return {
        moved: new Map(
          plan.lengths.map((each) => [
            each.note,
            {
              ...(each.startTick === undefined ? {} : { startTick: each.startTick }),
              lengthTicks: each.lengthTicks,
            },
          ]),
        ),
      };
    }
    const placed = plan.moves.map(
      (each) => [each.note, { startTick: each.startTick, pitch: each.pitch }] as const,
    );
    return plan.kind === 'copy'
      ? { copies: placed.map(([of, to]) => ({ of, to })) }
      : { moved: new Map(placed) };
  };

  /** ⛔ A click on empty grid: it draws the snap's length — or, under Select and Erase
   *  with notes chosen, clears the choice instead (the Draw tool always draws). */
  const clickEmpty = (x: number, y: number, drawsAlways: boolean): void => {
    if (!drawsAlways && selection.length > 0) {
      selectNotes([]);
      return;
    }
    const pitch = yToPitch(y, layout);
    if (pitch === null) return;
    const start = Math.max(0, snapTick(xToTick(x, layout)));
    // ⚠ R3-8: the step THERE — with the bar snap, the bar the grid draws from that line.
    // ⛔ VC-5: one begun before the source's start ends on its line (`drawnLength`).
    const length = drawnLength(start);
    // ⛔ TASK-437R: the stamp's chord on the pitch clicked, in the chosen colour — one edit.
    void drawNotes(
      stampedOn(pitch).map((each) => ({ startTick: start, lengthTicks: length, pitch: each })),
    );
  };

  /**
   * ⛔ TASK-437R: the paint stroke's cell under a point — a snap step where nothing is.
   * ⛔ R3-8: the cell the GRID draws there ([[snapCell]]), from one of its lines to the next.
   */
  const paintAt = (cells: Map<string, Drawn>, x: number, y: number): void => {
    if (x < 0) return;
    const pitch = yToPitch(y, layout);
    if (pitch === null) return;
    const cell = snapCell(Math.max(0, xToTick(x, layout)));
    // ⚠ A cell that straddles the source's start begins at it.
    const start = Math.max(0, Math.round(cell.from));
    const step = Math.max(1, Math.round(cell.to) - start);
    for (const each of stampedOn(pitch)) {
      const key = `${String(start)}:${String(each)}`;
      if (cells.has(key)) continue;
      // ⚠ Never over a note already there: a stroke across a written phrase fills its gaps.
      const taken = view.notes.some(
        (note) =>
          note.pitch === each &&
          note.startTick <= start &&
          start < note.startTick + note.lengthTicks,
      );
      if (!taken) cells.set(key, { startTick: start, lengthTicks: step, pitch: each });
    }
  };

  /** ⛔ The paint cells between two points. */
  const paintBetween = (cells: Map<string, Drawn>, from: Point, to: Point): void => {
    along(from, to, 4, (x, y) => {
      paintAt(cells, x, y);
    });
  };

  /** ⛔ The paint stroke as notes, in time order. */
  const paintedOf = (cells: Map<string, Drawn>): Drawn[] =>
    [...cells.values()].sort((a, b) => a.startTick - b.startTick || a.pitch - b.pitch);

  /** ⛔ The paint stroke as the roll and its lanes draw it in flight. */
  const previewPainted = (cells: Map<string, Drawn>): EditorNote[] => {
    const colour = useEditor.getState().colour;
    return paintedOf(cells).map((each, at) => ({
      ...NEW_NOTE,
      ...each,
      id: `paint:${String(at)}`,
      ...(colour === 0 ? {} : { colour }),
    }));
  };

  /** ⛔ What a mute stroke will give the notes it crossed — `toggleMute`'s own rule. */
  const mutedPreview = (swept: ReadonlySet<string>): Map<string, number> => {
    const crossedNotes = view.notes.filter((note) => swept.has(note.id));
    const chance = muteChance(crossedNotes);
    return new Map(crossedNotes.map((note) => [note.id, chance]));
  };

  /**
   * ⛔ TASK-437R: **where a slice from `from` to `to` cuts** — each note the line crosses,
   * once, at the snapped tick where it first crosses it; strictly inside the note, or no cut.
   */
  const cutsAlong = (from: Point, to: Point): { note: string; atTick: number }[] => {
    const cuts = new Map<string, number>();
    along(from, to, 2, (x, y) => {
      if (x < 0) return;
      const hit = hitTest(view.notes, x, y, layout);
      if (hit === null || cuts.has(hit.note.id)) return;
      const at = Math.round(snapTick(xToTick(x, layout)));
      if (at > hit.note.startTick && at < hit.note.startTick + hit.note.lengthTicks) {
        cuts.set(hit.note.id, at);
      }
    });
    return [...cuts.entries()].map(([note, atTick]) => ({ note, atTick }));
  };

  /** ⛔ The note a draw-drag from `from` to `to` would make. */
  const drawnBetween = (from: Point, to: Point): Drawn | null => {
    const pitch = yToPitch(from.y, layout);
    if (pitch === null) return null;
    const a = Math.max(0, snapTick(xToTick(from.x, layout)));
    const b = Math.max(0, snapTick(xToTick(to.x, layout)));
    const startTick = Math.min(a, b);
    // ⛔ VC-5: never shorter than the step a click draws there (`drawnLength`).
    return { startTick, lengthTicks: Math.max(drawnLength(startTick), Math.abs(b - a)), pitch };
  };

  /** ⛔ The notes a sweep crosses between two points. */
  const crossed = (into: Set<string>, from: Point, to: Point): void => {
    along(from, to, 4, (x, y) => {
      if (x < 0) return;
      const hit = hitTest(view.notes, x, y, layout);
      if (hit !== null) into.add(hit.note.id);
    });
  };

  /**
   * ⛔ TASK-437T: **a click chooses a note's whole group** (FL Studio's *group notes*); a
   * Shift-click that lets the note go lets its group go with it.
   */
  const chosenAfterClick = (id: string, shift: boolean): string[] => {
    const next = afterClick(id, selection, shift);
    if (next.includes(id)) return withGroups(next);
    const mates = new Set(withGroups([id]));
    return next.filter((each) => !mates.has(each));
  };

  /**
   * ⛔ The brackets: `[` over a note's start edge, `]` over its end (owner, 2026-11-04) —
   * only where a left press would GRAB the note (`pressOf`, the press's own table). ⚠ R3-1:
   * Erase, Mute and Slice make a left press on a note their own (it erases, mutes, cuts),
   * so a bracket under them promised a resize the press never made; with Ctrl held, a
   * press grabs under every tool, and the brackets show.
   */
  const showEdge = (element: HTMLElement, x: number, y: number, mod: boolean): void => {
    const grabs = pressOf(tool, true, 0, { mod, shift: false }).kind === 'grab';
    const hit = x < 0 || !grabs ? null : hitTest(view.notes, x, y, layout);
    const edge = hit === null || hit.part === 'body' ? null : hit.part;
    if (edge === null) element.removeAttribute('data-edge');
    else element.setAttribute('data-edge', edge);
  };

  const onPointerDown = (event: React.PointerEvent<HTMLDivElement>): void => {
    const { x, y } = local(event);
    event.currentTarget.setPointerCapture(event.pointerId);
    const hit = x < 0 ? null : hitTest(view.notes, x, y, layout);
    const press = pressOf(
      tool,
      hit !== null,
      event.button,
      {
        mod: event.ctrlKey || event.metaKey,
        shift: event.shiftKey,
      },
      x < 0,
    );
    motion.current = null;
    held.current = null;

    switch (press.kind) {
      case 'none':
        return;
      case 'keys': {
        // ⛔ TASK-437R: a key chooses every note of its pitch (Shift adds) — never a draw.
        const pitch = yToPitch(y, layout);
        if (pitch !== null) selectPitch(pitch, event.shiftKey);
        return;
      }
      case 'mute-note': {
        // ⛔ TASK-437R: the Mute tool mutes the note — or the whole choice it is in.
        if (hit === null) return;
        void toggleMute(targetsOf(hit.note.id, selection));
        return;
      }
      case 'slice':
        held.current = { kind: 'slice', from: { x, y }, to: { x, y }, dragging: false };
        return;
      case 'erase-note': {
        // ⛔ The eraser removes on the press, like the arrangement's blade cuts on it.
        if (hit === null) return;
        const doomed = targetsOf(hit.note.id, selection);
        selectNotes([]);
        void editNotes((source) => ({ do: 'removeNotes', source, notes: [...doomed] }));
        return;
      }
      case 'sweep': {
        // ⛔ A right press (or the Erase tool's left drag) erases what it crosses.
        const swept = new Set<string>();
        if (hit !== null) swept.add(hit.note.id);
        held.current = { kind: 'sweep', from: { x, y }, last: { x, y }, swept, dragging: false };
        setRollPreview({ erased: swept });
        return;
      }
      case 'empty': {
        if (press.drag === 'draw') {
          held.current = { kind: 'draw', from: { x, y }, to: { x, y }, dragging: false };
          return;
        }
        if (press.drag === 'paint') {
          // ⛔ TASK-437R: the stroke starts with the cell pressed.
          const cells = new Map<string, Drawn>();
          paintAt(cells, x, y);
          held.current = { kind: 'paint', from: { x, y }, last: { x, y }, cells, dragging: false };
          setRollPreview({ painted: previewPainted(cells) });
          return;
        }
        if (press.drag === 'sweep' || press.drag === 'mute') {
          held.current = {
            kind: 'sweep',
            from: { x, y },
            last: { x, y },
            swept: new Set(),
            dragging: false,
            clickDraws: true,
            mutes: press.drag === 'mute',
          };
          return;
        }
        // ⚠ Select: a box — and, released where it was pressed, a click.
        held.current = { kind: 'box-click', from: { x, y } };
        gesture.current.down({ x, y }, null, { ...NO_MODIFIERS, shift: event.shiftKey });
        return;
      }
      case 'box':
        gesture.current.down({ x, y }, null, { ...NO_MODIFIERS, mod: true, shift: event.shiftKey });
        return;
      case 'grab': {
        if (hit === null) return;
        selectNotes(chosenAfterClick(hit.note.id, event.shiftKey));
        // ⛔⛔ **B5-7 — the press sounds the note** (owner, 2026-09-16: *"when you click a
        // 'midi note' in the piano roll that it plays that clip until you let up or until
        // the end of the note"*). ⚠ The LEFT button only; a drag cuts it (below).
        // ⛔ TASK-387B: a Pattern Rack row's part sounds through its row's track.
        if (event.button === 0) {
          sound(view.clip ?? { source: view.sourceId, track: view.track }, hit.note.id);
        }
        gesture.current.down(
          { x, y },
          { id: hit.note.id, part: hit.part },
          {
            ...NO_MODIFIERS,
            mod: event.ctrlKey || event.metaKey,
            shift: event.shiftKey,
            alt: event.altKey,
            middle: event.button === 1,
          },
        );
        return;
      }
    }
  };

  const onPointerMove = (event: React.PointerEvent<HTMLDivElement>): void => {
    const { x, y } = local(event);
    const mine = held.current;
    if (mine !== null && mine.kind !== 'box-click') {
      if (!mine.dragging && Math.hypot(x - mine.from.x, y - mine.from.y) >= THRESHOLD_PX) {
        mine.dragging = true;
      }
      if (mine.kind === 'draw') {
        mine.to = { x, y };
        const note = mine.dragging ? drawnBetween(mine.from, mine.to) : null;
        setRollPreview(note === null ? null : { drawn: { ...NEW_NOTE, ...note, id: 'drawing' } });
      } else if (mine.kind === 'paint') {
        paintBetween(mine.cells, mine.last, { x, y });
        mine.last = { x, y };
        setRollPreview({ painted: previewPainted(mine.cells) });
      } else if (mine.kind === 'slice') {
        // ⚠ The line is drawn by the frame, from the held press.
        mine.to = { x, y };
      } else {
        crossed(mine.swept, mine.last, { x, y });
        mine.last = { x, y };
        setRollPreview(
          mine.mutes === true ? { muted: mutedPreview(mine.swept) } : { erased: mine.swept },
        );
      }
      return;
    }
    if (!gesture.current.active) {
      // ⛔ No press in flight: the brackets follow the pointer over the edges.
      showEdge(event.currentTarget, x, y, event.ctrlKey || event.metaKey);
      return;
    }
    motion.current = gesture.current.move({ x, y });
    // ⛔ **B5-7: a drag is not an audition** (owner: *"if you start dragging the note up or
    // down … it stops playing the midi note"*). ⚠ `dragging` is latched.
    if (motion.current?.dragging === true) {
      silence();
      // ⛔ TASK-437E: the notes — and their lanes' bars — drawn where they are going.
      if (motion.current.grab !== null) setRollPreview(previewOf(planOf(motion.current)));
    }
  };

  const onPointerUp = (event: React.PointerEvent<HTMLDivElement>): void => {
    // ⛔ **B5-7 — *"until you let up"*.** ⚠ First, before any branch can return early.
    silence();
    clearRollPreview();
    const { x, y } = local(event);
    const mine = held.current;
    held.current = null;

    if (mine !== null && mine.kind === 'draw') {
      if (!mine.dragging) {
        // ⚠ R3-5: where it was PRESSED — a release under the threshold is still that click.
        clickEmpty(mine.from.x, mine.from.y, true);
        return;
      }
      const note = drawnBetween(mine.from, { x, y });
      if (note === null) return;
      // ⛔ TASK-437R: the stamp and the colour ride on a drawn note too.
      void drawNotes(stampedOn(note.pitch).map((pitch) => ({ ...note, pitch })));
      return;
    }
    if (mine !== null && mine.kind === 'paint') {
      // ⛔ TASK-437R: the whole stroke, ONE edit.
      paintBetween(mine.cells, mine.last, { x, y });
      void drawNotes(paintedOf(mine.cells));
      return;
    }
    if (mine !== null && mine.kind === 'slice') {
      // ⛔ TASK-437R: a drag cuts what its line crossed; a click on a note cuts it there, and
      // a click on empty grid draws (TASK-437E: a click draws, whatever the tool).
      const to = mine.dragging ? { x, y } : mine.from;
      const cuts = cutsAlong(mine.from, to);
      if (cuts.length > 0) {
        void editNotes((source) => ({ do: 'sliceNotes', source, cuts }));
        return;
      }
      if (!mine.dragging && hitTest(view.notes, mine.from.x, mine.from.y, layout) === null) {
        clickEmpty(mine.from.x, mine.from.y, false);
      }
      return;
    }
    if (mine !== null && mine.kind === 'sweep') {
      crossed(mine.swept, mine.last, { x, y });
      if (mine.clickDraws === true && !mine.dragging) {
        clickEmpty(mine.from.x, mine.from.y, false);
        return;
      }
      if (mine.swept.size === 0) return;
      if (mine.mutes === true) {
        // ⛔ TASK-437R: the Mute tool's stroke — every note crossed muted (or unmuted).
        void toggleMute([...mine.swept]);
        return;
      }
      selectNotes(selection.filter((id) => !mine.swept.has(id)));
      void editNotes((source) => ({ do: 'removeNotes', source, notes: [...mine.swept] }));
      return;
    }

    const ended = gesture.current.up({ x, y });
    motion.current = null;
    if (ended === null) return;

    if (ended.kind === 'marquee') {
      if (!ended.dragging) {
        // ⚠ Select's plain click on empty grid draws (or clears the choice).
        // ⚠ R3-5: at the press, as every other click on the roll is.
        if (mine !== null && mine.kind === 'box-click') clickEmpty(mine.from.x, mine.from.y, false);
        return;
      }
      const rect = marqueeRect(ended);
      const caught = notesInBox(view.notes, rect, layout);
      // ⛔ TASK-437T: a box that catches one note of a group catches the group.
      selectNotes(withGroups(afterMarquee(withGroups(caught), selection, event.shiftKey)));
      return;
    }
    if (!ended.dragging) return;
    const plan = planOf(ended);
    if (plan === null) return;

    if (plan.kind === 'lengths') {
      void editNotes((source) => ({ do: 'setNoteLengths', source, lengths: plan.lengths }));
      return;
    }
    if (plan.kind === 'copy') {
      // ⛔⛔ **A COPY-DRAG COPIES** — CRA4. See `copyNotes`.
      void copyNotes(
        plan.moves.map((each) => each.note),
        plan.deltaTicks,
        plan.landedPitch,
      );
      return;
    }
    if (plan.deltaTicks !== 0) {
      // ⛔⛔ CRA15 — **a diagonal move is ONE edit**: the pitch rides on each move.
      void editNotes((source) => ({
        do: 'moveNotes',
        source,
        moves: plan.moves.map((each) => ({
          note: each.note,
          startTick: each.startTick,
          ...(plan.rowsMoved !== 0 ? { pitch: each.pitch } : {}),
        })),
      }));
      return;
    }
    void editNotes((source) => ({
      do: 'transposeNotes',
      source,
      pitches: plan.moves.map((each) => ({ note: each.note, pitch: each.pitch })),
    }));
  };

  return (
    <div
      ref={box}
      className="wavelyne-roll-canvas"
      data-testid="pianoroll-canvas"
      data-tool={tool}
      tabIndex={0}
      role="application"
      aria-label={t('editor.roll', { name: view.name })}
      data-hint={t('hints.pianoRoll')}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      // ⛔ TASK-437E: the right button erases here; the page's menu never opens over it.
      onContextMenu={(event) => {
        event.preventDefault();
      }}
      // ⛔ TASK-437T: a double-click on a note opens its properties (FL Studio's piano roll),
      // the note (and its group) chosen first when it was not.
      onDoubleClick={(event) => {
        const { x, y } = local(event);
        const hit = x < 0 ? null : hitTest(view.notes, x, y, layout);
        if (hit === null) return;
        if (!selected.has(hit.note.id)) selectNotes(withGroups([hit.note.id]));
        openProperties();
      }}
      onPointerLeave={(event) => {
        if (!gesture.current.active && held.current === null) {
          event.currentTarget.removeAttribute('data-edge');
        }
      }}
      onPointerCancel={() => {
        // ⛔ A cancelled gesture changes nothing — the OS took the pointer.
        gesture.current.cancel();
        motion.current = null;
        held.current = null;
        clearRollPreview();
        // ⛔ **The OS took the pointer, so no `pointerup` is coming.** Without
        // this the note sounds until its own length runs out — and on a long
        // note that is the stuck note B5-7's cap exists to bound.
        silence();
      }}
    >
      <canvas ref={canvas} className="wavelyne-roll-surface" />
      {/* ⛔ TASK-1343: the selected note, said to a screen reader as it changes. */}
      <NotesSaid />
    </div>
  );
}
