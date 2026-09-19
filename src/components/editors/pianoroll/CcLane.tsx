/**
 * ⛔ **A controller lane** — TASK-055, FR-021's *CC lanes*.
 *
 * A curve drawn over the same horizontal geometry as the roll: draw across it
 * and the line follows the pointer.
 *
 * ⛔ **A drag is ONE operation.** Sweeping a four-bar swell must be one press of
 * undo, not one per pixel — and the model's conflict grain is the controller for
 * the same reason, so the whole lane is written at once. See `Target::CcLane`.
 *
 * ⚠ **It shares the roll's `scrollTicks` and `pixelsPerTick` and nothing else**,
 * so a point sits under the note it belongs to. A lane with its own scroll would
 * drift the first time either was moved.
 */

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { EditorCcPoint } from '../../../bindings/EditorCcPoint';
import { prepareCanvas, readPalette, type Palette } from '../../arrangement/draw';
import { editNotes, removeCcLane, useEditor } from '../../../state/editor';

import { GUTTER_WIDTH, tickToX, xToTick, type RollLayout } from './layout';

/** How far apart two drawn points may be, in ticks. */
const RESOLUTION = 30;

interface Props {
  /** Which controller this lane carries. */
  readonly controller: number;
}

/**
 * What to call a controller.
 *
 * ⚠ **Two names and a number, not a table of 128.** Naming every controller
 * would be 128 strings in eighteen catalogues for a list most of which nobody
 * reads — and the two a producer actually asks for by name are the modwheel and
 * expression. The rest are their number, which is what a manual calls them.
 */
function ccName(t: ReturnType<typeof useTranslation>['t'], controller: number): string {
  if (controller === 1) return t('editor.cc.modWheel');
  if (controller === 11) return t('editor.cc.expression');
  return t('editor.ccNumbered', { controller });
}

export function CcLane({ controller }: Props) {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<Palette | null>(null);
  /** ⛔ What a drag has drawn so far, committed as ONE operation on release. */
  const pending = useRef(new Map<number, number>());
  const dragging = useRef(false);
  const [, redraw] = useState(0);

  const view = useEditor((state) => state.view);
  const scrollTicks = useEditor((state) => state.scrollTicks);
  const pixelsPerTick = useEditor((state) => state.pixelsPerTick);

  // ⛔ Memoised, or the frame loop below re-registers every render — see
  // `PianoRoll`.
  const layout: RollLayout = useMemo(
    () => ({ rows: [], rowHeight: 1, scrollY: 0, scrollTicks, pixelsPerTick }),
    [scrollTicks, pixelsPerTick],
  );

  const lane = view?.ccLanes.find((each) => each.controller === controller);

  const frame = useCallback((): void => {
    const element = canvas.current;
    const holder = box.current;
    if (element === null || holder === null || view === undefined) return;
    const prepared = prepareCanvas(element, holder);
    if (prepared === null) return;
    const { ctx, width, height } = prepared;
    if (palette.current === null) palette.current = readPalette(holder);
    const colours = palette.current;

    ctx.clearRect(0, 0, width, height);
    ctx.fillStyle = colours.surface;
    ctx.fillRect(0, 0, width, height);
    ctx.fillStyle = colours.border;
    ctx.fillRect(GUTTER_WIDTH - 1, 0, 1, height);

    // ⚠ What is on screen is the committed lane with the drag painted over it,
    // so a sweep shows while it happens rather than on release.
    const merged = new Map<number, number>();
    for (const point of lane?.points ?? []) merged.set(point.tick, point.value);
    for (const [tick, value] of pending.current) merged.set(tick, value);

    const drawn = [...merged.entries()].sort((a, b) => a[0] - b[0]);
    if (drawn.length === 0) return;

    ctx.strokeStyle = colours.primary;
    ctx.lineWidth = 2;
    ctx.beginPath();
    drawn.forEach(([tick, value], at) => {
      const x = GUTTER_WIDTH + tickToX(tick, layout);
      const y = height - (Math.min(127, Math.max(0, value)) / 127) * (height - 4) - 2;
      if (at === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    });
    ctx.stroke();
  }, [view, lane, layout]);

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

  const paint = (event: React.PointerEvent<HTMLDivElement>): void => {
    const rect = event.currentTarget.getBoundingClientRect();
    const x = event.clientX - rect.left - GUTTER_WIDTH;
    if (x < 0) return;
    // ⚠ Quantised to `RESOLUTION`, so a slow sweep does not write a point per
    // pixel and blow past the model's own bound on a lane.
    const tick = Math.max(0, Math.round(xToTick(x, layout) / RESOLUTION) * RESOLUTION);
    const value = Math.min(
      127,
      Math.max(0, Math.round(((rect.height - (event.clientY - rect.top)) / rect.height) * 127)),
    );
    pending.current.set(tick, value);
    redraw((n) => n + 1);
  };

  const commit = (): void => {
    if (!dragging.current) return;
    dragging.current = false;
    const drawn = pending.current;
    pending.current = new Map();
    if (drawn.size === 0) return;

    const merged = new Map<number, number>();
    for (const point of lane?.points ?? []) merged.set(point.tick, point.value);
    for (const [tick, value] of drawn) merged.set(tick, value);
    const points: EditorCcPoint[] = [...merged.entries()]
      .sort((a, b) => a[0] - b[0])
      .map(([tick, value]) => ({ tick, value }));

    void editNotes((source) => ({ do: 'setCcLane', source, controller, points }));
  };

  return (
    <div className="wavelyne-roll-cc" data-testid={`roll-cc-${controller}`}>
      <div className="wavelyne-roll-cc-head">
        {/* ⚠ The number, plus a name for the two every producer knows. A
            table of 128 controller names would be 128 strings in eighteen
            catalogues for a list most of which nobody reads. */}
        <span className="wavelyne-roll-cc-name">{ccName(t, controller)}</span>
        {/* ⛔⛔ **IT IS NOT PLAYED, AND THE LANE SAYS SO.**

            ▶ Wiring review, 2026-09-17: a producer draws a mod-wheel curve
            here, it is committed through `setCcLane`, it is saved into the
            `.wavelyne`, it is projected back when the clip reopens — and **not
            one sample of audio changes**. `graph.rs` drops `Message::Control`
            outright, with its own note saying why: *"nothing downstream could
            act on one"*. `NoteMessage` has no variant for it and no device has
            a control to map it onto.

            ⛔ **Said rather than deleted.** Deleting the lane would destroy
            curves producers have already drawn, and this product already has
            the honest shape for a control whose half is unbuilt — the audio
            editor's *Stretch (not built yet)*, offered and disabled with a
            reason. The lane still edits, still saves, still reloads. What it
            does not do is pretend to be heard. */}
        <span
          className="wavelyne-field-description"
          data-testid={`roll-cc-unplayed-${controller}`}
        >
          {t('editor.ccNotPlayed')}
        </span>
        <button
          type="button"
          className="wavelyne-roll-button"
          data-testid={`roll-cc-clear-${controller}`}
          title={t('editor.clearLane')}
          onClick={() => {
            void removeCcLane(controller);
          }}
        >
          ×
        </button>
      </div>
      <div
        ref={box}
        className="wavelyne-roll-cc-surface"
        role="application"
        aria-label={t('editor.ccLane', { controller })}
        data-hint={t('hints.ccLane')}
        onPointerDown={(event) => {
          event.currentTarget.setPointerCapture(event.pointerId);
          dragging.current = true;
          paint(event);
        }}
        onPointerMove={(event) => {
          if (dragging.current) paint(event);
        }}
        onPointerUp={commit}
        onPointerCancel={() => {
          // ⛔ A cancelled sweep changes nothing.
          dragging.current = false;
          pending.current = new Map();
        }}
      >
        <canvas ref={canvas} className="wavelyne-roll-surface" />
      </div>
    </div>
  );
}
