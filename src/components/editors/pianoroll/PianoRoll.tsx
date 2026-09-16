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

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { prepareCanvas } from '../../arrangement/draw';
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
  editNotes,
  scrollRollBy,
  scrollRollTicksBy,
  selectNotes,
  snapTick,
  snapTicks,
  useEditor,
  zoomRows,
  zoomTicks,
} from '../../../state/editor';

import { silence, sound } from '../../../state/audition';

import { paintRoll, readRollPalette, type RollPalette } from './draw';
import {
  GUTTER_WIDTH,
  hitTest,
  notesInBox,
  rollHeight,
  rowsOf,
  xToTick,
  yToPitch,
  type RollLayout,
} from './layout';

/** ⚠ How many CSS pixels one line of wheel travel is worth. See `Timeline`. */
const PIXELS_PER_LINE = 16;

export function PianoRoll() {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<RollPalette | null>(null);
  const gesture = useRef(new PointerGesture());
  const motion = useRef<Motion | null>(null);
  const [, redraw] = useState(0);

  const view = useEditor((state) => state.view);
  const selection = useEditor((state) => state.selection);
  const rowHeight = useEditor((state) => state.rowHeight);
  const scrollY = useEditor((state) => state.scrollY);
  const scrollTicks = useEditor((state) => state.scrollTicks);
  const pixelsPerTick = useEditor((state) => state.pixelsPerTick);
  const folded = useEditor((state) => state.folded);
  const tool = useEditor((state) => state.tool);

  // ⛔ **Memoised, and not for tidiness.** `frame` closes over this, and a
  // fresh object every render makes its `useCallback` useless — the effect
  // below would tear down and re-register the animation loop sixty times a
  // second. That is precisely what Phase Gate 4 found in four places at once.
  const layout: RollLayout = useMemo(
    () => ({
      rows: rowsOf(view?.scale ?? { root: 0, kind: 'major' }, folded),
      rowHeight,
      scrollY,
      scrollTicks,
      pixelsPerTick,
    }),
    [view?.scale, folded, rowHeight, scrollY, scrollTicks, pixelsPerTick],
  );

  /** Where a pointer is, in surface pixels with the gutter taken off. */
  const local = (event: React.PointerEvent): { x: number; y: number } => {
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
    if (palette.current === null) palette.current = readRollPalette(holder);

    const drag = motion.current;
    const marquee =
      drag !== null && drag.kind === 'marquee' && drag.dragging
        ? (() => {
            const rect = marqueeRect(drag);
            return { ...rect, x: rect.x + GUTTER_WIDTH };
          })()
        : null;

    paintRoll(ctx, {
      layout,
      palette: palette.current,
      width,
      height,
      notes: view.notes,
      // ⛔ **B5-1.** ⚠ Straight off the view — the roll never assembles its own
      // list of somebody else's notes. See `EditorView::ghosts`.
      ghosts: view.ghosts,
      selection,
      scale: view.scale,
      lengthTicks: view.lengthTicks,
      ppq: view.ppq,
      gridTicks: snapTicks(),
      marquee,
      windowStartTick: view.windowStartTick,
      windowLengthTicks: view.windowLengthTicks,
    });
  }, [view, selection, layout]);

  // ⛔ One loop for the surface, like the arrangement's — a gesture in flight
  // moves every frame whether or not React re-renders.
  useEffect(() => {
    let handle = 0;
    const tick = (): void => {
      frame();
      handle = requestAnimationFrame(tick);
    };
    handle = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(handle);
    };
  }, [frame]);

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
    });
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme'],
    });
    return () => {
      observer.disconnect();
    };
  }, []);

  if (view === undefined) return null;

  const onPointerDown = (event: React.PointerEvent<HTMLDivElement>): void => {
    const { x, y } = local(event);
    event.currentTarget.setPointerCapture(event.pointerId);
    const hit = x < 0 ? null : hitTest(view.notes, x, y, layout);

    // ⛔ **The eraser removes on the press**, like the arrangement's blade cuts
    // on the press: a tool whose whole job is one action should not need a
    // release to do it.
    if (tool === 'erase' && hit !== null) {
      const doomed = targetsOf(hit.note.id, selection);
      selectNotes([]);
      void editNotes((source) => ({ do: 'removeNotes', source, notes: [...doomed] }));
      return;
    }

    // ⛔ **Draw puts a note where you pressed**, one grid step long.
    if (tool === 'draw' && hit === null && x >= 0) {
      const pitch = yToPitch(y, layout);
      if (pitch === null) return;
      const start = Math.max(0, snapTick(xToTick(x, layout)));
      const length = Math.max(1, snapTicks() || Math.round(view.ppq / 4));
      void editNotes((source) => ({
        do: 'addNotes',
        source,
        notes: [{ startTick: start, lengthTicks: length, pitch, velocity: 100 }],
      }));
      return;
    }

    if (hit !== null) {
      selectNotes(afterClick(hit.note.id, selection, event.shiftKey));
      // ⛔⛔ **B5-7 — the press sounds the note.** ▶ Owner, 2026-09-16: *"when
      // you click a 'midi note' in the piano roll that it plays that clip until
      // you let up or until the end of the note"*.
      //
      // ⚠ **The LEFT button only.** A right-click opens a menu and a middle
      // press pans; a note sounding under either would be one a producer cannot
      // connect to anything they did.
      //
      // ⚠ **Nothing here knows whether a drag is coming**, and it cannot: a
      // drag is a press plus movement. So it sounds now and `onPointerMove`
      // cuts it the moment the gesture latches — which is the owner's second
      // instruction, *"if you start dragging the note up or down … it stops
      // playing the midi note"*.
      if (event.button === 0) sound(view.clip, hit.note.id);
    } else if (!event.shiftKey) {
      selectNotes([]);
    }

    gesture.current.down({ x, y }, hit === null ? null : { id: hit.note.id, part: hit.part }, {
      ...NO_MODIFIERS,
      mod: event.ctrlKey || event.metaKey,
      shift: event.shiftKey,
      alt: event.altKey,
      middle: event.button === 1,
    });
    motion.current = null;
    redraw((n) => n + 1);
  };

  const onPointerMove = (event: React.PointerEvent<HTMLDivElement>): void => {
    if (!gesture.current.active) return;
    const { x, y } = local(event);
    motion.current = gesture.current.move({ x, y });
    // ⛔ **B5-7: a drag is not an audition.** ▶ Owner, 2026-09-16: *"if you
    // start dragging the note up or down … it stops playing the midi note"*.
    // ⚠ `dragging` is LATCHED by `PointerGesture`, so this fires once at the
    // threshold and then keeps calling a `silence()` that has nothing to do.
    if (motion.current?.dragging === true) silence();
  };

  const onPointerUp = (event: React.PointerEvent<HTMLDivElement>): void => {
    // ⛔ **B5-7 — *"until you let up"*.** ⚠ First thing in the handler, before
    // any of the branches below can return early: a release that took an
    // early-out would leave the note sounding for ever.
    silence();
    const { x, y } = local(event);
    const ended = gesture.current.up({ x, y });
    motion.current = null;
    if (ended === null) return;
    redraw((n) => n + 1);

    if (ended.kind === 'marquee') {
      if (!ended.dragging) return;
      const rect = marqueeRect(ended);
      const caught = notesInBox(view.notes, rect, layout);
      selectNotes(afterMarquee(caught, selection, event.shiftKey));
      return;
    }
    if (!ended.dragging || ended.grab === null) return;

    const grabbed = view.notes.find((note) => note.id === ended.grab?.id);
    if (grabbed === undefined) return;
    const moving = targetsOf(grabbed.id, selection);
    const chosen = view.notes.filter((note) => moving.includes(note.id));

    const deltaTicks =
      snapTick(xToTick(ended.to.x, layout)) - snapTick(xToTick(ended.from.x, layout));

    if (ended.kind === 'resize-end' || ended.kind === 'resize-start') {
      // ⛔ **An edge-drag is a LENGTH change**, FR-021. The start edge moves the
      // note and shortens it by the same amount, so the far end stays put.
      const edits = chosen.map((note) => {
        if (ended.kind === 'resize-end') {
          return { note: note.id, startTick: note.startTick };
        }
        return { note: note.id, startTick: Math.max(0, note.startTick + deltaTicks) };
      });
      void editNotes((source) => ({ do: 'moveNotes', source, moves: edits }));
      return;
    }

    // A move or a copy: the pitch changes with the row, the start with the tick.
    const fromPitch = yToPitch(ended.from.y, layout);
    const toPitch = yToPitch(ended.to.y, layout);
    const rowsMoved =
      fromPitch === null || toPitch === null
        ? 0
        : layout.rows.indexOf(toPitch) - layout.rows.indexOf(fromPitch);

    if (deltaTicks !== 0) {
      void editNotes((source) => ({
        do: 'moveNotes',
        source,
        moves: chosen.map((note) => ({
          note: note.id,
          startTick: Math.max(0, note.startTick + deltaTicks),
        })),
      }));
    }
    if (rowsMoved !== 0) {
      void editNotes((source) => ({
        do: 'transposeNotes',
        source,
        pitches: chosen.map((note) => {
          const at = layout.rows.indexOf(note.pitch);
          const landed = layout.rows[Math.min(Math.max(0, at + rowsMoved), layout.rows.length - 1)];
          return { note: note.id, pitch: landed ?? note.pitch };
        }),
      }));
    }
  };

  const onWheel = (event: React.WheelEvent<HTMLDivElement>): void => {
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
      onPointerCancel={() => {
        // ⛔ A cancelled gesture changes nothing — the OS took the pointer.
        gesture.current.cancel();
        motion.current = null;
        // ⛔ **The OS took the pointer, so no `pointerup` is coming.** Without
        // this the note sounds until its own length runs out — and on a long
        // note that is the stuck note B5-7's cap exists to bound.
        silence();
      }}
      onWheel={onWheel}
    >
      <canvas ref={canvas} className="wavelyne-roll-surface" />
    </div>
  );
}
