/**
 * ⛔⛔ **THE PIANO ROLL'S RULER** — TASK-437T (the gaps TASK-437R's table left that needed one:
 * FL Studio's piano roll has a time ruler over its notes, and this roll had none).
 *
 * Over the notes, on the roll's own time axis (`scrollTicks`, `pixelsPerTick`):
 * - **the bars**, numbered as the song counts them (the roll's grid is the metre's, TASK-437F);
 * - **the time selection** (`Alt`+drag, snapped — the arrangement's ruler draws its loop brace
 *   with `Alt` too, so one gesture means one thing), which insert space, delete space, trim and
 *   a CC lane's LFO act over; `Alt`+click clears it;
 * - **a scrub** (a plain drag, as the arrangement's ruler scrubs): the song is located under the
 *   pointer and the note there sounds, one at a time, until the pointer comes up;
 * - **the song's markers** (TASK-437Q's), drawn with their names; a double-click puts one down.
 *
 * ⚠ A rack part is on no timeline: it scrubs by sound alone, takes no marker and draws none.
 */

import { useCallback, useEffect, useMemo, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import { prepareCanvas } from '../../arrangement/draw';
import { barBeatAt } from '../../../lib/bars';
import { usePaintGate, useFrameLoop } from '../../../lib/paintGate';
import { locateTick, useArrangement } from '../../../state/arrangement';
import { silence, sound } from '../../../state/audition';
import {
  addRollMarker,
  noteAtTick,
  setTimeSelection,
  snapTick,
  songOffset,
  useEditor,
} from '../../../state/editor';

import { readRollPalette, type RollPalette } from './draw';
import { gridOf } from './grid';
import { GUTTER_WIDTH, tickToX, xToTick, type TimeAxis } from './layout';

/** ⛔ What the ruler's press is doing. */
type Held =
  | { kind: 'scrub'; sounding: string | null }
  | { kind: 'select'; from: number; to: number; moved: boolean };

export function RollRuler() {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<RollPalette | null>(null);
  const held = useRef<Held | null>(null);
  // ⛔ TASK-679D: the ruler paints when its picture changed — see the key in `frame`.
  const gate = usePaintGate();

  const view = useEditor((state) => state.view);
  const scrollTicks = useEditor((state) => state.scrollTicks);
  const pixelsPerTick = useEditor((state) => state.pixelsPerTick);
  const timeSelection = useEditor((state) => state.timeSelection);
  const markers = useArrangement((state) => state.view?.markers);
  const signatures = useArrangement((state) => state.view?.timeSigMap);

  const axis: TimeAxis = useMemo(
    () => ({ scrollTicks, pixelsPerTick }),
    [scrollTicks, pixelsPerTick],
  );

  const frame = useCallback((): void => {
    const element = canvas.current;
    const holder = box.current;
    if (element === null || holder === null || view === undefined) return;
    const prepared = prepareCanvas(element, holder);
    if (prepared === null) return;
    const { ctx, width, height } = prepared;
    if (palette.current === null) palette.current = readRollPalette(holder);
    const colours = palette.current;
    // ⚠ `null` for a rack part, which is on no timeline: its bars count from its own start,
    // and the song's markers are not drawn over it (R3-2 — the roll's own frame draws none).
    const placed = songOffset(view);
    const offset = placed ?? 0;
    const map = signatures ?? [];
    // ⛔ TASK-679D: painted only when the picture changed — the clip's place in the song is
    // read from the arrangement here, outside `frame`'s own dependencies, so it is in the key.
    if (!gate.due([width, height, window.devicePixelRatio, colours, placed])) return;

    ctx.clearRect(0, 0, width, height);
    ctx.fillStyle = colours.surface;
    ctx.fillRect(0, 0, width, height);
    ctx.fillStyle = colours.border;
    ctx.fillRect(0, height - 1, width, 1);

    const xOf = (tick: number): number => GUTTER_WIDTH + tickToX(tick, axis);
    // ⛔ The time selection, under the numbers.
    if (timeSelection !== null) {
      const from = Math.max(GUTTER_WIDTH, xOf(timeSelection.from));
      const to = Math.min(width, xOf(timeSelection.to));
      if (to > from) {
        ctx.save();
        ctx.globalAlpha = 0.35;
        ctx.fillStyle = colours.signal;
        ctx.fillRect(from, 0, to - from, height - 1);
        ctx.restore();
      }
    }

    // ⛔ The bars, numbered as the song counts them.
    const plan = gridOf({
      firstTick: axis.scrollTicks,
      lastTick: xToTick(width - GUTTER_WIDTH, axis),
      ppq: view.ppq,
      step: 0,
      pixelsPerTick: axis.pixelsPerTick,
      signatures: map,
      offset,
    });
    ctx.font = '10px ui-monospace, monospace';
    ctx.textBaseline = 'middle';
    let lastLabel = -Infinity;
    for (const line of plan.lines) {
      if (line.kind !== 'bar') continue;
      const x = Math.round(xOf(line.tick));
      if (x < GUTTER_WIDTH || x > width) continue;
      ctx.fillStyle = colours.border;
      ctx.fillRect(x, height / 2, 1, height / 2);
      // ⚠ R3-8: a bar before the song's start (a clip whose window begins before it) is drawn,
      // as the grid draws it, but the song numbers no bar before its first.
      const songTick = line.tick + offset;
      if (songTick < 0) continue;
      // ⚠ A number only where it does not crowd the last one.
      if (x - lastLabel < 28) continue;
      lastLabel = x;
      ctx.fillStyle = colours.textMuted;
      const bar = barBeatAt(songTick, view.ppq, map).bar;
      ctx.fillText(String(bar), x + 3, height / 2);
    }

    // ⛔ The song's markers, moved to this source, each with its name.
    for (const marker of placed === null ? [] : (markers ?? [])) {
      const x = Math.round(xOf(marker.tick - offset));
      if (x < GUTTER_WIDTH || x > width) continue;
      ctx.fillStyle = colours.signal;
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x + 6, 0);
      ctx.lineTo(x, 6);
      ctx.closePath();
      ctx.fill();
      ctx.fillRect(x, 0, 1, height);
      ctx.fillStyle = colours.text;
      ctx.fillText(marker.name, x + 8, 5);
    }

    // ⚠ The gutter's width blank, so the ruler lines up with the notes under it.
    ctx.fillStyle = colours.surface;
    ctx.fillRect(0, 0, GUTTER_WIDTH, height);
  }, [view, axis, timeSelection, markers, signatures, gate]);

  useFrameLoop(frame, gate);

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

  // ⛔ A ruler closing mid-scrub leaves nothing sounding.
  useEffect(() => silence, []);

  if (view === undefined) return null;

  /** The source tick under a pointer, never before the start. */
  const tickAt = (event: React.MouseEvent): number => {
    const rect = event.currentTarget.getBoundingClientRect();
    return Math.max(0, xToTick(event.clientX - rect.left - GUTTER_WIDTH, axis));
  };

  /** ⛔ The scrub: the song located under the pointer, and the note there sounding. */
  const scrub = (tick: number, at: Held & { kind: 'scrub' }): void => {
    const offset = songOffset(view);
    if (offset !== null) void locateTick(tick + offset);
    const note = noteAtTick(view.notes, tick);
    const id = note?.id ?? null;
    if (id === at.sounding) return;
    at.sounding = id;
    if (id === null) silence();
    else sound(view.clip ?? { source: view.sourceId, track: view.track }, id);
  };

  return (
    <div
      ref={box}
      className="wavelyne-roll-ruler"
      data-testid="roll-ruler"
      role="application"
      aria-label={t('editor.ruler')}
      data-hint={t('hints.rollRuler')}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        const tick = tickAt(event);
        if (event.altKey) {
          const from = snapTick(tick);
          held.current = { kind: 'select', from, to: from, moved: false };
          return;
        }
        const at: Held & { kind: 'scrub' } = { kind: 'scrub', sounding: null };
        held.current = at;
        scrub(tick, at);
      }}
      onPointerMove={(event) => {
        const at = held.current;
        if (at === null) return;
        const tick = tickAt(event);
        if (at.kind === 'scrub') {
          scrub(tick, at);
          return;
        }
        at.to = snapTick(tick);
        at.moved = at.moved || at.to !== at.from;
        if (at.moved) setTimeSelection({ from: at.from, to: at.to });
      }}
      onPointerUp={() => {
        const at = held.current;
        held.current = null;
        if (at === null) return;
        if (at.kind === 'scrub') {
          silence();
          return;
        }
        // ⚠ `Alt` and a click, unmoved: the selection cleared.
        setTimeSelection(at.moved ? { from: at.from, to: at.to } : null);
      }}
      onPointerCancel={() => {
        held.current = null;
        silence();
      }}
      onDoubleClick={(event) => {
        if (event.altKey) return;
        const tick = snapTick(tickAt(event));
        const count = (useArrangement.getState().view?.markers.length ?? 0) + 1;
        void addRollMarker(tick, t('arrangement.markerName', { number: count }));
      }}
    >
      <canvas ref={canvas} className="wavelyne-roll-surface" />
    </div>
  );
}
