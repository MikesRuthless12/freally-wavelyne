/**
 * ⛔⛔ **ONE BAR PER NOTE, FOR WHICHEVER OF A NOTE'S NUMBERS IS BEING DRAWN** —
 * TASK-055, FR-021, and B5-2/B5-3.
 *
 * ⛔ **Authored once, for three lanes.** Velocity has had a lane since Phase 5;
 * B5-2's *chance* and B5-3's *velocity deviation* are the same surface with a
 * different number in it. ▶ Three copies of this file would be three places to
 * fix the next time a drag has to become one operation, and this project has
 * already paid for that lesson under `[[lesson-two-constants-one-name]]`.
 *
 * ⛔ **It shares the roll's horizontal geometry and nothing else.** The same
 * `scrollTicks` and `pixelsPerTick`, so a bar sits under its note — a lane with
 * its own scroll would drift out of line the first time either was moved, and a
 * producer would be editing a note they are not looking at.
 *
 * ⚠ **A drag is one operation.** Sweeping across twelve notes must be one press
 * of undo, not twelve — FR-021 again, and it is why nothing is sent until the
 * pointer comes up.
 */

import { useCallback, useEffect, useMemo, useRef } from 'react';

import type { EditorNote } from '../../../bindings/EditorNote';

import { prepareCanvas } from '../../arrangement/draw';
import { canvasInk, readInks, type CanvasInks } from '../../../plot-kit/core/plot';
import { usePaintGate, useFrameLoop } from '../../../lib/paintGate';
import { useEditor } from '../../../state/editor';

import { readRollPalette, type RollPalette } from './draw';
import { previewNotes } from './preview';
import { GUTTER_WIDTH, tickToX, type TimeAxis } from './layout';

/** How wide one bar is drawn. */
const BAR_WIDTH = 4;

/** What one lane draws and edits. */
export interface NoteLaneProps {
  /** Which of the note's numbers this lane shows. */
  readonly read: (note: EditorNote) => number;
  /**
   * The smallest value the lane can set.
   *
   * ⛔ **One for velocity, zero for the other two**, and the difference is not
   * cosmetic: a velocity of zero is a note-OFF, which is a deletion rather than
   * a quiet note, while a chance of zero is a note that never plays and a
   * deviation of zero is a note that does not wander. ⚠ Passing the wrong floor
   * here would make one of those three impossible to ask for.
   */
  readonly min: number;
  /** The largest. ⚠ 127 for the two velocities, 100 for a percentage. */
  readonly max: number;
  /** Sends the whole sweep as ONE operation. */
  readonly commit: (changed: readonly (readonly [string, number])[]) => void;
  /** For the tests, and what tells the three lanes apart on the page. */
  readonly testId: string;
  /** What a screen reader calls it. */
  readonly label: string;
  /** The hint strip's sentence. */
  readonly hint: string;
}

export function NoteLane({ read, min, max, commit, testId, label, hint }: NoteLaneProps) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<RollPalette | null>(null);
  /** The fleet pen's colours (`plot.css`), read with the palette and again on a theme change. */
  const pen = useRef<CanvasInks | null>(null);
  /** ⛔ What a drag has changed so far, applied as ONE operation on release. */
  const pending = useRef(new Map<string, number>());
  const dragging = useRef(false);
  // ⛔ TASK-679D: the lane paints when its picture changed — see the key in `frame`.
  const gate = usePaintGate();

  const view = useEditor((state) => state.view);
  const selection = useEditor((state) => state.selection);
  const scrollTicks = useEditor((state) => state.scrollTicks);
  const pixelsPerTick = useEditor((state) => state.pixelsPerTick);

  // ⚠ **A `Set`, not `Array.includes` per note per frame.** ▶ This loop runs at
  // 60 fps over up to `MAX_NOTES` notes, and with all three lanes open that was
  // three linear scans of the selection per note per frame.
  const chosen = useMemo(() => new Set(selection), [selection]);

  // ⛔ Memoised for the reason the roll's is — see `PianoRoll`.
  const layout: TimeAxis = useMemo(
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
    if (palette.current === null) {
      palette.current = readRollPalette(holder);
      pen.current = readInks(holder);
    }
    const inks = pen.current ?? readInks(holder);
    const colours = palette.current;
    // ⛔ TASK-679D: painted only when the picture changed. ⚠ The notes in flight are the
    // roll's (`preview.ts`) and the pending bars move only under a pointer, which the gate
    // hears: what this lane draws can change in no other way between two renders.
    const notes = previewNotes(view.notes);
    if (!gate.due([width, height, window.devicePixelRatio, colours, notes])) return;

    ctx.clearRect(0, 0, width, height);
    ctx.fillStyle = colours.surface;
    ctx.fillRect(0, 0, width, height);

    // ⚠ The gutter's width is left blank, so the lane lines up with the roll
    // above it rather than starting at the window's edge.
    ctx.fillStyle = colours.border;
    ctx.fillRect(GUTTER_WIDTH - 1, 0, 1, height);

    // ⛔ TASK-437E (the owner: *"the velocity for that note should follow where the note is
    // dragged to"*): the bars of the notes in flight, where the notes are going.
    // ⛔ TASK-437R: a lane either side of zero (pan, fine pitch) draws from its middle line.
    const bipolar = min < 0;
    if (bipolar) {
      ctx.fillStyle = colours.border;
      ctx.fillRect(GUTTER_WIDTH, Math.round(height / 2), width - GUTTER_WIDTH, 1);
    }
    // ⛔ TASK-679I (the fleet display): **each bar filled with light**, never a flat block: the
    // pen's ink by level (strong at the lane's top, gone by its foot; from the middle line out,
    // both ways, on a lane either side of zero), so a bar's tone says how high it reaches, and a
    // crisp lit cap at its value. ⚠ A chosen note keeps the selection's colour, as light too.
    const lightOf = (accent: string): CanvasGradient =>
      bipolar
        ? canvasInk(ctx, accent, 'swing', 0, height, height / 2)
        : canvasInk(ctx, accent, 'body', 0, height);
    const light = lightOf(inks.accent);
    const lightChosen = lightOf(colours.signal);
    for (const note of notes) {
      const x = GUTTER_WIDTH + tickToX(note.startTick, layout);
      if (x < GUTTER_WIDTH - BAR_WIDTH || x > width) continue;
      const value = Math.min(max, Math.max(min, pending.current.get(note.id) ?? read(note)));
      const picked = chosen.has(note.id);
      const cap = picked ? colours.signal : inks.accent;
      if (bipolar) {
        const middle = height / 2;
        const reach = (value / Math.max(max, -min)) * (middle - 2);
        // ⚠ One pixel at the middle for a centred note, as a zero bar draws below.
        ctx.fillStyle = picked ? lightChosen : light;
        ctx.fillRect(x, middle - Math.max(0, reach), BAR_WIDTH, Math.max(1, Math.abs(reach)));
        ctx.fillStyle = cap;
        ctx.fillRect(x, Math.round(middle - reach - (reach > 0 ? 0 : 1)), BAR_WIDTH, 1);
        continue;
      }
      const tall = (value / max) * (height - 4);
      // ⚠ **A zero-valued bar still draws one pixel.** A chance of 0 or a
      // deviation of 0 is a real setting, and a lane that drew nothing for it
      // would be indistinguishable from a lane with no note there at all.
      const top = height - Math.max(1, tall) - 2;
      ctx.fillStyle = picked ? lightChosen : light;
      ctx.fillRect(x, top, BAR_WIDTH, Math.max(1, tall));
      ctx.fillStyle = cap;
      ctx.fillRect(x, Math.round(top), BAR_WIDTH, 1);
    }
    // ⛔ **`read`, `min` and `max` are NOT dependencies.** ▶ Each lane passes
    // `read` as an inline arrow, so it is a new identity on every render — and
    // listing it here rebuilt `frame`, which tore down and re-registered the
    // animation loop sixty times a second. That is the defect Phase Gate 4
    // found in four places at once, reintroduced. ⚠ They are constant for the
    // life of a lane, so a stale closure over them cannot be wrong.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view, chosen, layout, gate]);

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

  if (view === undefined) return null;

  /**
   * The value a y is worth, in this lane's own range. ⛔ TASK-437R: a lane either side of
   * zero runs from its floor at the bottom to its top at the top, zero in the middle.
   */
  const valueAt = (y: number, height: number): number => {
    const share = (height - y) / Math.max(1, height);
    const raw = min < 0 ? min + share * (max - min) : share * max;
    return Math.min(max, Math.max(min, Math.round(raw)));
  };

  const paint = (event: React.PointerEvent<HTMLDivElement>): void => {
    const rect = event.currentTarget.getBoundingClientRect();
    const x = event.clientX - rect.left - GUTTER_WIDTH;
    const value = valueAt(event.clientY - rect.top, rect.height);

    for (const note of view.notes) {
      const at = tickToX(note.startTick, layout);
      if (x >= at - BAR_WIDTH && x <= at + BAR_WIDTH * 2) {
        pending.current.set(note.id, value);
      }
    }
  };

  const release = (): void => {
    if (!dragging.current) return;
    dragging.current = false;
    const changed = [...pending.current.entries()];
    pending.current.clear();
    if (changed.length === 0) return;
    // ⛔ ONE operation for the whole sweep — FR-021.
    commit(changed);
  };

  return (
    <div
      ref={box}
      // ⚠ **One class for all three lanes**, not a prop: they are the same
      // surface and the stylesheet defines exactly this one. `data-testid` is
      // what tells them apart.
      className="wavelyne-roll-velocity"
      data-testid={testId}
      role="application"
      aria-label={label}
      data-hint={hint}
      onPointerDown={(event) => {
        event.currentTarget.setPointerCapture(event.pointerId);
        dragging.current = true;
        paint(event);
      }}
      onPointerMove={(event) => {
        if (dragging.current) paint(event);
      }}
      onPointerUp={release}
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
