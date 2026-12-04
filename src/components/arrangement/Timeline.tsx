/**
 * The arrangement canvas — the grid, the clips, the playhead, and every gesture
 * that lands on them.
 *
 * ⛔ **One canvas and one `requestAnimationFrame` loop.** Two thousand clips as
 * DOM nodes is a layout pass no browser does in a frame; and the playhead has to
 * move at 60 fps while it happens. See `draw.ts`.
 *
 * ⛔ **Every gesture ends in ONE operation**, however many clips it moved.
 * Dragging eight clips and undoing it must take one press — `op::Operation`'s
 * note on granularity is a product decision, not an implementation detail. So a
 * drag mutates *nothing* until the pointer comes up: what moves during the drag
 * is a local preview, and the commit happens once.
 *
 * ⚠ **The preview is the same arithmetic the commit uses.** A preview computed
 * one way and a commit computed another is how a clip lands a tick from where
 * it was dropped, which is the bug producers describe as "it snaps somewhere
 * else".
 */

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import { barsBetween, signatureAt, snapDown, ticksPerBeat } from '../../lib/bars';
import {
  SUBTICKS_PER_TICK,
  gridAt,
  edit,
  dropFiles,
  keepPlayheadInView,
  landOnEvents,
  locateTick,
  reloadClips,
  selectClips,
  setCanvasWidth,
  setGestureInFlight,
  snapTick,
  toggleClip,
  type Tool,
} from '../../state/arrangement';
import { auditionClip, isGrouped, stopAudition } from '../../state/arrange';
import { angleOf, crossfadeMs, planCut } from '../editors/blade/stroke';
import { afterMarquee } from '../editors/gestures';
import { openEditorFor } from '../editors/routing';
import { showPanel } from '../../state/layout';
import { playheadNow } from '../../state/meters';
import { dismissDrop, dragNow, takeDrop } from '../../state/drop';
import { liveTake, liveTakeSerial, watchLiveTake } from '../../state/takeScope';
import { selectStrip } from '../../state/mixer';
import { usePatternRack } from '../../state/patternrack';
import { useArrangement, useMixer, useProject } from '../../state/seam';
import { useTransport } from '../../state/transport';
import {
  currentItem,
  followClip,
  followPicks,
  paintAt,
  refreshPalette,
  strokeStarts,
  whyNot,
} from '../../state/picker';

import { usePaintGate, useFrameLoop } from '../../lib/paintGate';
import { THRESHOLD_PX } from '../../lib/pointerDrag';
import { useWheel } from '../../lib/useWheel';

import { paint, prepareCanvas, readPalette, type Frame, type Palette } from './draw';
import { ClipMenu, type ClipMenuTarget } from './ClipMenu';
import { dropLanding, type DragAt, type DropLanding } from './dropTarget';
import { wheelTheArrangement } from './wheel';
import {
  clipsInMarquee,
  fadeInAfter,
  fadeOutAfter,
  hitTest,
  landedTick,
  rowAt,
  rowsIn,
  rowsOf,
  tickToX,
  xToTick,
  type Hit,
  type Row,
} from './layout';

/** What the pointer is in the middle of doing. */
type Gesture =
  | { kind: 'none' }
  | { kind: 'marquee'; x0: number; y0: number; x1: number; y1: number }
  | { kind: 'scrub' }
  // ⛔ **THE CUT** — TASK-061, FR-020. A stroke at any angle, splitting every
  // clip it crosses, with the angle setting the crossfade. One undo step.
  | { kind: 'blade'; x0: number; y0: number; x1: number; y1: number }
  // ⛔ **THE PENCIL** — owner instruction, 2026-08-29. A drag across empty
  // ground on an audio track, which becomes the blank clip a take is recorded
  // into and the punch range the recorder may not write past.
  | { kind: 'draw'; x0: number; y0: number; x1: number; row: Row }
  // ⛔ **THE PAINT** — TASK-437O. The picker's current entry, copied end to end
  // from the press towards the pointer; `starts` is what the release commits.
  // ⛔ `single` (TASK-901): the Draw tool's — one copy, which follows the pointer
  // along the lane until it is let go (FL's draw); the Paint tool's is a stroke.
  | { kind: 'paint'; row: Row; anchor: number; starts: readonly number[]; single: boolean }
  // ⛔ **THE SWEEP** — TASK-437O/437Q. A right-drag with the paint tool, or any
  // drag with the erase tool, takes away every clip it crosses; the mute tool
  // mutes them (or unmutes, the opposite of the first it touched). One edit.
  // ⛔ `origin` (TASK-903): where an ERASE sweep began — `ids` is the span from
  // there to the pointer, worked out again at every move (see `sweptTo`). The
  // mute stroke has none: it is still the trail it was.
  | {
      kind: 'sweep';
      mode: 'erase' | 'mute';
      ids: readonly string[];
      muted: boolean;
      origin: SweepOrigin | null;
    }
  // ⛔ **SLIP** — TASK-437Q. The content slides inside the clip, its edges held.
  | { kind: 'slip'; clip: ArrangementClip; fromTick: number; deltaTicks: number }
  // ⛔ **AUDITION** — TASK-437S (FL's playback tool): the pressed clip sounds until the release.
  | { kind: 'audition' }
  | {
      // ⛔ TASK-437S: `ripple-*` is the slip tool on an edge, `stretch-*` an Alt-dragged one.
      kind:
        | 'move'
        | 'copy'
        | 'trim-start'
        | 'trim-end'
        | 'fade-in'
        | 'fade-out'
        | 'ripple-start'
        | 'ripple-end'
        | 'stretch-start'
        | 'stretch-end';
      hit: Hit;
      /** Where the pointer went down, in ticks. */
      fromTick: number;
      /** How far it has moved since, in ticks, already snapped. */
      deltaTicks: number;
      /** Which row it is over now, for a cross-track move. */
      row: Row;
    };

/**
 * ⛔ **Whether a gesture moves, copies, trims or fades clips that exist** — the
 * only kinds that have a preview to compute.
 *
 * ⚠ **The pencil is not one, because it moves nothing.** A gesture that draws a
 * NEW span leaves every existing clip exactly where it is, so there is no
 * preview to compute — the in-flight rectangle is painted by `frame`, beside the
 * marquee's, rather than by pretending a clip moved.
 */
function movesClips(g: Gesture): g is Extract<Gesture, { hit: Hit }> {
  return (
    g.kind !== 'none' &&
    g.kind !== 'marquee' &&
    g.kind !== 'scrub' &&
    g.kind !== 'blade' &&
    g.kind !== 'draw' &&
    g.kind !== 'paint' &&
    g.kind !== 'sweep' &&
    g.kind !== 'slip' &&
    g.kind !== 'audition'
  );
}

/**
 * ⛔⛔ **WHICH CLIPS A GESTURE MOVES — ONE ANSWER FOR THE PREVIEW AND THE
 * RELEASE** (CRA2, CRA12).
 *
 * ▶ Two defects, one cause: the preview and the commit each worked this out for
 * themselves. The preview trimmed and faded the whole selection while the
 * release edited only the grabbed clip, and a clip `Shift`-toggled OUT of the
 * selection and dragged previewed the selection moving with it. The commit, for
 * its part, mapped the selection's ids through the LOADED clips — so a selected
 * clip scrolled outside the window was not found and was sent to
 * `max(0, delta)` on the grabbed clip's track.
 *
 * - **A trim or a fade edits the grabbed clip alone**, as it always committed.
 * - **A move or a copy takes the selection** when the grabbed clip is in it —
 *   and ⛔ **only the selected clips this window has loaded**, the rule
 *   `loadedAndSelected` already follows for the keyboard's nudge and duplicate.
 *   A clip the page cannot see is a clip it does not know the start of.
 */
function movingOf(
  g: Extract<Gesture, { hit: Hit }>,
  selected: ReadonlySet<string>,
  clips: readonly ArrangementClip[],
): readonly ArrangementClip[] {
  const grabbed = g.hit.clip;
  const whole = (g.kind === 'move' || g.kind === 'copy') && selected.has(grabbed.id);
  if (!whole) return [clips.find((clip) => clip.id === grabbed.id) ?? grabbed];
  const chosen = clips.filter((clip) => selected.has(clip.id));
  // ⚠ The grabbed clip was hit, so it was loaded — unless a reload landed
  // mid-drag. It moves either way; it is the one under the producer's hand.
  return chosen.some((clip) => clip.id === grabbed.id) ? chosen : [...chosen, grabbed];
}

/**
 * ⛔ **The preview.** A drag shows what it would do and commits once.
 *
 * ⚠ Computed from the same snapped delta the commit will use, so the clip
 * lands exactly where it was drawn — see `layout.landedTick`. ⛔ And applied to
 * exactly the clips in `moving`, which is [[movingOf]]'s answer — the one the
 * release commits through (CRA12).
 *
 * ⚠ **A module function, not a callback.** It reads nothing but its arguments,
 * so the frame loop has nothing to list for it and nothing to go stale.
 */
function previewed(
  g: Extract<Gesture, { hit: Hit }>,
  clip: ArrangementClip,
  moving: ReadonlySet<string>,
): ArrangementClip {
  if (!moving.has(clip.id)) return clip;
  switch (g.kind) {
    case 'move':
    case 'copy':
      return {
        ...clip,
        startTick: Math.max(0, clip.startTick + g.deltaTicks),
        // ⚠ Only the clip actually under the cursor changes track. Moving a
        // whole selection between tracks needs a per-clip offset, which is
        // TASK-054's shared gesture layer; until then the rest keep their row
        // rather than all collapsing onto one.
        trackId: clip.id === g.hit.clip.id ? g.row.track.id : clip.trackId,
      };
    case 'trim-start':
      // ⛔ CRA6: clamped at the start of the material, as the commit is.
      return { ...clip, ...trimmedStart(clip, g.deltaTicks) };
    case 'trim-end':
      return { ...clip, lengthTicks: Math.max(1, clip.lengthTicks + g.deltaTicks) };
    case 'fade-in':
      return { ...clip, fadeInTicks: fadeInAfter(clip, g.deltaTicks) };
    case 'fade-out':
      return { ...clip, fadeOutTicks: fadeOutAfter(clip, g.deltaTicks) };
    case 'ripple-start':
    case 'ripple-end':
      return { ...clip, ...rippled(clip, g.kind, g.deltaTicks) };
    case 'stretch-start':
    case 'stretch-end':
      return { ...clip, ...stretched(clip, g.kind, g.deltaTicks) };
  }
}

/**
 * ⛔⛔ **RIPPLE: ONE EDGE MOVES, THE MATERIAL AT IT IS KEPT, THE CONTENT SLIPS AT THE OTHER** —
 * TASK-437S (FL Studio's slip tool on an edge, by function). The start moved keeps the offset
 * (the content moves with the start, the end cuts or reveals); the end moved moves the offset
 * with it (the content moves with the end), ⚠ never before the start of the material. The
 * preview and the commit both call this.
 */
function rippled(
  clip: ArrangementClip,
  kind: 'ripple-start' | 'ripple-end',
  deltaTicks: number,
): Pick<ArrangementClip, 'startTick' | 'lengthTicks' | 'contentOffsetTicks'> {
  if (kind === 'ripple-start') {
    return { ...startMoved(clip, deltaTicks), contentOffsetTicks: clip.contentOffsetTicks };
  }
  const delta = Math.max(1 - clip.lengthTicks, Math.min(deltaTicks, clip.contentOffsetTicks));
  return {
    startTick: clip.startTick,
    lengthTicks: clip.lengthTicks + delta,
    contentOffsetTicks: clip.contentOffsetTicks - delta,
  };
}

/**
 * ⛔ **The span a stretched clip is given** (TASK-437S): the dragged edge moves, the other holds;
 * the material is fitted to it by Rust's warp (`ArrangementEdit::StretchClip`).
 */
function stretched(
  clip: ArrangementClip,
  kind: 'stretch-start' | 'stretch-end',
  deltaTicks: number,
): Pick<ArrangementClip, 'startTick' | 'lengthTicks'> {
  if (kind === 'stretch-end') {
    return { startTick: clip.startTick, lengthTicks: Math.max(1, clip.lengthTicks + deltaTicks) };
  }
  return startMoved(clip, deltaTicks);
}

/**
 * The span a clip has with its start moved by `deltaTicks` and its end held — never before the
 * timeline's start, never past its own end (a tick of it is always left).
 */
function startMoved(
  clip: ArrangementClip,
  deltaTicks: number,
): Pick<ArrangementClip, 'startTick' | 'lengthTicks'> {
  const delta = Math.max(-clip.startTick, Math.min(deltaTicks, clip.lengthTicks - 1));
  return { startTick: clip.startTick + delta, lengthTicks: clip.lengthTicks - delta };
}

/**
 * ⛔⛔ **A TRIM FROM THE LEFT, CLAMPED TO THE MATERIAL** — CRA6.
 *
 * ▶ The left edge stopped only at tick zero, so dragging it further than the
 * clip's content offset grew the clip over audio that is not there: the offset
 * clamped at zero while the start kept going, and the audio slid early by the
 * difference. ⚠ **One delta for all three numbers**, clamped by the offset, by
 * the start of the timeline and by the clip's own length — so the start, the
 * length and the offset can never disagree. The preview and the commit both
 * call this.
 */
function trimmedStart(
  clip: ArrangementClip,
  deltaTicks: number,
): Pick<ArrangementClip, 'startTick' | 'lengthTicks' | 'contentOffsetTicks'> {
  const delta = Math.max(
    -clip.contentOffsetTicks,
    -clip.startTick,
    Math.min(deltaTicks, clip.lengthTicks - 1),
  );
  return {
    startTick: clip.startTick + delta,
    lengthTicks: clip.lengthTicks - delta,
    contentOffsetTicks: clip.contentOffsetTicks + delta,
  };
}

/**
 * ⛔ **What a sweep or a slip shows while the hand is down** — the clips it has
 * crossed gone (erase) or muted the way the release will leave them (mute), or
 * the slipped clip's content moved. ⚠ The release commits exactly this.
 */
function swept(
  g: Extract<Gesture, { kind: 'sweep' | 'slip' }>,
  clips: readonly ArrangementClip[],
): readonly ArrangementClip[] {
  if (g.kind === 'slip') {
    return clips.map((clip) =>
      clip.id === g.clip.id ? { ...clip, contentOffsetTicks: slipped(g.clip, g.deltaTicks) } : clip,
    );
  }
  const crossed = new Set(g.ids);
  return g.mode === 'erase'
    ? clips.filter((clip) => !crossed.has(clip.id))
    : clips.map((clip) => (crossed.has(clip.id) ? { ...clip, muted: g.muted } : clip));
}

/** ⛔ Where a slip leaves the content: dragged right, the content moves right. */
function slipped(clip: ArrangementClip, deltaTicks: number): number {
  return Math.max(0, clip.contentOffsetTicks - deltaTicks);
}

/**
 * ⛔ **The lanes a paint stroke lands on**: the pressed one, or — for a Pattern
 * Rack pattern — every row's own track (TASK-437O).
 */
function strokeRows(row: Row, rows: readonly Row[]): readonly Row[] {
  const item = currentItem();
  if (item?.kind !== 'rack') return [row];
  const tracks = new Set(item.tracks);
  return rows.filter((each) => tracks.has(each.track.id));
}

/** The copies a paint stroke would place, as canvas rectangles. */
function ghostsOf(
  g: Extract<Gesture, { kind: 'paint' }>,
  rows: readonly Row[],
  scrollTicks: number,
  scrollY: number,
  pixelsPerTick: number,
): { x0: number; x1: number; top: number; height: number }[] {
  const length = currentItem()?.lengthTicks ?? 0;
  return strokeRows(g.row, rows).flatMap((row) =>
    g.starts.map((start) => ({
      x0: (start - scrollTicks) * pixelsPerTick,
      x1: (start + length - scrollTicks) * pixelsPerTick,
      top: row.top - scrollY,
      height: row.height,
    })),
  );
}

/**
 * ⚠ The spans already taken on the lanes a stroke lands on, so it paints
 * around them (`strokeStarts`). The main lane only: an alternate take is not
 * in the way of a new part.
 */
function takenOn(lanes: readonly Row[], clips: readonly ArrangementClip[]): [number, number][] {
  const tracks = new Set(lanes.map((row) => row.track.id));
  return clips
    .filter((clip) => tracks.has(clip.trackId) && clip.takeLane === 0)
    .map((clip) => [clip.startTick, clip.startTick + clip.lengthTicks]);
}

/**
 * ⛔ **How far a drag moves with the *events* snap** (TASK-437S): a move lands its start or its
 * end on another clip's edge, a trim its own edge — or `undefined`, and the grid decides.
 */
function eventsDelta(
  g: Extract<Gesture, { hit: Hit }>,
  nowTick: number,
  moving: ReadonlySet<string>,
): number | undefined {
  const clip = g.hit.clip;
  const travel = nowTick - g.fromTick;
  const end = clip.startTick + clip.lengthTicks;
  switch (g.kind) {
    case 'move':
    case 'copy': {
      const at = landOnEvents(clip.startTick + travel, clip.lengthTicks, moving);
      return at === undefined ? undefined : at - clip.startTick;
    }
    case 'trim-start':
    case 'ripple-start':
    case 'stretch-start': {
      const at = landOnEvents(clip.startTick + travel, 0, moving);
      return at === undefined ? undefined : at - clip.startTick;
    }
    case 'trim-end':
    case 'ripple-end':
    case 'stretch-end': {
      const at = landOnEvents(end + travel, 0, moving);
      return at === undefined ? undefined : at - end;
    }
    default:
      return undefined;
  }
}

/** ⛔ What a press on an edge does: a trim, a ripple (the slip tool) or a stretch (`Alt`). */
function edgeKind(hit: Hit, tool: Tool, altKey: boolean): Extract<Gesture, { hit: Hit }>['kind'] {
  if (hit.kind === 'body') return 'move';
  if (hit.kind !== 'trim-start' && hit.kind !== 'trim-end') return hit.kind;
  const start = hit.kind === 'trim-start';
  if (tool === 'slip') return start ? 'ripple-start' : 'ripple-end';
  if (altKey && hit.clip.content === 'audio') return start ? 'stretch-start' : 'stretch-end';
  return hit.kind;
}

/**
 * ⛔ **A clip and the rest of its group** (TASK-437S) — the loaded clips that share its group,
 * itself first; a clip in no group is alone.
 */
function withGroup(clip: ArrangementClip, clips: readonly ArrangementClip[]): string[] {
  if (!isGrouped(clip)) return [clip.id];
  return [
    clip.id,
    ...clips
      .filter((other) => other.group === clip.group && other.id !== clip.id)
      .map((other) => other.id),
  ];
}

/**
 * ⛔ **Where an erase sweep began** (TASK-903) — in the song's own terms (a tick,
 * and a height from the top of the tracks), so a scroll under a held button
 * leaves the corner where the hand put it.
 */
interface SweepOrigin {
  readonly tick: number;
  /** Canvas y plus the scroll: where on the stack of tracks. */
  readonly y: number;
  /** The clip pressed, or `null` on empty ground. */
  readonly clip: string | null;
  /**
   * ⛔ Whether the pointer has LEFT what it pressed — and it stays so. Coming
   * back is not the same as never having moved: a press that never left its
   * clip is a click and erases it; one that left and came back erases nothing.
   */
  readonly left: boolean;
}

/**
 * ⛔⛔ **WHAT AN ERASE SWEEP TAKES, WITH THE POINTER AT (x, y)** — TASK-903 (the
 * owner, 2026-11-16: *"when you click and drag to erase and then go back to the
 * original spot, that it readds the one's that were erased … like it does for
 * the patterns in MIDI Master, the same exact way"*).
 *
 * ▶ It was a trail that only grew: every clip the pointer touched joined the
 * sweep and nothing left it, so going back over your own path took nothing
 * back — and a clip the pointer jumped over between two moves was never taken.
 *
 * ⛔ **MIDI Master's way** (`DrumGrid.tsx`, the right-drag wipe), and the three
 * rules are its three:
 *
 * 1. **A span from the origin, not a trail.** The set is worked out again from
 *    *where the press began → here* at every move — the rectangle between the
 *    two corners, across lanes (`clipsInMarquee`, the box a marquee selects by)
 *    — so dragging back SHRINKS it and what it lets go is drawn again. Nothing
 *    was removed: nothing is written until the button comes up.
 * 2. **Back at the start means nothing is erased** — the clip it began on
 *    included (MIDI Master: *"it draws those same notes back in"*, all of them).
 * 3. **Having left is sticky.** Until the pointer leaves what it pressed, this
 *    is a click: the pressed clip (and its group) goes, as it always has.
 *
 * ⚠ A grouped clip still brings its group (TASK-437S), wherever the rest of it is.
 */
function sweptTo(
  g: Extract<Gesture, { kind: 'sweep' }>,
  origin: SweepOrigin,
  at: { x: number; y: number },
  clips: readonly ArrangementClip[],
  rows: readonly Row[],
  scrollTicks: number,
  scrollY: number,
  pixelsPerTick: number,
): Extract<Gesture, { kind: 'sweep' }> {
  const x0 = tickToX(origin.tick, scrollTicks, pixelsPerTick);
  const y0 = origin.y - scrollY;
  const over = hitTest(clips, rows, at.x, at.y, scrollTicks, scrollY, pixelsPerTick);
  const onPressed = origin.clip !== null && over?.clip.id === origin.clip;
  const left =
    origin.left ||
    (origin.clip !== null ? !onPressed : Math.hypot(at.x - x0, at.y - y0) >= THRESHOLD_PX);
  // ⚠ Not left yet: still the click it began as.
  if (!left) return g;

  const ids: string[] = [];
  // ⛔ Back on the clip it began on: nothing goes, that clip included.
  if (!onPressed) {
    const byId = new Map(clips.map((clip) => [clip.id, clip]));
    const box = { x0, y0, x1: at.x, y1: at.y };
    for (const id of clipsInMarquee(clips, rows, box, scrollTicks, scrollY, pixelsPerTick)) {
      const clip = byId.get(id);
      if (clip === undefined) continue;
      for (const member of withGroup(clip, clips)) if (!ids.includes(member)) ids.push(member);
    }
  }
  return { ...g, ids, origin: { ...origin, left: true } };
}

/** ⛔ The snap cell a press falls in: its start, as a paint drops there. */
function cellStart(tick: number): number {
  const { grid, from } = gridAt(tick);
  if (!(grid > 0)) return Math.max(0, Math.round(tick));
  return Math.max(0, from + Math.floor((tick - from) / grid) * grid);
}

export function Timeline() {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<Palette | null>(null);
  const gesture = useRef<Gesture>({ kind: 'none' });
  // ⛔ TASK-679D: the canvas paints when its picture changed — see the key below.
  const gate = usePaintGate();
  // ⛔ TASK-900: while this arrangement is on screen, an open take's own waveform is read as
  // it is written (`state/takeScope.ts`); a window that draws no arrangement asks for nothing.
  useEffect(() => watchLiveTake(), []);

  // ⛔⛔ **WHAT CAN BE PAINTED, KEPT WHILE THE ARRANGEMENT IS DRAWN** — TASK-901.
  // ▶ Only the picker's own list read it, so with that list hidden the tools had
  // nothing to paint, or painted an entry at the length it had when the list was
  // last shown. ⚠ Read again when the clips move, when this window's rack does,
  // and whenever the project moves — whichever window moved it, since the rack
  // may be in a window of its own (every absorb writes a NEW summary, so its
  // identity moves exactly when the log does). `refreshPalette` reads once
  // however many surfaces ask.
  const clipRevision = useArrangement((state) => state.view?.clipRevision);
  const rackPatterns = usePatternRack((state) => state.view?.patterns);
  const summary = useProject((state) => state.summary);
  useEffect(() => {
    void refreshPalette();
  }, [clipRevision, rackPatterns, summary]);
  // ⛔ And a pick made in another window is this one's (`state/picker.ts`).
  useEffect(() => followPicks(), []);

  /**
   * ⛔⛔ **THE ONLY DOOR TO `gesture.current`, AND THAT IS THE WHOLE POINT.**
   *
   * ▶ Found by the adversarial review. Whether a gesture is in flight is not a
   * private fact of this component: `keepPlayheadInView` must not page the view
   * while one is, because every gesture here converts a pointer x through the
   * *current* scroll (`onPointerMove` reads `xToTick(x, scrollTicks, …)`
   * against a `fromTick` captured at the press). A page landing mid-drag makes
   * `deltaTicks` jump by the page distance with no pointer movement at all, and
   * `onPointerUp` commits `moveClips` putting the clip about twenty bars from
   * where it was dropped — one undo step, silently.
   *
   * ⚠ **So the ref is never assigned directly anywhere below.** A dozen
   * assignment sites and a separate `setGestureInFlight` call beside each one is
   * a rule somebody forgets at the thirteenth; one setter cannot be forgotten,
   * because forgetting it means not setting the gesture at all.
   */
  const setGesture = (next: Gesture): void => {
    gesture.current = next;
    setGestureInFlight('timeline', next.kind !== 'none');
  };

  // ⚠ **Unmounted mid-drag still ends the gesture.** A panel closed or a
  // project reopened while the pointer is down fires no `pointerup`, and a
  // surface left registered is following dead until the next completed drag.
  useEffect(
    () => () => {
      setGestureInFlight('timeline', false);
    },
    [],
  );
  // ⛔ **What was right-clicked**, or `null` when no menu is open — TASK-099A.
  const [clipMenu, setClipMenu] = useState<ClipMenuTarget | null>(null);
  const closeClipMenu = useCallback(() => {
    setClipMenu(null);
  }, []);

  const view = useArrangement((state) => state.view);
  const clips = useArrangement((state) => state.clips);
  const outlines = useArrangement((state) => state.outlines);
  const peaks = useArrangement((state) => state.peaks);
  const selection = useArrangement((state) => state.selection);
  const scrollTicks = useArrangement((state) => state.scrollTicks);
  const scrollY = useArrangement((state) => state.scrollY);
  const pixelsPerTick = useArrangement((state) => state.pixelsPerTick);
  const tool = useArrangement((state) => state.tool);

  /**
   * ⛔ **The take being recorded, so the canvas can draw it growing.**
   *
   * Owner's requirement, 2026-08-26: *"I want it to draw an empty clip when
   * recording even if nobody is saying anything."*
   *
   * ⚠ **Two slow values and one fast one.** Whether a take is open and where
   * it began change on a press; the *end* of the drawn clip is the playhead,
   * which is read inside the frame at frame rate and never subscribed to — see
   * the note on `playheadTick` below. Subscribing to the playhead here would
   * re-render the whole canvas sixty times a second for a rectangle the frame
   * loop is already redrawing.
   */
  const take = useTransport((store) => store.record);
  const armedTrack = useMixer(
    (store) => store.strips.find((strip) => strip.armed)?.trackId ?? null,
  );
  // ⛔ **Read inside the frame, not subscribed to.** `decodeSnapshot` builds a
  // fresh `transport` object on every read, so `Object.is` never matches and a
  // `usePlayhead()` subscriber re-renders sixty times a second — with the
  // transport stopped and every field byte-identical. ⚠ Worse here than
  // elsewhere: `playhead` was a dependency of the `frame` callback, and the
  // effect that owns the `requestAnimationFrame` loop depends on `frame` — so
  // every snapshot tore the loop down and registered a new one, sixty times a
  // second, on top of a full React reconciliation. The canvas needs the value
  // every frame; the component does not need to re-render for it.

  // ⚠ **Memoised, and not for tidiness.** `rowsOf` allocates a row per track —
  // two hundred of them at FR-013's size — and it is a dependency of the frame
  // loop. Rebuilt every render, it rebuilt the loop every render too.
  const rows = useMemo(() => (view === undefined ? [] : rowsOf(view.tracks)), [view]);

  // ⚠ **A `Set`, built once per selection.** The frame hands the painter one
  // every frame and the preview asks it once per clip during a drag — two
  // thousand `Array.includes` scans of the selection, sixty times a second.
  const selected = useMemo(() => new Set(selection), [selection]);

  /** Paints one frame. ⚠ Everything it needs is read here, once. */
  const frame = useCallback((): void => {
    const element = canvas.current;
    const holder = box.current;
    if (element === null || holder === null || view === undefined) return;

    /**
     * ⛔ **Where a drag would land, in this frame's coordinates.**
     *
     * ⚠ **The bounding rectangle is read only while a drag is in flight.** It
     * is a layout read, so asking for it on every frame would cost a reflow a
     * frame for the whole life of the application.
     */
    const landingFor = (drag: DragAt): DropLanding | null =>
      dropLanding(
        drag,
        rows,
        holder.getBoundingClientRect(),
        scrollTicks,
        scrollY,
        pixelsPerTick,
        snapTick,
      );

    // ⛔⛔ **A DROP IS TAKEN EXACTLY ONCE, AND BEFORE ANY DRAWING.**
    //
    // ⛔ The webview never sees the drag — Tauri owns it — so the only place
    // that knows a file was released is the snapshot this loop already reads.
    // ⚠ `takeDrop` is an edge: without it the import would be asked for on
    // every frame until the state changed, and a producer would get sixty
    // copies of their loop.
    //
    // ⚠ **Above `prepareCanvas` on purpose.** Landing a file is not a drawing
    // concern, and a canvas that cannot hand back a context — a zero-sized
    // holder, a window mid-resize — must not silently swallow a producer's
    // drop.
    const dropped = takeDrop();
    if (dropped !== null) {
      const landing = landingFor(dropped);
      // ⚠ A refused drop does NOTHING — it does not create a track silently,
      // which is the roadmap's own sentence and the reason the refusal is drawn
      // before the button comes up.
      if (landing !== null && !landing.refused) {
        void dropFiles(landing.row?.track.id ?? null, landing.tick);
      } else {
        // ⛔ **A refused drop is DISMISSED, not ignored.** Leaving it in the
        // seam leaves the operating system's paths resident with the state still
        // *dropped*, and this latch re-arms every frame — so a later scroll that
        // put an accepting lane under the same coordinates would land them with
        // no new gesture. Found by the security review.
        void dismissDrop();
      }
    }

    /**
     * ⛔ **Where the playhead actually reached, read ONCE for this frame.**
     *
     * ⚠ Three things want it — the line, the growing take's right-hand edge and
     * the follow below — and each of them used to read it for itself. One read
     * is one answer: they cannot draw a rectangle that ends somewhere the line
     * is not. ⛔ Never subscribed to; see the note above `rows`.
     */
    const now = playheadNow();

    // ⛔⛔ **THE VIEW FOLLOWS THE PLAYHEAD** — owner's report, 2026-09-05:
    // *"there should be a way to enable/disable following the playahead as it's
    // going through the arrangement view."*
    //
    // ⚠ **Here because this is the only loop that has the position at frame
    // rate.** The playhead arrives in the meter snapshot, not through `invoke`
    // — see `state/meters.ts` — so nothing outside a frame knows where it is
    // without subscribing to a value that changes sixty times a second.
    //
    // ⚠ **Above `prepareCanvas` on purpose**, exactly like the drop above it:
    // keeping the playhead on screen is not a drawing concern, and a canvas
    // that cannot hand back a context — a zero-sized holder, a window
    // mid-resize — must not quietly stop the view following the transport.
    //
    // ⛔ **It is handed the playhead and NOTHING ELSE.** ▶ The first version
    // also passed `gesture.current.kind !== 'none'` — this surface's own drag —
    // and the ruler beside it, which owns a second gesture ref, passed nothing
    // at all: a follow paged the view out from under a loop-handle drag and the
    // release committed `setLoop` a screenful away. A boolean argument can be
    // answered wrongly and still typecheck, so there is no longer an argument:
    // every surface publishes its own gesture through `setGestureInFlight` (see
    // `setGesture` above) and `keepPlayheadInView` asks the registry.
    keepPlayheadInView(now);

    const prepared = prepareCanvas(element, holder);
    if (prepared === null) return;
    const { ctx, width, height } = prepared;

    if (palette.current === null) palette.current = readPalette(holder);

    const from = scrollTicks;
    const to = scrollTicks + width / pixelsPerTick;
    const bars = barsBetween(from, to, view.ppq, view.timeSigMap);
    // ⚠ Beats only when they are far enough apart to be a grid rather than a
    // grey wash — the same rule the adaptive snap uses.
    const beat = ticksPerBeat(signatureAt(from, view.timeSigMap), view.ppq);
    const beats: number[] = [];
    if (beat * pixelsPerTick >= 6) {
      for (let tick = snapDown(from, beat); tick < to; tick += beat) beats.push(tick);
    }

    const g = gesture.current;

    const drag = dragNow();
    const shape = liveTake();
    // ⛔⛔ **PAINTED ONLY WHEN THE PICTURE CHANGED** — TASK-679D. ▶ This painted
    // every bar, clip and waveform sixty times a second with the transport
    // stopped and nothing under the pointer. Everything the paint reads that is
    // not in `frame`'s own dependencies is in this key; a new `frame` resets the
    // gate (`useFrameLoop`). ⚠ After the drop and the follow above, which are
    // not drawing and run every frame.
    if (
      !gate.due([
        width,
        height,
        window.devicePixelRatio,
        palette.current,
        g,
        now?.position ?? null,
        drag,
        // ⛔ TASK-900: the take's live shape, by the number that moves when it does.
        liveTakeSerial(),
      ])
    ) {
      return;
    }
    const hovering = drag === null ? null : landingFor(drag);

    const painted: Frame = {
      rows: rowsIn(rows, scrollY, height),
      // ⚠ Mapped only while a gesture is moving something. Every other frame the
      // preview would hand back each clip untouched — a fresh copy of the whole
      // array, sixty times a second, for nothing.
      clips: movesClips(g)
        ? (() => {
            const moving = new Set(movingOf(g, selected, clips).map((clip) => clip.id));
            return clips.map((clip) => previewed(g, clip, moving));
          })()
        : g.kind === 'sweep' || g.kind === 'slip'
          ? swept(g, clips)
          : clips,
      bars,
      beats,
      outlines,
      peaks,
      selection: selected,
      scrollTicks,
      scrollY,
      pixelsPerTick,
      width,
      height,
      palette: palette.current,
      // ⛔ Never interpolated — see `draw.paintPlayhead`. ⚠ From this frame's
      // one read; see `now` above.
      playheadTick: now === null ? null : now.position / SUBTICKS_PER_TICK,
      endTick: Math.max(view.lengthTicks, view.contentEndTicks),
      marquee: g.kind === 'marquee' ? { x0: g.x0, y0: g.y0, x1: g.x1, y1: g.y1 } : null,
      // ⛔ **Where the files would land** — TASK-049. `null` whenever no drag
      // is over this canvas, which includes a drag over another window.
      dropTarget: hovering?.rect ?? null,
      // ⚠ The row's top is in content space and the canvas is scrolled, so the
      // scroll comes off here — the same conversion the blade's row list makes.
      drawing:
        g.kind === 'draw'
          ? { x0: g.x0, x1: g.x1, top: g.row.top - scrollY, height: g.row.height }
          : null,
      // ⛔ A paint stroke's copies, on every lane they land on (TASK-437O).
      ghosts: g.kind === 'paint' ? ghostsOf(g, rows, scrollTicks, scrollY, pixelsPerTick) : [],
      // ⛔ **The blade stroke, with the fade its angle is asking for** —
      // TASK-061. § F-09 asks for the readout to be LIVE: a producer choosing a
      // slope by eye needs the number while they are choosing it.
      blade:
        g.kind === 'blade'
          ? {
              x0: g.x0,
              y0: g.y0,
              x1: g.x1,
              y1: g.y1,
              ms: crossfadeMs(angleOf(g.x1 - g.x0, g.y1 - g.y0)),
            }
          : null,
      // ⛔ **Only while a take is actually being written**, and only on the
      // track the engine says is armed. A rectangle drawn from a stale flag is
      // a clip a producer would try to grab.
      recording:
        // ⚠ **Through the finish, not only through the writing.** `writing`
        // goes false the instant Stop is pressed and the committed clip does not
        // exist until the worker has placed it — dropping the drawn take at the
        // press would leave a hole where the performance was.
        (take?.writing === true || take?.finishing === true) && armedTrack !== null
          ? {
              trackId: armedTrack,
              startTick: take.recordFromTick,
              // ⚠ The playhead the engine actually reached — this frame's one
              // read, so the drawn take cannot end anywhere but under the line.
              endTick: now === null ? take.recordFromTick : now.position / SUBTICKS_PER_TICK,
              // ⚠ Read in the frame, like the playhead: it grows a dozen times a
              // second and only the canvas draws it.
              shape,
            }
          : null,
    };
    paint(ctx, painted);
  }, [
    view,
    clips,
    outlines,
    peaks,
    selected,
    scrollTicks,
    scrollY,
    pixelsPerTick,
    rows,
    take,
    armedTrack,
    gate,
  ]);

  // ⛔ **One loop for the surface.** The playhead moves every frame whether or
  // not React re-renders, so the draw cannot be a render effect. ⚠ What it
  // paints is the gate's to decide (TASK-679D).
  useFrameLoop(frame, gate);

  // ⚠ The palette is resolved once and re-read when the theme changes, because
  // resolving a custom property is a style recalculation — see `draw.ts`.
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

  useEffect(() => {
    const holder = box.current;
    if (holder === null) return;
    const observer = new ResizeObserver(() => {
      setCanvasWidth(holder.clientWidth);
      void reloadClips();
    });
    observer.observe(holder);
    setCanvasWidth(holder.clientWidth);
    return () => {
      observer.disconnect();
    };
  }, []);

  /** Where a pointer event is, in canvas pixels. */
  const local = (event: React.PointerEvent | React.DragEvent): { x: number; y: number } => {
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    return { x: event.clientX - rect.left, y: event.clientY - rect.top };
  };

  /** ⛔ Where an erase sweep begins (TASK-903): the press, kept in ticks and track height. */
  const sweepFrom = (x: number, y: number, hit: Hit | null): SweepOrigin => ({
    tick: xToTick(x, scrollTicks, pixelsPerTick),
    y: y + scrollY,
    clip: hit === null ? null : hit.clip.id,
    left: false,
  });

  /** ⚠ Says why a press did nothing: a press that does nothing is a tool that looks broken. */
  const say = (problem: string): void => {
    useArrangement.setState({ problem });
  };

  /**
   * ⛔⛔ **A PRESS OF THE PICK ON A ROW** — TASK-437O's paint, and since TASK-901
   * the Draw tool's too (`single`: one copy, FL's draw). ⚠ Where the pick cannot
   * go, or there is none, the page says why and no gesture begins.
   */
  const pressToPaint = (row: Row, x: number, single: boolean): void => {
    const item = currentItem();
    const why = whyNot(item, row.track.kind);
    if (item === undefined || why !== null) {
      say(t(why ?? 'arrangement.paintNothingPicked'));
      setGesture({ kind: 'none' });
      return;
    }
    const anchor = cellStart(xToTick(x, scrollTicks, pixelsPerTick));
    const taken = takenOn(strokeRows(row, rows), clips);
    setGesture({
      kind: 'paint',
      row,
      anchor,
      starts: strokeStarts(anchor, anchor, item.lengthTicks, taken),
      single,
    });
  };

  /**
   * ⛔ **One copy of the pick, placed at once** — the Draw tool's click on an
   * audio row (TASK-901), where a drag is a blank clip's. ⚠ The same answers as
   * [[pressToPaint]]: where it cannot go, or has no room, the page says why.
   */
  const placePick = (row: Row, x: number): void => {
    const item = currentItem();
    const why = whyNot(item, row.track.kind);
    if (item === undefined || why !== null) {
      say(t(why ?? 'arrangement.paintNothingPicked'));
      return;
    }
    const anchor = cellStart(xToTick(x, scrollTicks, pixelsPerTick));
    const starts = strokeStarts(
      anchor,
      anchor,
      item.lengthTicks,
      takenOn(strokeRows(row, rows), clips),
    );
    if (starts.length === 0) say(t('arrangement.paintNoRoom'));
    else void paintAt(row.track.id, starts);
  };

  const onPointerDown = (event: React.PointerEvent<HTMLDivElement>): void => {
    // ⛔⛔ **THE LEFT BUTTON ONLY.** A right-click also fires `pointerdown`, so
    // opening the clip menu was *also* capturing the pointer, clearing the
    // selection and starting a marquee — and on release, moving the playhead to
    // wherever the producer had right-clicked. On a clip it wiped a multi-clip
    // selection as well. ▶ Found by `/code-review`; the menu arrived with
    // TASK-099A and this surface had never had a button to be pressed with.
    //
    // ⚠ `button` is 0 for the primary button, 1 for the middle and 2 for the
    // right — and it is `-1` for a pointer that moved with none of them down.
    // ⛔⛔ **THE RIGHT BUTTON REMOVES, WITH THE PAINT AND ERASE TOOLS** —
    // TASK-437O. ⚠ `Shift` keeps it the clip menu's, as the roll's right-click
    // (TASK-437E): the menu is never out of reach.
    if (event.button === 2 && (tool === 'paint' || tool === 'erase') && !event.shiftKey) {
      if (view === undefined) return;
      const { x, y } = local(event);
      const hit = hitTest(clips, rows, x, y, scrollTicks, scrollY, pixelsPerTick);
      event.currentTarget.setPointerCapture(event.pointerId);
      setGesture({
        kind: 'sweep',
        mode: 'erase',
        // ⛔ R2-7 (488.2): a grouped clip brings its group, as the left button's erase does.
        ids: hit === null ? [] : withGroup(hit.clip, clips),
        muted: false,
        origin: sweepFrom(x, y, hit),
      });
      return;
    }
    if (event.button !== 0) return;
    if (view === undefined) return;
    const { x, y } = local(event);
    const hit = hitTest(clips, rows, x, y, scrollTicks, scrollY, pixelsPerTick);
    event.currentTarget.setPointerCapture(event.pointerId);

    // ⛔ **The erase and mute tools sweep** — whatever the press and the drag
    // cross (TASK-437Q). ⚠ The mute stroke sets every clip it crosses to the
    // opposite of the first one, so a stroke is one look, never a checkerboard.
    if (tool === 'erase' || tool === 'mute') {
      setGesture({
        kind: 'sweep',
        mode: tool,
        // ⛔ A grouped clip brings its group (TASK-437S).
        ids: hit === null ? [] : withGroup(hit.clip, clips),
        muted: hit === null ? true : !hit.clip.muted,
        // ⛔ TASK-903: the erase sweep is a span from here; the mute stroke a trail.
        origin: tool === 'erase' ? sweepFrom(x, y, hit) : null,
      });
      return;
    }

    // ⛔ **Audition** (TASK-437S, FL's playback tool): the pressed clip, alone, until the release.
    if (tool === 'audition') {
      if (hit !== null) {
        auditionClip(hit.clip.id);
        setGesture({ kind: 'audition' });
      }
      return;
    }

    // ⛔ **Slip**: a drag in a clip's body moves its content, never its edges.
    if (tool === 'slip' && hit !== null && hit.kind === 'body') {
      setGesture({
        kind: 'slip',
        clip: hit.clip,
        fromTick: xToTick(x, scrollTicks, pixelsPerTick),
        deltaTicks: 0,
      });
      return;
    }

    // ⛔⛔ **THE PAINT, ON EMPTY GROUND** — TASK-437O. A press on a clip is
    // still a move or a trim, so what was painted can be put right.
    if (tool === 'paint' && hit === null) {
      const row = rowAt(rows, y, scrollY);
      if (row !== null) {
        pressToPaint(row, x, false);
        return;
      }
    }

    // ⚠ **The blade starts anywhere**, including on empty ground: a stroke
    // that had to begin on a clip could not be drawn from above the first one.
    if (tool === 'blade') {
      setGesture({ kind: 'blade', x0: x, y0: y, x1: x, y1: y });
      return;
    }

    // ⛔ **The pencil draws a blank audio clip** — owner instruction,
    // 2026-08-29. ⚠ **On empty ground only**: a drag that began on a clip is a
    // move, and a pencil that swallowed that would make the tool unable to
    // rearrange anything it had drawn.
    if (tool === 'draw' && hit === null) {
      const row = rowAt(rows, y, scrollY);
      // ⚠ A blank clip on audio tracks only — the refusal is still there, in
      // `ArrangementEdit::DrawBlankClip`, because a command can arrive from
      // anywhere. ⚠ A press there with no travel is the pick's (the release).
      if (row !== null && row.track.kind === 'audio') {
        setGesture({ kind: 'draw', x0: x, y0: y, x1: x, row });
        return;
      }
      // ⛔⛔ **ON EVERY OTHER ROW, THE PENCIL DRAWS THE PICK** — TASK-901 (the
      // owner, 2026-11-16: *"you can always click to draw it in the arrangement
      // view when the drawing tool is selected"*). ▶ It did nothing at all here:
      // *"silently on a MIDI one"*, which is the tool that looked broken.
      if (row !== null) {
        pressToPaint(row, x, true);
        return;
      }
    }

    if (hit === null) {
      // ⚠ Empty ground: a marquee, and the selection is cleared unless the
      // producer is adding to it.
      if (!event.shiftKey) selectClips([]);
      setGesture({ kind: 'marquee', x0: x, y0: y, x1: x, y1: y });
      return;
    }

    selectStrip(hit.row.track.id);
    // ⛔ **The picker follows the clip pressed** (TASK-437Q, FL's *select from
    // playlist*): pick a part by pressing a copy of it, then paint more.
    followClip(hit.clip.sourceId);
    // ⛔ A grouped clip is pressed with its group (TASK-437S): a drag moves it, Delete takes it.
    const members = withGroup(hit.clip, clips);
    if (event.shiftKey || event.ctrlKey || event.metaKey) {
      if (event.shiftKey) members.forEach(toggleClip);
    } else if (!selection.includes(hit.clip.id)) {
      selectClips(members);
    }

    const fromTick = xToTick(x, scrollTicks, pixelsPerTick);
    // ⚠ `Alt` copies rather than moves, which is where every DAW puts it. ⛔ TASK-437S: on an
    // edge, the slip tool ripples and `Alt` stretches an audio clip.
    const kind =
      hit.kind === 'body' ? (event.altKey ? 'copy' : 'move') : edgeKind(hit, tool, event.altKey);
    setGesture({ kind, hit, fromTick, deltaTicks: 0, row: hit.row });
  };

  /**
   * ⛔⛔ **WHICH EDGE THE POINTER IS OVER, AS A CURSOR** — owner, 2026-09-16:
   * *"if you go to the left side of a midi/audio clip, can you ensure that
   * mouse cursor is this `[` and when you are on the right side … `]`"*.
   *
   * ⛔ **Written straight onto the DOM node, NOT through React state.** ▶ This
   * runs on every pointer move across the whole arrangement. A `useState` here
   * would re-render the timeline — and everything under it — sixty times a
   * second while a producer merely moved the mouse, which is the defect Phase
   * Gate 4 found in four places at once. ⚠ And it writes only when the answer
   * CHANGES, so a sweep along one clip's body touches the DOM once.
   *
   * ⚠ **The same `hitTest` the press uses.** A second opinion about where an
   * edge is would put the `[` somewhere the drag does not trim.
   */
  const hoverEdge = (event: React.PointerEvent<HTMLDivElement>): void => {
    const element = event.currentTarget;
    const { x, y } = local(event);
    const hit = hitTest(clips, rows, x, y, scrollTicks, scrollY, pixelsPerTick);
    // ⚠ Only the two TRIM edges. A fade handle is a different gesture with its
    // own corner, and giving it a resize bracket would promise a trim that
    // grabbing there does not perform.
    const edge =
      hit?.kind === 'trim-start' ? 'start' : hit?.kind === 'trim-end' ? 'end' : undefined;
    if (element.dataset.edge === edge) return;
    if (edge === undefined) delete element.dataset.edge;
    else element.dataset.edge = edge;
  };

  const onPointerMove = (event: React.PointerEvent<HTMLDivElement>): void => {
    const g = gesture.current;
    if (g.kind === 'none') {
      hoverEdge(event);
      return;
    }
    const { x, y } = local(event);

    if (g.kind === 'marquee') {
      setGesture({ ...g, x1: x, y1: y });
      return;
    }
    if (g.kind === 'blade') {
      // ⚠ `Shift` constrains to vertical — a pure split, zero fade. § F-09.
      setGesture({ ...g, x1: event.shiftKey ? g.x0 : x, y1: y });
      return;
    }
    if (g.kind === 'draw') {
      // ⚠ Only the horizontal moves. A blank clip belongs to the track the
      // press landed on; letting it follow the pointer up a lane would make a
      // drag that strayed one row draw the span somewhere the producer was not
      // looking.
      setGesture({ ...g, x1: x });
      return;
    }
    if (g.kind === 'scrub' || g.kind === 'audition') return;
    if (g.kind === 'paint') {
      const item = currentItem();
      if (item === undefined) return;
      const taken = takenOn(strokeRows(g.row, rows), clips);
      const pointer = xToTick(x, scrollTicks, pixelsPerTick);
      if (g.single) {
        // ⛔ The pencil's one copy follows the pointer along the lane (TASK-901).
        const anchor = cellStart(pointer);
        setGesture({
          ...g,
          anchor,
          starts: strokeStarts(anchor, anchor, item.lengthTicks, taken),
        });
        return;
      }
      setGesture({ ...g, starts: strokeStarts(g.anchor, pointer, item.lengthTicks, taken) });
      return;
    }
    if (g.kind === 'sweep') {
      // ⛔ TASK-903: an erase sweep is the span from its origin to here.
      if (g.origin !== null) {
        const next = sweptTo(
          g,
          g.origin,
          { x, y },
          clips,
          rows,
          scrollTicks,
          scrollY,
          pixelsPerTick,
        );
        if (next !== g) setGesture(next);
        return;
      }
      const crossed = hitTest(clips, rows, x, y, scrollTicks, scrollY, pixelsPerTick);
      if (crossed !== null && !g.ids.includes(crossed.clip.id)) {
        const joining = withGroup(crossed.clip, clips).filter((id) => !g.ids.includes(id));
        setGesture({ ...g, ids: [...g.ids, ...joining] });
      }
      return;
    }
    if (g.kind === 'slip') {
      // ⚠ By the snap, like every other drag here; `Off` slides freely.
      const raw = xToTick(x, scrollTicks, pixelsPerTick) - g.fromTick;
      const { grid } = gridAt(g.clip.startTick);
      setGesture({ ...g, deltaTicks: grid > 0 ? Math.round(raw / grid) * grid : Math.round(raw) });
      return;
    }

    const nowTick = xToTick(x, scrollTicks, pixelsPerTick);
    // ⛔ **One function, shared with the commit** — see `layout.landedTick`.
    const anchor = g.hit.clip.startTick;
    const landed = landedTick(anchor, g.fromTick, nowTick, gridAt(nowTick));
    const row = rowAt(rows, y, scrollY);
    setGesture({
      ...g,
      // ⛔ The *events* snap (TASK-437S) lands an edge on another clip's; else the grid.
      deltaTicks:
        eventsDelta(g, nowTick, new Set(movingOf(g, selected, clips).map((each) => each.id))) ??
        landed - anchor,
      row: row ?? g.row,
    });
  };

  const onPointerUp = (event: React.PointerEvent<HTMLDivElement>): void => {
    const g = gesture.current;
    setGesture({ kind: 'none' });
    if (g.kind === 'none') return;
    const { x, y } = local(event);

    if (g.kind === 'blade') {
      // ⛔ **THE CUT** — TASK-061, FR-020. One stroke, every clip it crossed,
      // ONE press of undo. The intersections are worked out here because this
      // is the only place that knows the zoom, the scroll and the row layout —
      // see `blade/stroke.ts`.
      const stroke = { x0: g.x0, y0: g.y0, x1: event.shiftKey ? g.x0 : x, y1: y };
      const plan = planCut(
        stroke,
        rows.map((row) => ({
          trackId: row.track.id,
          top: row.top - scrollY,
          height: row.height,
        })),
        clips,
        (at) => xToTick(at, scrollTicks, pixelsPerTick),
        event.shiftKey,
      );
      if (plan.cuts.length > 0) void edit({ do: 'cut', cuts: plan.cuts });
      return;
    }

    if (g.kind === 'draw') {
      // ⛔⛔ **THE SPAN, COMMITTED** — owner instruction, 2026-08-29.
      //
      // ⚠ **Both edges snap, and the length is what is left**, rather than
      // snapping the start and adding a snapped length. Snapping a length
      // independently makes a span drawn from the middle of a bar end in the
      // middle of the next one, which is the opposite of what a grid is for.
      const from = snapTick(xToTick(Math.min(g.x0, g.x1), scrollTicks, pixelsPerTick));
      const to = snapTick(xToTick(Math.max(g.x0, g.x1), scrollTicks, pixelsPerTick));
      setGesture({ kind: 'none' });

      // ⚠ **A press with no travel draws nothing**, which is how a producer
      // cancels — the same threshold the marquee tells a locate by. ⛔ And a
      // drag shorter than one grid step still gets a whole step rather than a
      // sliver nothing can be recorded into.
      if (Math.abs(g.x1 - g.x0) < THRESHOLD_PX) {
        // ⛔ TASK-901: a click, not a span — the pick, where it can go here (a
        // Pattern Rack pattern's rows land on their own tracks, an audio clip
        // on this one). ⚠ With nothing picked it draws nothing, as it always has.
        if (currentItem() !== undefined) placePick(g.row, g.x0);
        return;
      }
      const grid = Math.max(1, gridAt(from).grid);
      const length = Math.max(grid, to - from);
      void edit({
        do: 'drawBlankClip',
        track: g.row.track.id,
        startTick: Math.max(0, from),
        lengthTicks: length,
      });
      return;
    }

    if (g.kind === 'paint') {
      // ⛔ The whole stroke, one edit (TASK-437O). ⚠ And a stroke that found no
      // room says so (TASK-901): a clip in the way is not a reason to do nothing
      // without a word.
      if (g.starts.length > 0) void paintAt(g.row.track.id, g.starts);
      else say(t('arrangement.paintNoRoom'));
      return;
    }

    if (g.kind === 'sweep') {
      if (g.ids.length === 0) return;
      if (g.mode === 'erase') {
        const gone = new Set(g.ids);
        selectClips(selection.filter((id) => !gone.has(id)));
        void edit({ do: 'removeClips', clips: [...g.ids] });
      } else {
        void edit({ do: 'setClipsMuted', clips: [...g.ids], muted: g.muted });
      }
      return;
    }

    if (g.kind === 'audition') {
      stopAudition();
      return;
    }

    if (g.kind === 'slip') {
      if (g.deltaTicks === 0) return;
      void edit({
        do: 'trimClip',
        clip: g.clip.id,
        startTick: g.clip.startTick,
        lengthTicks: g.clip.lengthTicks,
        contentOffsetTicks: slipped(g.clip, g.deltaTicks),
      });
      return;
    }

    if (g.kind === 'marquee') {
      // ⛔ **A press and release that did not move is a LOCATE.**
      //
      // Owner's request, 2026-08-26: *"click anywhere in the arrangement — the
      // clip area, not only the ruler — to put the playhead there"*. ⚠ It has
      // to not fight the gestures already here, and the marquee is what it would
      // fight: the marquee begins on the same press. So the two are told apart
      // by whether the pointer travelled — the same threshold `pointerDrag` uses
      // for the header reorder, for the same reason.
      //
      // ⚠ `shiftKey` still means "add to the selection", so a shift-click on
      // empty ground is not a locate — a producer extending a selection has not
      // asked for the playhead to move.
      const travelled = Math.hypot(x - g.x0, y - g.y0);
      if (travelled < THRESHOLD_PX && !event.shiftKey) {
        void locateTick(snapTick(xToTick(x, scrollTicks, pixelsPerTick)));
        return;
      }

      const ids = clipsInMarquee(
        clips,
        rows,
        { x0: g.x0, y0: g.y0, x1: x, y1: y },
        scrollTicks,
        scrollY,
        pixelsPerTick,
      );
      // ⚠ The shared rule — `Shift` adds, anything else replaces — rather than a
      // second copy of it written inline here.
      selectClips(afterMarquee(ids, selection, event.shiftKey));
      return;
    }
    if (g.kind === 'scrub') return;
    // ⚠ A gesture that ended where it started is not recorded — `commit` says
    // so, but not sending it saves the round trip too.
    if (g.deltaTicks === 0 && g.row.track.id === g.hit.clip.trackId) return;

    // ⛔ CRA2: the loaded clips the preview drew, never an id looked up and not
    // found — see `movingOf`.
    const landings = movingOf(g, selected, clips).map((clip) => ({
      clip: clip.id,
      track: clip.id === g.hit.clip.id ? g.row.track.id : clip.trackId,
      startTick: Math.max(0, clip.startTick + g.deltaTicks),
    }));

    switch (g.kind) {
      case 'move':
        void edit({ do: 'moveClips', moves: landings });
        break;
      case 'copy':
        void edit({ do: 'copyClips', moves: landings });
        break;
      case 'trim-start': {
        const clip = g.hit.clip;
        // ⛔ CRA6: the same clamp the preview drew with.
        void edit({ do: 'trimClip', clip: clip.id, ...trimmedStart(clip, g.deltaTicks) });
        break;
      }
      case 'trim-end': {
        const clip = g.hit.clip;
        void edit({
          do: 'trimClip',
          clip: clip.id,
          startTick: clip.startTick,
          lengthTicks: Math.max(1, clip.lengthTicks + g.deltaTicks),
          contentOffsetTicks: clip.contentOffsetTicks,
        });
        break;
      }
      case 'ripple-start':
      case 'ripple-end':
        void edit({
          do: 'trimClip',
          clip: g.hit.clip.id,
          ...rippled(g.hit.clip, g.kind, g.deltaTicks),
        });
        break;
      case 'stretch-start':
      case 'stretch-end':
        void edit({
          do: 'stretchClip',
          clip: g.hit.clip.id,
          ...stretched(g.hit.clip, g.kind, g.deltaTicks),
        });
        break;
      case 'fade-in':
      case 'fade-out': {
        const clip = g.hit.clip;
        // ⛔ **The same two functions the preview used.** A fade clamped one
        // way while it was dragged and another way when it landed is a clip that
        // ends up somewhere it was never drawn.
        const fadeIn = g.kind === 'fade-in' ? fadeInAfter(clip, g.deltaTicks) : clip.fadeInTicks;
        const fadeOut =
          g.kind === 'fade-out' ? fadeOutAfter(clip, g.deltaTicks) : clip.fadeOutTicks;
        void edit({
          do: 'setClipFades',
          clip: clip.id,
          fadeInTicks: fadeIn,
          fadeOutTicks: fadeOut,
          curve: 'equalPower',
        });
        break;
      }
      default:
        break;
    }
  };

  /**
   * ⛔ **`Ctrl`/`Cmd` zooms, sideways travel scrolls sideways, plain travel
   * scrolls the tracks.** The same three everywhere, so a producer coming from
   * another DAW does not have to learn a fourth.
   *
   * ⛔ **This read `event.deltaY` under `shiftKey` and scrolled by exactly
   * nothing.** WebView2 — like Chromium — reports `Shift`+wheel as **`deltaX`**,
   * so `deltaY` was `0`, `Math.sign(0)` was `0`, and a producer who zoomed in on
   * bar 40 could not get back to bar 1. Found by driving the shipped binary at
   * Phase Gate 4; the suite was green through all of it, because a Playwright
   * `mouse.wheel` sends what it is told to send.
   *
   * ⚠ **A trackpad sends `deltaX` with no modifier at all**, which is why
   * sideways travel is read first and `Shift`+`deltaY` is the fallback rather
   * than the rule.
   *
   * ⚠ **In pixels, not in beats.** A notch used to be worth one beat, which
   * cannot work for a trackpad: its deltas arrive continuously and a beat per
   * event is a surface that bolts across the screen. Pixels also mean the wheel
   * and the scrollbar's thumb move the view by the same amount, which is the
   * only way the two can agree.
   */
  // ⛔⛔ **THE VIEW MOVING UNDER A STILL POINTER MAKES THE BRACKET A LIE.**
  //
  // ▶ `hoverEdge` only runs on pointer MOVE. Hover a clip's left edge, then
  // wheel-scroll, zoom, press `End`, or simply let follow-the-playhead scroll
  // during playback: the clip slides away and the `[` is still showing. A press
  // there MOVES the clip instead of trimming it — a promise the product breaks.
  //
  // ⚠ **Cleared rather than recomputed**, because there is no pointer position
  // to recompute from: a wheel event carries one, but `End` and the playhead do
  // not. The next move re-establishes it, which is one frame away.
  const forgetEdge = useCallback((): void => {
    const element = box.current;
    if (element !== null) delete element.dataset.edge;
  }, []);

  useEffect(() => {
    forgetEdge();
  }, [scrollTicks, scrollY, pixelsPerTick, forgetEdge]);

  // ⛔⛔ **THE WHEEL OVER THE TIMELINE IS THE TIMELINE'S, AND ONLY ITS** — M3's
  // closeout probe (2026-10-31). ▶ Nothing stopped the native scroll, so one
  // notch moved the tracks 240 px AND the region under them: the ruler and the
  // toolbar left the region. ⚠ A zoom too — `Ctrl`+wheel is the page's zoom
  // otherwise. A native listener (`useWheel`), because React's is passive; the
  // arithmetic is the header column's too (`wheel.ts`).
  useWheel(box, (event) => {
    event.preventDefault();
    if (view === undefined) return;
    const element = box.current;
    wheelTheArrangement(event, {
      x: element === null ? 0 : event.clientX - element.getBoundingClientRect().left,
      height: element?.clientHeight ?? 0,
      rows,
      pixelsPerTick,
    });
  });

  /**
   * ⛔⛔ **RIGHT-CLICKING A CLIP OPENS ITS MENU** — TASK-099A.
   *
   * ▶ Owner, 2026-09-03: *"i just need to do audio to midi and midi to audio
   * … when the audio/midi clip is right clicked."*
   *
   * ⚠ **`preventDefault` unconditionally**, including over empty ground: a
   * WebView2 context menu with *Reload* and *Inspect* on it is not something a
   * producer should be able to open in the middle of a session.
   */
  const onContextMenu = (event: React.MouseEvent<HTMLDivElement>): void => {
    event.preventDefault();
    if (view === undefined) return;
    // ⛔ With the paint and erase tools the right button REMOVES (TASK-437O);
    // `Shift`+right-click is the menu there.
    if ((tool === 'paint' || tool === 'erase') && !event.shiftKey) return;
    const rect = event.currentTarget.getBoundingClientRect();
    const hit = hitTest(
      clips,
      rows,
      event.clientX - rect.left,
      event.clientY - rect.top,
      scrollTicks,
      scrollY,
      pixelsPerTick,
    );
    // ⚠ **Empty ground closes the menu rather than opening an empty one.**
    //
    // ⛔⛔ **A BLANK CLIP NOW OPENS ONE.** ▶ It used to close the menu too,
    // because the only entry was *convert* and a blank clip holds neither notes
    // nor samples. The menu has three more entries since the wiring review —
    // mute, make unique, clear the comp — and every one of them applies to a
    // blank clip as much as to any other. `kind: null` is what drops the
    // convert entry alone.
    const kind =
      hit?.clip.content === 'midi' ? 'midi' : hit?.clip.content === 'audio' ? 'audio' : null;
    setClipMenu(
      hit === null
        ? null
        : {
            clip: hit.clip.id,
            kind,
            track: hit.clip.trackId,
            fromTick: hit.clip.startTick,
            toTick: hit.clip.startTick + hit.clip.lengthTicks,
            muted: hit.clip.muted,
            placements: hit.clip.placements,
            name: hit.clip.name,
            color: hit.clip.color,
            // ⚠ Client pixels: the menu's layer is fixed to the viewport, so
            // there is no scroll arithmetic between the press and the popup.
            x: event.clientX,
            y: event.clientY,
          },
    );
  };

  const onDoubleClick = (event: React.MouseEvent<HTMLDivElement>): void => {
    if (view === undefined) return;
    const rect = event.currentTarget.getBoundingClientRect();
    const x = event.clientX - rect.left;
    const y = event.clientY - rect.top;
    const hit = hitTest(clips, rows, x, y, scrollTicks, scrollY, pixelsPerTick);

    // ⛔ **Double-clicking a clip opens ITS kind of editor** — FR-021,
    // TASK-055A. WHICH editor is not this surface's decision: the arrangement
    // says *which clip* and `openEditorFor` says which panel, in the one place
    // that rule lives.
    if (hit !== null) {
      showPanel('editor');
      // ⚠ The clip says WHAT it holds; the track says whether that is a kit.
      // Both go to the one rule — see `routing.ts`.
      const on = rows.find((each) => each.track.id === hit.clip.trackId);
      void openEditorFor({ ...hit.clip, drumKit: on?.track.drumKit ?? false });
      return;
    }

    const row = rowAt(rows, y, scrollY);
    if (row === null || row.track.kind !== 'midi') return;
    // ⚠ One bar, snapped, which is what an empty pattern is for: somewhere to
    // start drawing notes.
    const start = snapTick(xToTick(x, scrollTicks, pixelsPerTick));
    // ⚠ The grid where the pattern LANDS, not where the session begins.
    const grid = gridAt(start).grid;
    void edit({
      do: 'placePattern',
      track: row.track.id,
      startTick: start,
      lengthTicks: Math.max(grid, ticksPerBeat(signatureAt(start, view.timeSigMap), view.ppq) * 4),
      // ⚠ **Deliberately empty.** Double-clicking bare timeline means *give me
      // somewhere to start drawing*, not *put that pattern here* — the rack is
      // where an existing pattern is chosen, because that is where a producer
      // can see which one they are choosing.
      source: null,
    });
  };

  // ⛔ ── DELETE MOVED TO THE SHORTCUT TABLE — TASK-054 ──────────────────
  //
  // This surface used to test `event.key === 'Delete' || 'Backspace'` itself,
  // which made it **a second place that knows a chord** — the exact thing
  // `lib/shortcuts` exists to prevent, and the reason Settings ▸ Shortcuts
  // could not list it or rebind it.
  //
  // ⚠ It is `editor.delete` now, dispatched from the one window listener in
  // `App` and handled by `runEditorCommand`. The `Backspace` half survives as
  // `Shortcut.also`, because a MacBook has no `Delete` key at all.

  // ⛔ ── TASK-049'S DROP TARGET HAS NO DRAG HANDLERS, AND MUST NOT ─────
  //
  // ⛔ **The Phase 4 version was 40 lines of `onDragOver`/`onDrop` that could
  // not fire and a dashed rectangle nothing could draw.** Two independent
  // reasons, either one fatal, and both still hold:
  //
  // 1. **The webview never sees the drag.** Tauri owns the drop — `dragDropEnabled`
  //    defaults on — and delivers the paths to Rust as a window event. This is
  //    trap 27 on the other side of the same door: `draggable` was wired, tested
  //    and dead for reordering too. See `lib/pointerDrag.ts`.
  // 2. **A path the page supplies cannot be trusted.** Phase Gate 4 removed
  //    `arrangement_import`'s path parameter, because a path the page supplies is
  //    persisted into `AudioSource.path` and reopened on every draw. A drop can
  //    only ever be ACCEPTED IN RUST. `src-tauri` has a source-level gate that
  //    refuses a third path parameter arriving quietly.
  //
  // ⚠ **So the drop lives in `frame`, not here.** Rust holds what the operating
  // system dropped and the drag's position rides the meter snapshot
  // (`state/drop.ts`); the frame reads it with `dragNow`, turns it into a lane
  // and a tick with `dropLanding` (`dropTarget.ts`) for `paintDropTarget` to
  // draw, and takes a release exactly once with `takeDrop` — after which
  // `dropFiles` hands Rust the only two numbers the page knows: which track, and
  // which tick.

  return (
    <>
      <div
        ref={box}
        // ⚠ An id, because the scrollbar's `aria-controls` needs one to name
        // the surface it moves. A screen reader that cannot connect the two reads
        // a slider that scrolls nothing in particular.
        id="wavelyne-arrangement-canvas"
        className="wavelyne-arr-canvas"
        data-testid="arrangement-canvas"
        data-tool={tool}
        tabIndex={0}
        role="application"
        aria-label={t('arrangement.canvas')}
        data-hint={t('hints.arrangementCanvas')}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={(event) => {
          // ⛔⛔ **A CANCELLED GESTURE IS ABANDONED, NOT COMMITTED** — IB2. ▶ This
          // was `onPointerUp`, so a drag the operating system took away — a touch
          // turning into a scroll, a window losing capture — moved, trimmed, cut
          // or drew exactly as if the producer had let go there, and a cancelled
          // press on empty ground located the playhead. ⚠ Nothing is sent: the
          // gesture is dropped and the capture handed back.
          if (gesture.current.kind === 'audition') stopAudition();
          setGesture({ kind: 'none' });
          const element = event.currentTarget;
          if (element.hasPointerCapture(event.pointerId)) {
            element.releasePointerCapture(event.pointerId);
          }
        }}
        onPointerLeave={(event) => {
          // ⚠ **Or the bracket outlives the clip it was about.** A pointer that
          // leaves the surface mid-hover would otherwise leave `data-edge` set,
          // and the next pointer to arrive over a clip's body would show a trim
          // cursor for the length of one move event.
          delete event.currentTarget.dataset.edge;
        }}
        onDoubleClick={onDoubleClick}
        onContextMenu={onContextMenu}
      >
        <canvas ref={canvas} className="wavelyne-arr-surface" />
      </div>
      {/* ⛔ **TASK-099A.** It draws nothing until something is right-clicked.
       * ⛔⛔ **Beside the surface, never inside it** (2026-10-28). Inside, every
       * press, double-click, wheel and move on the menu bubbled into the surface's
       * own handlers: a mouse click on an entry was captured as a timeline gesture
       * and chose nothing. It is `position: fixed`, so where it sits in the tree
       * changes nothing on screen; `convertwiring.test.tsx` holds it. */}
      <ClipMenu target={clipMenu} onClose={closeClipMenu} />
    </>
  );
}
