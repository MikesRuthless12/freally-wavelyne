/**
 * The ruler: bars, markers, the loop brace, the end of the timeline, and the
 * playhead's grabbable head.
 *
 * ⛔ **Click anywhere on it to locate, drag to scrub** — TASK-045A, owner's
 * requirement. The playhead follows playback and never predicts it: what is
 * drawn is the position the audio thread published, and a click asks the engine
 * to move rather than moving the drawing.
 *
 * ⛔ **The end of the timeline is dragged here.** The project's length is not
 * fixed at creation — the ruler grows as content is placed near its end, and a
 * producer can pull the end marker further out by hand, up to two hours. Past
 * that the drag stops and the reason is said out loud rather than the drop
 * being silently refused.
 *
 * ⚠ Canvas rather than DOM for the same reason the timeline is: at the smallest
 * zoom a two-hour project has thousands of bar lines in view, and each one as an
 * element is a layout pass.
 *
 * ⛔ **Hovering it — or dragging it — shows the stage at the tick under the
 * pointer** (Phase M3, TASK-372: Handscore's transport preview), while the
 * stage panel is open. ⚠ Not before: the ruler tracks the pointer only while a
 * stage stands (`stage/live.ts`), and never loads three to find out.
 */

import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ArrangementView } from '../../bindings/ArrangementView';
import { barsBetween, formatSeconds, signatureAt, ticksPerBar, ticksPerBeat } from '../../lib/bars';
import {
  SUBTICKS_PER_TICK,
  edit,
  gridAt,
  locateTick,
  setGestureInFlight,
  snapTick,
} from '../../state/arrangement';
import { usePaintGate, useFrameLoop } from '../../lib/paintGate';
import { playheadNow, useSnapshotAttr } from '../../state/meters';
import { useArrangement } from '../../state/seam';

import { StagePreview, type StagePreviewProps } from '../../stage/Preview';
import { useLiveStage } from '../../stage/live';

import { prepareCanvas, readPalette, type Palette } from './draw';
import { hexOf, tickToX, xToTick } from './layout';
import { RulerMenu, type RulerMenuTarget } from './RulerMenu';

/** ⛔ How near a right-click must fall to a marker to be about it (TASK-437S), in pixels. */
const MARKER_GRAB = 6;

/** How wide the end-marker handle is, in pixels. */
const END_GRAB = 10;

/** How tall the loop's connector is. */
const LOOP_BAR = 4;

/** How tall its handles are, and how wide their grab area is. */
const LOOP_HANDLE = 9;
const LOOP_GRAB = 5;

/**
 * ⛔ **The shortest a loop may be dragged to.**
 *
 * Owner's requirement: dragging one handle past the other *"must not invert the
 * loop — clamp at a one-bar minimum rather than letting `start` cross `end`"*.
 * ⚠ One bar of the metre in force where the handle is, not a fixed number of
 * ticks: a bar of 6/8 is not a bar of 4/4, and clamping to the wrong one is how
 * a loop ends up a beat short of what a producer dragged.
 */
function shortestLoop(view: ArrangementView, atTick: number): number {
  return Math.max(1, ticksPerBar(signatureAt(atTick, view.timeSigMap), view.ppq));
}

/**
 * What the pointer is in the middle of doing on the ruler.
 *
 * ⛔ **`loop-start`, `loop-end` and `loop-move` are three different controls
 * on one brace**, as the owner drew it: a handle moves its own end and leaves
 * the other, the connector moves both and keeps the length. `loop-draw` is the
 * old `Alt`-drag, which draws a new brace from nothing.
 */
type Gesture =
  | { kind: 'none' }
  | { kind: 'scrub' }
  // ⛔ `at` is where the pointer is NOW, in unsnapped ticks — IB5. The frame
  // reads it to draw the drag, and the release commits through the same
  // [[outcomeOf]], so what is drawn is what lands.
  | { kind: 'end'; at: number }
  | { kind: 'loop-draw'; from: number; at: number }
  | { kind: 'loop-start'; at: number }
  | { kind: 'loop-end'; at: number }
  | { kind: 'loop-move'; grabbedTick: number; start: number; end: number; at: number };

/**
 * ⛔ **Where a loop gesture leaves the brace.**
 *
 * ⛔ **The two ends can never cross.** Owner's requirement: dragging one
 * handle past the other *"must not invert the loop — clamp at a one-bar
 * minimum"*. Each handle is clamped against the room the other leaves, which
 * is the same rule the clip fades follow.
 */
function loopAfter(
  view: ArrangementView,
  g: Gesture,
  tick: number,
  span: { start: number; end: number },
): { start: number; end: number } | null {
  const snapped = Math.max(0, snapTick(tick));
  switch (g.kind) {
    case 'loop-start': {
      const shortest = shortestLoop(view, span.end);
      return { start: Math.min(snapped, Math.max(0, span.end - shortest)), end: span.end };
    }
    case 'loop-end': {
      const shortest = shortestLoop(view, span.start);
      return { start: span.start, end: Math.max(snapped, span.start + shortest) };
    }
    case 'loop-move': {
      // ⚠ Both ends by the same distance, so the length is untouched — and
      // stopped at zero rather than dragged off the front of the timeline.
      const moved = snapTick(g.start + (tick - g.grabbedTick));
      const start = Math.max(0, moved);
      return { start, end: start + (g.end - g.start) };
    }
    default:
      return null;
  }
}

/**
 * ⛔⛔ **WHAT A RULER DRAG WOULD LEAVE, WITH THE POINTER AT `tick`** — one
 * answer for the frame and the release (IB5).
 *
 * ▶ The loop handles, the connector and the end marker committed on release
 * and drew nothing while they moved: the brace stayed where it was until the
 * producer let go, so a loop was set by guessing. ⚠ The frame and `onPointerUp`
 * both call this, for the rule `Timeline`'s preview follows — a drag drawn one
 * way and committed another is a handle that lands somewhere it was not drawn.
 */
function outcomeOf(
  view: ArrangementView,
  g: Gesture,
  tick: number,
): { readonly loop?: { start: number; end: number }; readonly end?: number } | null {
  const snapped = Math.max(0, snapTick(tick));
  switch (g.kind) {
    case 'end':
      return { end: Math.max(1, snapped) };
    case 'loop-draw': {
      const start = Math.min(g.from, snapped);
      const end = Math.max(g.from, snapped);
      return end > start ? { loop: { start, end } } : null;
    }
    case 'loop-start':
    case 'loop-end':
    case 'loop-move': {
      const loop = loopAfter(view, g, tick, view.loopSpan);
      return loop === null ? null : { loop };
    }
    default:
      return null;
  }
}

export function Ruler() {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<Palette | null>(null);
  const gesture = useRef<Gesture>({ kind: 'none' });
  // ⛔ TASK-679D: the ruler paints when its picture changed — see the key in `frame`.
  const gate = usePaintGate();

  /**
   * ⛔⛔ **THE ONLY DOOR TO `gesture.current`, AND THIS SURFACE IS WHY THE DOOR
   * EXISTS.**
   *
   * ▶ Found by the adversarial review. Following the playhead was built against
   * the *timeline canvas's* gesture ref and knew nothing about this one — so
   * while a producer dragged a loop handle or the end-of-timeline marker during
   * playback, the view paged underneath them.
   *
   * ⛔ **And every commit below reads the scroll at the moment of RELEASE.**
   * `onPointerUp` converts the pointer through `xToTick(x, scrollTicks, …)`
   * using the subscribed `scrollTicks`, so a page that landed mid-drag put the
   * loop end — or `setLength`, the project's own length — 5.75 bars from where
   * the handle was let go, at the default zoom on a 1 200 px canvas. ⚠ The
   * scrub is worse still: it locates on every `pointermove`, so a page makes
   * the same screen x name a later tick, which pages again — the view and the
   * playhead running away together for as long as the pointer keeps moving.
   *
   * ⚠ **So the ref is never assigned directly below.** See the twin setter in
   * `Timeline`: a setter cannot be forgotten, a rule beside eight assignments
   * can.
   */
  const setGesture = (next: Gesture): void => {
    gesture.current = next;
    setGestureInFlight('ruler', next.kind !== 'none');
  };

  // ⚠ **Unmounted mid-drag still ends the gesture** — see `Timeline`'s twin.
  useEffect(
    () => () => {
      setGestureInFlight('ruler', false);
    },
    [],
  );

  const view = useArrangement((state) => state.view);
  const scrollTicks = useArrangement((state) => state.scrollTicks);
  const pixelsPerTick = useArrangement((state) => state.pixelsPerTick);
  // ⛔ The tick under the pointer, for the stage's preview (TASK-372) — kept only
  // while a stage stands to draw it, so a ruler with the stage closed re-renders
  // on no pointer move at all.
  const staged = useLiveStage((state) => state.stage !== null);
  const [hover, setHover] = useState<StagePreviewProps | null>(null);
  // ⛔ TASK-437S: what was right-clicked — a metre change, a marker's action.
  const [menu, setMenu] = useState<RulerMenuTarget | null>(null);
  const closeMenu = useCallback(() => {
    setMenu(null);
  }, []);
  // ⛔ **The playhead is never subscribed to here.** The canvas reads it inside
  // the frame (`playheadNow`), and the slider's `aria-valuenow` is written
  // straight from each snapshot. ⚠ A subscription re-rendered the whole ruler
  // sixty times a second while rolling — and when the playhead was a dependency
  // of `frame`, every snapshot also tore the `requestAnimationFrame` loop down
  // and registered a new one.
  useSnapshotAttr(box, 'aria-valuenow', (snapshot) =>
    String(Math.round(snapshot.transport.position / SUBTICKS_PER_TICK)),
  );
  // ⛔ CRA14: and what a screen reader SAYS is where the playhead is, in the
  // seconds Rust worked out over the tempo map — never the song's length.
  useSnapshotAttr(box, 'aria-valuetext', (snapshot) => formatSeconds(snapshot.transport.seconds));

  const frame = useCallback((): void => {
    const element = canvas.current;
    const holder = box.current;
    if (element === null || holder === null || view === undefined) return;
    // ⚠ Shared with the timeline's canvas — see `prepareCanvas`, which is
    // where the both-dimensions rule and the DPR clamp live.
    const prepared = prepareCanvas(element, holder);
    if (prepared === null) return;
    const { ctx, width, height } = prepared;
    if (palette.current === null) palette.current = readPalette(holder);
    const colours = palette.current;
    // ⛔ TASK-679D: the playhead and the drag, read once — the key and the paint
    // see the same values. ⚠ Everything else the paint reads is `frame`'s own.
    const g = gesture.current;
    const playhead = playheadNow();
    if (
      !gate.due([width, height, window.devicePixelRatio, colours, g, playhead?.position ?? null])
    ) {
      return;
    }

    ctx.clearRect(0, 0, width, height);
    ctx.fillStyle = colours.surface;
    ctx.fillRect(0, 0, width, height);

    const from = scrollTicks;
    const to = scrollTicks + width / pixelsPerTick;
    const bars = barsBetween(from, to, view.ppq, view.timeSigMap);

    // ⚠ Every bar line, but a number only where one will fit — a ruler of
    // overlapping numbers is less readable than a ruler of none.
    // ⛔ **A literal stack, because a canvas cannot resolve `var()`.** This
    // read `'10px var(--font-mono), monospace'`, which the 2D context parses as
    // a CSS font shorthand with no element to resolve custom properties
    // against — so the whole assignment failed to parse and was **silently
    // ignored**, leaving the context default. Every bar number and marker name
    // drew in the browser's sans-serif instead of the project's mono, in both
    // themes, which is why the ruler's numbers never matched the canvas's.
    // ⚠ `draw.ts` gets this right; the ruler was the copy that did not.
    ctx.font = '10px ui-monospace, SFMono-Regular, Menlo, Consolas, monospace';
    ctx.textBaseline = 'top';
    let lastLabel = -Infinity;
    for (const line of bars) {
      const x = Math.round(tickToX(line.tick, scrollTicks, pixelsPerTick));
      if (x < -2 || x > width) continue;
      ctx.fillStyle = colours.border;
      ctx.fillRect(x, height * 0.5, 1, height * 0.5);
      if (x - lastLabel < 34) continue;
      lastLabel = x;
      ctx.fillStyle = colours.textMuted;
      ctx.fillText(String(line.bar), x + 3, 3);
    }

    // ⛔ IB5: the drag in flight, drawn where it is. See [[outcomeOf]].
    const dragged = 'at' in g ? outcomeOf(view, g, g.at) : null;
    const loop = dragged?.loop ?? view.loopSpan;
    // ⚠ A brace being DRAWN is shown lit: the release turns it on.
    const lit = g.kind === 'loop-draw' ? true : view.loopSpan.enabled;

    // ⛔ **The loop brace: two handles joined by a connector**, as the owner
    // drew it (2026-08-26). The connector is a control in its own right — drag
    // it and the whole loop slides, keeping its length; drag a handle and only
    // that end moves. See `onPointerDown`.
    if (loop.end > loop.start) {
      const x0 = tickToX(loop.start, scrollTicks, pixelsPerTick);
      const x1 = tickToX(loop.end, scrollTicks, pixelsPerTick);
      // ⛔ **Lit, it is the lime — a lit run, the kit's one use of it. Off, it
      // is the green ink**, dimmed: the lime at 40 % on the light ground is all
      // but the ground itself, and the ink is the same lime in the dark theme.
      ctx.fillStyle = lit ? colours.primary : colours.primaryInk;
      // ⚠ Dimmed when off, because a brace a producer cannot see is one they
      // cannot grab — and it opens off.
      ctx.globalAlpha = lit ? 0.95 : 0.4;
      ctx.fillRect(x0, 0, Math.max(2, x1 - x0), LOOP_BAR);
      // ⚠ The handles are drawn TALLER than the connector, so the two targets
      // read apart at a glance rather than by trial.
      ctx.fillRect(x0, 0, LOOP_GRAB, LOOP_HANDLE);
      ctx.fillRect(x1 - LOOP_GRAB, 0, LOOP_GRAB, LOOP_HANDLE);
      ctx.globalAlpha = 1;
    }

    // ⛔ The metre changes mid-song (TASK-437S), each named where it starts.
    ctx.fillStyle = colours.textMuted;
    for (const mark of view.timeSigMap.slice(1)) {
      const x = Math.round(tickToX(mark.tick, scrollTicks, pixelsPerTick));
      if (x < -40 || x > width) continue;
      ctx.fillRect(x, height - 6, 1, 6);
      ctx.fillText(`${String(mark.numerator)}/${String(mark.denominator)}`, x + 3, height - 2);
    }

    // Markers.
    for (const marker of view.markers) {
      const x = Math.round(tickToX(marker.tick, scrollTicks, pixelsPerTick));
      if (x < -40 || x > width) continue;
      ctx.fillStyle = hexOf(marker.color);
      ctx.fillRect(x, 0, 2, height);
      ctx.fillText(marker.name, x + 4, height * 0.5);
    }

    // ⛔ The end of the timeline, and its handle — where the drag has it, while
    // one is in flight (IB5).
    const endTick = dragged?.end ?? Math.max(view.lengthTicks, view.contentEndTicks);
    const endX = Math.round(tickToX(endTick, scrollTicks, pixelsPerTick));
    if (endX >= -END_GRAB && endX <= width) {
      ctx.fillStyle = colours.textMuted;
      ctx.fillRect(endX - 1, 0, 2, height);
      ctx.beginPath();
      ctx.moveTo(endX - 1, 0);
      ctx.lineTo(endX - 1 - END_GRAB, 0);
      ctx.lineTo(endX - 1, END_GRAB);
      ctx.closePath();
      ctx.fill();
    }

    // ⛔ The playhead's head. `--color-signal`, reserved for exactly this.
    if (playhead !== null) {
      const x = Math.round(
        tickToX(playhead.position / SUBTICKS_PER_TICK, scrollTicks, pixelsPerTick),
      );
      if (x >= -8 && x <= width + 8) {
        ctx.fillStyle = colours.signal;
        ctx.fillRect(x, 0, 1, height);
        ctx.beginPath();
        ctx.moveTo(x - 5, 0);
        ctx.lineTo(x + 5, 0);
        ctx.lineTo(x, 9);
        ctx.closePath();
        ctx.fill();
      }
    }

    ctx.fillStyle = colours.border;
    ctx.fillRect(0, height - 1, width, 1);
  }, [view, scrollTicks, pixelsPerTick, gate]);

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

  const at = (event: React.MouseEvent<HTMLDivElement>): number => {
    const rect = event.currentTarget.getBoundingClientRect();
    return event.clientX - rect.left;
  };

  const onPointerDown = (event: React.PointerEvent<HTMLDivElement>): void => {
    // ⚠ The left button only: the right one is the ruler's menu (TASK-437S), never a locate.
    if (view === undefined || event.button !== 0) return;
    const x = at(event);
    event.currentTarget.setPointerCapture(event.pointerId);
    const tick = Math.max(0, xToTick(x, scrollTicks, pixelsPerTick));

    const endTick = Math.max(view.lengthTicks, view.contentEndTicks);
    const endX = tickToX(endTick, scrollTicks, pixelsPerTick);
    if (Math.abs(x - endX) <= END_GRAB) {
      // ⚠ `at` starts ON the marker rather than under the pointer: a press that
      // never moves must draw the marker exactly where it already is.
      setGesture({ kind: 'end', at: endTick });
      return;
    }

    // ⛔ **The brace's own controls, and they come before locating.**
    //
    // **Owner's drawing, 2026-08-26.** The connector joins the two handles and is
    // itself a control: drag it and the whole loop slides keeping its length;
    // drag a handle and only that end moves. ⚠ Only in the top strip, so the
    // rest of the ruler still scrubs — a producer clicking the bar numbers has
    // not asked to move a loop.
    const { start: loopStart, end: loopEnd, enabled } = view.loopSpan;
    const startX = tickToX(loopStart, scrollTicks, pixelsPerTick);
    const endLoopX = tickToX(loopEnd, scrollTicks, pixelsPerTick);
    const inStrip = event.nativeEvent.offsetY <= LOOP_HANDLE;

    if (inStrip && loopEnd > loopStart) {
      // ⛔ **`Ctrl`/`Cmd`+click toggles it on and off.** One control, toggling,
      // exactly like Record — and it is a project change, so it is one operation
      // and one undo press.
      if (event.ctrlKey || event.metaKey) {
        if (x >= startX - LOOP_GRAB && x <= endLoopX + LOOP_GRAB) {
          setGesture({ kind: 'none' });
          void edit({ do: 'setLoop', start: loopStart, end: loopEnd, enabled: !enabled });
          return;
        }
      }

      if (Math.abs(x - startX) <= LOOP_GRAB) {
        setGesture({ kind: 'loop-start', at: loopStart });
        return;
      }
      if (Math.abs(x - endLoopX) <= LOOP_GRAB) {
        setGesture({ kind: 'loop-end', at: loopEnd });
        return;
      }
      if (x > startX && x < endLoopX) {
        // ⚠ The tick the pointer grabbed, so the loop slides by how far the
        // pointer moved rather than snapping its start under the cursor.
        setGesture({
          kind: 'loop-move',
          grabbedTick: tick,
          start: loopStart,
          end: loopEnd,
          at: tick,
        });
        return;
      }
    }

    // ⚠ `Alt` draws a NEW brace rather than locating, which is where Live puts
    // it and what a producer's other hand is already on.
    if (event.altKey) {
      setGesture({ kind: 'loop-draw', from: snapTick(tick), at: tick });
      return;
    }
    setGesture({ kind: 'scrub' });
    void locateTick(tick);
  };

  // ⚠ The scrub acts while the pointer moves. The loop and end drags commit on
  // release — and until then the pointer's tick is kept on the gesture, for the
  // frame to draw the drag where it is (IB5).
  const onPointerMove = (event: React.PointerEvent<HTMLDivElement>): void => {
    const g = gesture.current;
    // ⛔ Hovered or dragged, the stage's preview follows the pointer (TASK-372).
    if (staged && view !== undefined) {
      const { left, right, bottom } = event.currentTarget.getBoundingClientRect();
      setHover({
        tick: Math.max(0, xToTick(at(event), scrollTicks, pixelsPerTick)),
        clientX: event.clientX,
        box: { left, right, bottom },
      });
    }
    if (view === undefined || g.kind === 'none') return;
    const tick = xToTick(at(event), scrollTicks, pixelsPerTick);
    if (g.kind === 'scrub') {
      void locateTick(Math.max(0, tick));
      return;
    }
    setGesture({ ...g, at: tick });
  };

  const onPointerUp = (event: React.PointerEvent<HTMLDivElement>): void => {
    const was = gesture.current;
    setGesture({ kind: 'none' });
    if (view === undefined || was.kind === 'none' || was.kind === 'scrub') return;
    // ⛔ The same [[outcomeOf]] the frame drew the drag with.
    const outcome = outcomeOf(view, was, xToTick(at(event), scrollTicks, pixelsPerTick));
    if (outcome === null) return;

    if (outcome.end !== undefined) {
      // ⛔ **Refused with a sentence past two hours**, not clamped silently —
      // the model decides, and `state/arrangement` keeps the reason.
      void edit({ do: 'setLength', ticks: outcome.end });
      return;
    }

    const span = outcome.loop;
    if (span === undefined) return;
    if (was.kind === 'loop-draw') {
      void edit({ do: 'setLoop', start: span.start, end: span.end, enabled: true });
      return;
    }
    if (span.start === view.loopSpan.start && span.end === view.loopSpan.end) return;
    // ⚠ **One operation for the whole drag**, like every other drag in the
    // arrangement — and it leaves the brace's on/off exactly as it found it.
    void edit({
      do: 'setLoop',
      start: span.start,
      end: span.end,
      enabled: view.loopSpan.enabled,
    });
  };

  /**
   * ⛔⛔ **A CANCELLED DRAG IS ABANDONED, NOT COMMITTED** — IB2.
   *
   * ▶ This was `onPointerUp`, so a loop handle or the end marker the operating
   * system took away — a touch turning into a scroll, a window losing capture —
   * was committed wherever it happened to be. ⚠ Nothing is sent: the gesture is
   * dropped and the capture handed back.
   */
  const onPointerCancel = (event: React.PointerEvent<HTMLDivElement>): void => {
    setGesture({ kind: 'none' });
    const element = event.currentTarget;
    if (element.hasPointerCapture(event.pointerId)) {
      element.releasePointerCapture(event.pointerId);
    }
  };

  /**
   * ⛔⛔ **THE SLIDER ANSWERS ITS OWN KEYS** — CRA8.
   *
   * ▶ The ruler is a focusable `role="slider"` and had no key handler at all, so
   * an arrow pressed on it fell through to the window's shortcuts and nudged the
   * clips selected in the arrangement — a keyboard user moving the playhead
   * moved their music instead. ⚠ **The arrows step the playhead to the next or
   * previous line of the grid in force**, a beat when the snap is off; `Home`
   * and `End` go to the start and the end of the timeline, as on any slider.
   * ⛔ `stopPropagation`, so the window's dispatcher never sees a key this
   * control took.
   */
  const onKeyDown = (event: React.KeyboardEvent<HTMLDivElement>): void => {
    if (view === undefined) return;
    const now = playheadNow();
    const here = now === null ? 0 : now.position / SUBTICKS_PER_TICK;
    const { grid, from } = gridAt(here);
    const step =
      grid > 0 ? grid : Math.max(1, ticksPerBeat(signatureAt(here, view.timeSigMap), view.ppq));
    const origin = grid > 0 ? from : 0;
    // ⚠ The line at or before the playhead — so → always lands on the NEXT line
    // and ← on the previous one, from on a line or between two.
    const below = origin + Math.floor((here - origin) / step) * step;
    let target: number;
    switch (event.key) {
      case 'ArrowRight':
      case 'ArrowUp':
        target = below + step;
        break;
      case 'ArrowLeft':
      case 'ArrowDown':
        target = below < here ? below : below - step;
        break;
      case 'Home':
        target = 0;
        break;
      case 'End':
        target = Math.max(view.lengthTicks, view.contentEndTicks);
        break;
      default:
        return;
    }
    event.preventDefault();
    event.stopPropagation();
    void locateTick(Math.max(0, target));
  };

  /**
   * ⛔⛔ **A RIGHT-CLICK OPENS THE RULER'S MENU** — TASK-437S: a metre change from the bar under
   * the pointer, and the action of a marker under it. ⚠ The bar line at or before the pointer,
   * counted through the map, so a change lands on a line the producer can see.
   */
  const onContextMenu = (event: React.MouseEvent<HTMLDivElement>): void => {
    event.preventDefault();
    if (view === undefined) return;
    const x = at(event);
    const tick = Math.max(0, xToTick(x, scrollTicks, pixelsPerTick));
    const line = barsBetween(0, tick + 1, view.ppq, view.timeSigMap).at(-1) ?? { tick: 0, bar: 1 };
    const marker = view.markers.find(
      (each) => Math.abs(tickToX(each.tick, scrollTicks, pixelsPerTick) - x) <= MARKER_GRAB,
    );
    setMenu({
      x: event.clientX,
      y: event.clientY,
      tick: line.tick,
      bar: line.bar,
      changeHere: line.tick > 0 && view.timeSigMap.some((mark) => mark.tick === line.tick),
      marker,
    });
  };

  return (
    <div
      ref={box}
      className="wavelyne-arr-ruler"
      data-testid="arrangement-ruler"
      role="slider"
      tabIndex={0}
      aria-label={t('arrangement.ruler')}
      aria-valuemin={0}
      // ⚠ Zero until the first snapshot; `useSnapshotAttr` writes it after that.
      aria-valuenow={0}
      aria-valuemax={view === undefined ? 0 : Math.max(view.lengthTicks, view.contentEndTicks)}
      // ⛔ CRA14: where the PLAYHEAD is, in seconds — written from each snapshot
      // beside `aria-valuenow`. ▶ It read the song's length, so a screen reader
      // heard "five minutes" wherever the slider was. ⚠ A constant here, so
      // React writes it once and never over the snapshot's value.
      aria-valuetext={formatSeconds(0)}
      data-hint={t('hints.ruler')}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerCancel}
      onPointerLeave={() => {
        setHover(null);
      }}
      onKeyDown={onKeyDown}
      onContextMenu={onContextMenu}
    >
      <canvas ref={canvas} className="wavelyne-arr-surface" />
      {staged && hover !== null && <StagePreview {...hover} />}
      <RulerMenu target={menu} onClose={closeMenu} />
    </div>
  );
}
