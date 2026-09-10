/**
 * ⛔ **The velocity lane** — TASK-055, FR-021.
 *
 * One bar per note, at the note's own x, whose height is how hard it was
 * struck. Drag a bar to change it.
 *
 * ⛔ **It shares the roll's horizontal geometry and nothing else.** The same
 * `scrollTicks` and `pixelsPerTick`, so a bar sits under its note — a lane with
 * its own scroll would drift out of line the first time either was moved, and a
 * producer would be editing the velocity of a note they are not looking at.
 *
 * ⚠ **A drag is one operation.** Sweeping across twelve notes must be one press
 * of undo, not twelve — FR-021 again.
 */

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { prepareCanvas } from '../../arrangement/draw';
import { editNotes, useEditor } from '../../../state/editor';

import { readRollPalette, type RollPalette } from './draw';
import { GUTTER_WIDTH, tickToX, type RollLayout } from './layout';

/** The lane's height, in CSS pixels. ⚠ Tall enough that 1 and 127 differ. */
export const LANE_HEIGHT = 72;

/** How wide one velocity bar is drawn. */
const BAR_WIDTH = 4;

export function VelocityLane() {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<RollPalette | null>(null);
  /** ⛔ What a drag has changed so far, applied as ONE operation on release. */
  const pending = useRef(new Map<string, number>());
  const dragging = useRef(false);
  const [, redraw] = useState(0);

  const view = useEditor((state) => state.view);
  const selection = useEditor((state) => state.selection);
  const scrollTicks = useEditor((state) => state.scrollTicks);
  const pixelsPerTick = useEditor((state) => state.pixelsPerTick);

  // ⛔ Memoised for the reason the roll's is — see `PianoRoll`.
  const layout: RollLayout = useMemo(
    () => ({ rows: [], rowHeight: 1, scrollY: 0, scrollTicks, pixelsPerTick }),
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

    ctx.clearRect(0, 0, width, height);
    ctx.fillStyle = colours.surface;
    ctx.fillRect(0, 0, width, height);

    // ⚠ The gutter's width is left blank, so the lane lines up with the roll
    // above it rather than starting at the window's edge.
    ctx.fillStyle = colours.border;
    ctx.fillRect(GUTTER_WIDTH - 1, 0, 1, height);

    for (const note of view.notes) {
      const velocity = pending.current.get(note.id) ?? note.velocity;
      const x = GUTTER_WIDTH + tickToX(note.startTick, layout);
      if (x < GUTTER_WIDTH - BAR_WIDTH || x > width) continue;
      const tall = (Math.min(127, Math.max(1, velocity)) / 127) * (height - 4);
      ctx.fillStyle = selection.includes(note.id) ? colours.signal : colours.primary;
      ctx.fillRect(x, height - tall - 2, BAR_WIDTH, tall);
    }
  }, [view, selection, layout]);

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

  /** The velocity a y is worth. ⚠ Clamped: zero is a note nobody hears. */
  const velocityAt = (y: number, height: number): number =>
    Math.min(127, Math.max(1, Math.round(((height - y) / Math.max(1, height)) * 127)));

  const paint = (event: React.PointerEvent<HTMLDivElement>): void => {
    const rect = event.currentTarget.getBoundingClientRect();
    const x = event.clientX - rect.left - GUTTER_WIDTH;
    const velocity = velocityAt(event.clientY - rect.top, rect.height);

    for (const note of view.notes) {
      const at = tickToX(note.startTick, layout);
      if (x >= at - BAR_WIDTH && x <= at + BAR_WIDTH * 2) {
        pending.current.set(note.id, velocity);
      }
    }
    redraw((n) => n + 1);
  };

  const commit = (): void => {
    if (!dragging.current) return;
    dragging.current = false;
    const changed = [...pending.current.entries()];
    pending.current.clear();
    if (changed.length === 0) return;
    // ⛔ ONE operation for the whole sweep — FR-021.
    void editNotes((source) => ({
      do: 'setVelocities',
      source,
      velocities: changed.map(([note, velocity]) => ({ note, velocity })),
    }));
  };

  return (
    <div
      ref={box}
      className="wavelyne-roll-velocity"
      data-testid="roll-velocity-lane"
      role="application"
      aria-label={t('editor.velocity')}
      data-hint={t('hints.velocityLane')}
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
        pending.current.clear();
      }}
    >
      <canvas ref={canvas} className="wavelyne-roll-surface" />
    </div>
  );
}
