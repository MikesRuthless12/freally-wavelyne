/**
 * The arrangement, as the UI sees it — Phase 4.
 *
 * ⛔ **Rust owns the project and this holds a projection of it.** Same rule as
 * `state/mixer.ts` and `state/project.ts`, for the same reason: Build
 * Philosophy §5 is resolved by not having two answers to one question. Every
 * edit is one [[ArrangementEdit]] posted to the one door, and what comes back
 * is what the model actually holds.
 *
 * ⛔ **A window, not the project.** FR-013 is 200 tracks × 2 000 clips, and
 * pushing four hundred thousand clips through `invoke` is the shape `prd.md`
 * § 2.4 names as the mistake the meter path exists to avoid. The store keeps
 * the clips inside the visible span of ticks and reloads when the view moves
 * past the margin it fetched.
 *
 * ⚠ **The playhead is NOT here.** It arrives at frame rate in the meter
 * snapshot — see `state/meters.ts` — because a playhead through `invoke` is a
 * playhead that lags under exactly the load that makes somebody watch it.
 */

import type { ArrangementClip } from '../bindings/ArrangementClip';
import type { ArrangementEdit } from '../bindings/ArrangementEdit';
import type { PatternOutline } from '../bindings/PatternOutline';
import type { Peaks } from '../bindings/Peaks';
import type { SeamState } from '../bindings/SeamState';
import { callBackend, callBackendResult } from '../lib/backend';
import { duplicateOffset, type EditorCommand } from '../components/editors/gestures';
import { signatureAt, snapTicks, snapWithin, type SnapMode } from '../lib/bars';

import { absorb, useArrangement, DEFAULT_PIXELS_PER_TICK, type Tool } from './seam';
import { landDrop } from './drop';

export { useArrangement, DEFAULT_PIXELS_PER_TICK, TOOLS, type Tool } from './seam';

/**
 * ⛔ **Subticks per tick, mirrored from `ronin_audio::transport`.**
 *
 * ⚠ The playhead arrives in subticks because that is the unit the transport
 * counts in; the arrangement draws in ticks. A mirrored constant is safe here
 * for the reason `MAX_FADER_DB`'s is: nothing on this side ever sends a subtick
 * back, so a drift would change where the line is drawn and could not change
 * what the audio does. ⚠ `transport.locate` is the one exception, and it
 * multiplies by this same constant.
 */
export const SUBTICKS_PER_TICK = 1 << 16;

/** The smallest zoom: how few pixels one tick may be worth. */
export const MIN_PIXELS_PER_TICK = 0.0008;

/** The largest: one tick nearly a pixel wide, which is sample-level editing. */
export const MAX_PIXELS_PER_TICK = 0.8;

/**
 * How far outside the visible span the clip window is fetched.
 *
 * ⚠ **A margin rather than an exact fit**, so an ordinary scroll redraws from
 * what is already here instead of waiting for a round trip. Half a screen each
 * way is the point where a fast drag still finds clips already loaded and a
 * slow one is not fetching four times as much as it draws.
 */
const WINDOW_MARGIN = 0.5;

/**
 * Reads the arrangement, the rack and the project summary back — **and the
 * clips**.
 *
 * ⛔ **Both, because they are two reads and a caller that does one is drawing
 * a stale window.** `arrangement_state` answers with the tracks, the length, the
 * markers and the metre; the clips are a separate window fetched by
 * [[reloadClips]], because FR-013's four hundred thousand of them cannot cross
 * `invoke` at once. A take that landed on a track updated every header and drew
 * **no clip at all** — the canvas was painting a window fetched before the clip
 * existed. Owner's report, 2026-08-26, with a screenshot of an empty timeline
 * over a project that held three takes.
 *
 * ⚠ `edit` has always done both; nothing else did, and there is no caller that
 * wants the view without the clips on it. So this is the pair, and the trap is
 * gone rather than documented.
 */
export async function refreshArrangement(): Promise<void> {
  absorb(await callBackend<SeamState>('arrangement_state'));
  await reloadClips(true);
}

/**
 * ⛔ **The one door from a gesture to the model.**
 *
 * ⚠ `callBackendResult`, not `callBackend`: every refusal here is a sentence a
 * producer can act on — the two-hour ceiling, a fold that would make a track its
 * own parent, a pattern dropped on an audio track. Swallowing them leaves a drag
 * that appears to do nothing, which is the failure this application is least
 * allowed to have with somebody's arrangement.
 */
export async function edit(change: ArrangementEdit): Promise<boolean> {
  const { value, error } = await callBackendResult<SeamState>('arrangement_edit', {
    edit: change,
  });
  if (error !== undefined) {
    useArrangement.setState({ problem: error });
    return false;
  }
  if (value === undefined) return false;
  absorb(value);
  // ⚠ The clips are refetched because an edit can add, remove or move any of
  // them — including outside the window, which is where a `Ctrl`-drag copy
  // lands when the producer drags past the edge.
  await reloadClips(true);
  return true;
}

/** Clears whatever was refused last. */
export function dismissArrangementProblem(): void {
  useArrangement.setState({ problem: undefined });
}

/** How wide the canvas is, in ticks, at the current zoom. */
function visibleTicks(width: number): number {
  const { pixelsPerTick } = useArrangement.getState();
  return width / Math.max(pixelsPerTick, MIN_PIXELS_PER_TICK);
}

/** How wide the canvas is, in CSS pixels. ⚠ Published by the component. */
let canvasWidth = 1200;

/** Records the canvas width, so the window loader knows what is on screen. */
export function setCanvasWidth(width: number): void {
  canvasWidth = Math.max(1, width);
}

/**
 * Fetches the clips for the visible span, if the one we have does not cover it.
 *
 * ⚠ `force` is for after an edit, where the clips changed without the window
 * moving.
 */
/**
 * ⛔ **Which clip request is the newest.**
 *
 * ⛔ **Two reloads in flight can land in the wrong order.** Scrolling fast
 * issues one per window, and `arrangement_clips` for a screenful of a big
 * project does not take a fixed time — so an earlier, narrower request can
 * answer after a later one and overwrite the clips with the span the producer
 * has already scrolled away from. The window would then say it covers ticks it
 * does not, and `reloadClips` returns early for exactly that reason: the clips
 * stay wrong until something forces a reload.
 */
let newestRequest = 0;

export async function reloadClips(force = false): Promise<void> {
  const state = useArrangement.getState();
  const view = state.view;
  if (view === undefined) return;

  const span = visibleTicks(canvasWidth);
  const margin = span * WINDOW_MARGIN;
  const from = Math.max(0, Math.floor(state.scrollTicks - margin));
  const to = Math.ceil(state.scrollTicks + span + margin);

  if (!force && from >= state.window.from && to <= state.window.to) return;

  const tracks = view.tracks.map((track) => track.id);
  if (tracks.length === 0) {
    newestRequest += 1;
    useArrangement.setState({ clips: [], window: { from, to } });
    return;
  }
  const mine = ++newestRequest;
  const clips = await callBackend<ArrangementClip[]>('arrangement_clips', {
    tracks,
    fromTick: from,
    toTick: to,
  });
  if (clips === undefined) return;
  // ⚠ A reply that is no longer the newest is DROPPED, not merged. See
  // `newestRequest`.
  if (mine !== newestRequest) return;
  useArrangement.setState({ clips, window: { from, to } });
  void loadContentFor(clips);
}

/**
 * Fetches the outlines and waveforms the visible clips need.
 *
 * ⛔ **By source, not by clip**, because thirty-two placements of one pattern
 * share one outline — which is what makes a pattern a pattern (§ 2.4b) and what
 * turns a screen full of them into one round trip.
 *
 * ⚠ A source that fails is remembered as failed rather than retried every
 * frame: a recording whose file has moved would otherwise be a fetch a second,
 * for ever, for a clip that draws as missing either way.
 */
const asked = new Set<string>();

/**
 * ⛔ **Forgets what has been fetched.** Called whenever the open project
 * changes underneath the arrangement.
 *
 * ⚠ `asked` is keyed by source id and lives for the process. Nothing cleared it
 * on `New`, `Open`, or a crash recovery, so a source id that had been fetched
 * once was never fetched again — and an entry is added **before** the fetch, so
 * a source whose one fetch answered `undefined` (no backend for a frame, a
 * transient refusal) was marked as asked for ever and its clip drew blank with
 * no way back. Found by the Phase Gate 4 code review.
 */
export function forgetLoadedContent(): void {
  asked.clear();
  useArrangement.setState({ outlines: {}, peaks: {} });
}

async function loadContentFor(clips: readonly ArrangementClip[]): Promise<void> {
  const midi = new Set<string>();
  const audio = new Set<string>();
  for (const clip of clips) {
    if (asked.has(clip.sourceId)) continue;
    if (clip.content === 'midi') midi.add(clip.sourceId);
    else audio.add(clip.sourceId);
  }
  // ⚠ **Together, not one at a time.** These were two sequential `await`
  // loops, so a screen holding thirty distinct sources was thirty IPC round
  // trips end to end — and each `arrangement_peaks` reads a whole file and
  // hashes it. The wall-clock cost was the sum of every scan instead of the
  // longest one. ⛔ And one `setState` per set rather than one per source: the
  // old shape spread the whole map per answer, which is O(n²) copying and a
  // React render for every file.
  for (const source of [...midi, ...audio]) asked.add(source);

  const [outlines, peaks] = await Promise.all([
    Promise.all(
      [...midi].map(async (source) => {
        const outline = await callBackend<PatternOutline>('arrangement_outline', { source });
        return [source, outline] as const;
      }),
    ),
    Promise.all(
      [...audio].map(async (source) => {
        const found = await callBackend<Peaks>('arrangement_peaks', { source });
        return [source, found] as const;
      }),
    ),
  ]);

  // ⚠ Built explicitly rather than with `Object.fromEntries(filter(...))`: the
  // filter does not narrow away the `undefined` a refused fetch answers with,
  // and the store's maps promise there is a value behind every key they hold.
  //
  // ⛔ **A fetch that failed is UNASKED, so the next reload asks again.** The
  // note on `forgetLoadedContent` describes exactly this defect and only half
  // of it was fixed: `asked` is still marked before the round trip, so one
  // transient refusal — no backend for a frame, a scan that lost a race with
  // the writer that had just closed the take — left that source marked for the
  // life of the process and its clip drew **as an empty box with no waveform,
  // for ever**. There is no gesture that recovers from it. Owner's report,
  // 2026-08-26: *"there is [a waveform] in the file, but not in the DAW's
  // arrangement view."*
  //
  // ⚠ Marking before the fetch is still right — it is what stops thirty
  // frames all asking for the same file. What was missing is giving it back.
  const gotOutlines: Record<string, PatternOutline> = {};
  for (const [source, outline] of outlines) {
    if (outline === undefined) asked.delete(source);
    else gotOutlines[source] = outline;
  }
  const gotPeaks: Record<string, Peaks> = {};
  for (const [source, found] of peaks) {
    if (found === undefined) asked.delete(source);
    else gotPeaks[source] = found;
  }

  useArrangement.setState((state) => ({
    outlines: { ...state.outlines, ...gotOutlines },
    peaks: { ...state.peaks, ...gotPeaks },
  }));
}

/**
 * ⛔ **The peaks for one source, from the cache the arrangement fills.**
 *
 * ⚠ The audio editor draws the same file at its own zoom, and a second peak
 * path would read and hash the whole file a second time for a picture that is
 * already in memory. If nothing has asked for this source yet — an editor opened
 * from a clip scrolled off screen — it is fetched and cached here, so the
 * arrangement does not ask again when it scrolls back.
 */
export async function peaksFor(source: string): Promise<Peaks | undefined> {
  const held = useArrangement.getState().peaks[source];
  if (held !== undefined) return held;

  const found = await callBackend<Peaks>('arrangement_peaks', { source });
  if (found === undefined) return undefined;
  // ⚠ Marked asked, or the next `loadContentFor` fetches it all over again.
  asked.add(source);
  useArrangement.setState((state) => ({ peaks: { ...state.peaks, [source]: found } }));
  return found;
}

/**
 * ⛔ **Zoom, anchored under the pointer.**
 *
 * ⚠ **Logarithmic**, so one wheel notch is the same *proportional* change at
 * every zoom — a linear step is unusably coarse zoomed in and unusably fine
 * zoomed out. ⛔ And anchored: the tick under the cursor stays under the cursor,
 * which is the difference between zooming and zooming-and-then-hunting.
 */
export function zoomAt(factor: number, pointerX: number): void {
  const state = useArrangement.getState();
  const before = state.pixelsPerTick;
  const after = Math.min(MAX_PIXELS_PER_TICK, Math.max(MIN_PIXELS_PER_TICK, before * factor));
  if (after === before) return;
  // The tick the pointer is over, before and after.
  const tickUnder = state.scrollTicks + pointerX / before;
  const scrollTicks = Math.max(0, tickUnder - pointerX / after);
  useArrangement.setState({ pixelsPerTick: after, scrollTicks });
  void reloadClips();
}

/** Scrolls the timeline, never past the beginning. */
export function scrollTicksBy(delta: number): void {
  useArrangement.setState((state) => ({
    scrollTicks: Math.max(0, state.scrollTicks + delta),
  }));
  void reloadClips();
}

/** Scrolls to an absolute tick. */
export function scrollToTick(tick: number): void {
  useArrangement.setState({ scrollTicks: Math.max(0, tick) });
  void reloadClips();
}

/**
 * How many ticks fit across the canvas at this zoom.
 *
 * ⚠ Reads the width the component published, which is why this is a function
 * and not a value: the answer changes with the window and with the zoom, and a
 * stale one puts the scrollbar's thumb at the wrong size.
 */
export function visibleTickSpan(): number {
  return visibleTicks(canvasWidth);
}

/**
 * How long the arrangement is, in ticks.
 *
 * ⛔ **The same number the canvas draws to** — `Timeline`'s frame uses
 * `max(lengthTicks, contentEndTicks)` for the end marker, and a scrollbar that
 * measured anything else would draw a thumb against a length nothing else
 * agrees with.
 */
export function contentEndTick(): number {
  const view = useArrangement.getState().view;
  if (view === undefined) return 0;
  return Math.max(view.lengthTicks, view.contentEndTicks);
}

/**
 * ⛔ **Home: back to bar 1** — owner's requirement.
 *
 * ⚠ It scrolls the view and does **not** move the playhead. A producer who
 * zoomed in on bar 40 wants to see bar 1, and losing their position while doing
 * it is a second, unasked-for change.
 */
export function scrollToStart(): void {
  scrollToTick(0);
}

/** ⛔ **End: the end of the content, at the right-hand edge.** */
export function scrollToEnd(): void {
  scrollToTick(Math.max(0, contentEndTick() - visibleTickSpan()));
}

/** Scrolls the track list. */
export function scrollTracksBy(delta: number, max: number): void {
  useArrangement.setState((state) => ({
    scrollY: Math.min(Math.max(0, max), Math.max(0, state.scrollY + delta)),
  }));
}

/** Chooses the snap grid. */
export function setSnap(snap: SnapMode): void {
  useArrangement.setState({ snap });
}

/** Chooses the tool the pointer performs. */
export function setTool(tool: Tool): void {
  useArrangement.setState({ tool });
}

/** How many ticks the current grid division is. */
/**
 * A snap grid, and the tick it is counted from.
 *
 * ⚠ One value rather than two numbers, because half of it is useless: a
 * caller given only the spacing snaps from tick zero, which is the bug `gridAt`
 * exists to fix.
 */
export interface Grid {
  /** How far apart the lines are, in ticks. */
  readonly grid: number;
  /** The tick they are counted from — where this metre section starts. */
  readonly from: number;
}

/**
 * The grid at a tick, **and the tick it is measured from**.
 *
 * ⛔ **A bar line in a 6/8 section is counted from where the 6/8 STARTS.**
 * Snapping to a multiple of the grid from tick 0 only agrees with the ruler
 * while every signature divides the distance to the change — and 4/4 to 6/8 at
 * bar 33 does not, so a producer saw bar lines drawn in one place and clips land
 * between them. The ruler gets its bars from Rust, which counts them properly;
 * this is the half that did not.
 */
export function gridAt(atTick: number): Grid {
  const state = useArrangement.getState();
  const view = state.view;
  if (view === undefined) return { grid: 0, from: 0 };
  // ⛔ **The signature IN FORCE at that tick, not the first one in the map.**
  // A session that starts in 4/4 and changes to 6/8 at bar 33 snapped the whole
  // arrangement to 4/4 for ever: every clip a producer dragged in the 6/8
  // section landed between its beats. `timeSigMap` is ordered by tick, so the
  // last mark at or before the tick is the one that governs.
  const signature = signatureAt(atTick, view.timeSigMap);
  return {
    grid: snapTicks(state.snap, signature, view.ppq, state.pixelsPerTick),
    from: signature.tick,
  };
}

/** A tick, snapped to the grid in force **where it lands**. */
export function snapTick(tick: number): number {
  const { grid, from } = gridAt(tick);
  return snapWithin(tick, grid, from);
}

/**
 * ⛔ **What an editor key does to the arrangement** — TASK-054.
 *
 * ⛔ **The arrangement is the gesture layer's FIRST consumer, and that is the
 * point of the task.** *"Written once and consumed by the piano roll, the drum
 * grid, the automation lane and the arrangement — a second implementation of
 * any of these is a defect."* A layer nothing drives is trap 8 with extra
 * steps, so this is what makes it real before the piano roll exists.
 *
 * ⚠ **The chord is not decided here.** `lib/shortcuts` resolved it, honouring
 * whatever the producer rebound; `gestures/commands` said what it means. This
 * only knows what a clip is.
 *
 * ⚠ Every branch is **one operation and one undo press**, as FR-021 requires
 * of every item in its list.
 */
export function runEditorCommand(command: EditorCommand): void {
  const state = useArrangement.getState();
  const view = state.view;
  if (view === undefined) return;

  switch (command.kind) {
    case 'selectAll':
      // ⚠ Everything LOADED, which is the window plus its margin rather than
      // the whole project. Selecting four hundred thousand clips a producer
      // cannot see, to delete them with one more press, is not what they asked
      // for — and the window is what "all" means on a virtualised surface.
      selectClips(state.clips.map((clip) => clip.id));
      return;

    case 'clearSelection':
      selectClips([]);
      return;

    case 'delete': {
      if (state.selection.length === 0) return;
      const clips = [...state.selection];
      selectClips([]);
      void edit({ do: 'removeClips', clips });
      return;
    }

    case 'duplicateAfter':
    case 'duplicateInPlace': {
      const chosen = state.clips.filter((clip) => state.selection.includes(clip.id));
      if (chosen.length === 0) return;
      const offset = duplicateOffset(
        command.kind,
        chosen.map((clip) => ({ start: clip.startTick, length: clip.lengthTicks })),
      );
      void edit({
        do: 'copyClips',
        moves: chosen.map((clip) => ({
          clip: clip.id,
          track: clip.trackId,
          startTick: clip.startTick + offset,
        })),
      });
      return;
    }

    case 'nudge': {
      const chosen = state.clips.filter((clip) => state.selection.includes(clip.id));
      if (chosen.length === 0) return;
      const order = view.tracks.map((track) => track.id);

      void edit({
        do: 'moveClips',
        moves: chosen.map((clip) => {
          // ⚠ **By the SNAP, not by a tick.** FR-021 says *nudge by snap*, so
          // it follows whatever grid the producer set — and the grid is read
          // where the clip actually is, so a nudge inside a 6/8 section moves
          // by a 6/8 bar.
          const { grid } = gridAt(clip.startTick);
          const step = command.steps * Math.max(1, grid);
          const lane = order.indexOf(clip.trackId);
          // ⚠ Clamped at both ends rather than wrapping: a clip nudged off
          // the top of the track list reappearing at the bottom is a move
          // nobody asked for.
          const landed =
            lane === -1
              ? clip.trackId
              : (order[clampLane(lane + command.lanes, order.length)] ?? clip.trackId);
          return {
            clip: clip.id,
            track: landed,
            // ⚠ Never before the start of the timeline — the model refuses a
            // negative tick, and a nudge that silently did nothing at bar 1
            // would be worse than one that stops there.
            startTick: Math.max(0, clip.startTick + step),
          };
        }),
      });
      return;
    }

    default:
      return;
  }
}

/** A lane index, kept inside the track list. */
function clampLane(at: number, count: number): number {
  return Math.min(Math.max(at, 0), Math.max(0, count - 1));
}

/** Replaces the selection. */
export function selectClips(ids: readonly string[]): void {
  useArrangement.setState({ selection: [...ids] });
}

/** Adds to or removes from the selection — `Shift`/`Ctrl`-click. */
export function toggleClip(id: string): void {
  useArrangement.setState((state) => ({
    selection: state.selection.includes(id)
      ? state.selection.filter((other) => other !== id)
      : [...state.selection, id],
  }));
}

/** Moves the playhead. ⚠ In ticks; the transport counts in subticks. */
export async function locateTick(tick: number): Promise<void> {
  await callBackend('transport_locate', {
    subticks: Math.max(0, Math.round(tick)) * SUBTICKS_PER_TICK,
  });
}

/** ⚠ Tests only. */
export function resetArrangementForTest(): void {
  asked.clear();
  canvasWidth = 1200;
  useArrangement.setState({
    view: undefined,
    clips: [],
    window: { from: 0, to: 0 },
    outlines: {},
    peaks: {},
    selection: [],
    pixelsPerTick: DEFAULT_PIXELS_PER_TICK,
    scrollTicks: 0,
    scrollY: 0,
    snap: 'adaptive',
    tool: 'pointer',
    problem: undefined,
  });
}

/**
 * ⛔ **Puts a recording on a track** — TASK-049.
 *
 * ⚠ `path` is what a drag from Ronin's own File Explorer will carry. Until that
 * panel exists, `undefined` opens the native picker — the same property that
 * makes a picker's result trustworthy anywhere else in the product: a page can
 * hand a command any string, but it cannot pick a file for somebody.
 *
 * ⛔ **Audio onto audio tracks.** Rust refuses anything else with a sentence,
 * and the cursor refuses it before the drop — the rule is in both places
 * because one of them is what stops the mistake and the other is what makes the
 * refusal true.
 */
export async function importAudio(track: string, startTick: number): Promise<boolean> {
  // ⛔ **No path argument, deliberately.** `arrangement_import` takes none — see
  // its note. The producer picks the file in a native dialog, which is the only
  // thing that makes a path trustworthy.
  const { value, error } = await callBackendResult<SeamState | null>('arrangement_import', {
    track,
    startTick: Math.max(0, Math.round(startTick)),
  });
  if (error !== undefined) {
    useArrangement.setState({ problem: error });
    return false;
  }
  // ⚠ `null` is a cancelled picker, not a failure.
  if (value === undefined || value === null) return false;
  absorb(value);
  await reloadClips(true);
  return true;
}

/**
 * ⛔⛔ **LANDS A DRAG OF FILES** — TASK-049.
 *
 * ⚠ **No path crosses, and that is the whole shape of this feature.** Rust
 * holds what the operating system dropped; this hands it the two numbers only
 * the page knows — which track and which tick. `track` is `null` for empty
 * ground, which makes a track of the file's own kind named after it.
 *
 * ⚠ It answers `false` for a drop Rust refused *and* for one it had nothing to
 * land, because neither changed the project and the caller does the same thing
 * with both.
 */
export async function dropFiles(track: string | null, startTick: number): Promise<boolean> {
  try {
    const value = await landDrop(track, startTick);
    // ⚠ `null` is a drag that had already gone — released outside the window,
    // or belonging to another one. Not a failure.
    if (value === undefined || value === null) return false;
    absorb(value);
    // ⛔ **Forced**, because a dropped file's clip is new content: without it
    // the canvas would draw the clip and no waveform until something else
    // invalidated the cache.
    await reloadClips(true);
    return true;
  } catch (reason) {
    useArrangement.setState({
      problem: reason instanceof Error ? reason.message : String(reason),
    });
    return false;
  }
}

/**
 * Puts a marker on the timeline.
 *
 * ⚠ **The whole set is replaced**, because that is the shape the model's one
 * compound field takes — see `ProjectField::Markers`. It is still one operation
 * and one undo press.
 */
export async function addMarker(tick: number, name: string): Promise<void> {
  const view = useArrangement.getState().view;
  if (view === undefined) return;
  const markers = [
    ...view.markers.filter((marker) => marker.tick !== Math.round(tick)),
    { tick: Math.max(0, Math.round(tick)), name, color: 0x00fb_bf24 },
  ].sort((left, right) => left.tick - right.tick);
  await edit({ do: 'setMarkers', markers });
}

/** Takes a marker off the timeline. */
export async function removeMarker(tick: number): Promise<void> {
  const view = useArrangement.getState().view;
  if (view === undefined) return;
  await edit({ do: 'setMarkers', markers: view.markers.filter((m) => m.tick !== tick) });
}

/**
 * Sets the tempo at the start of the project.
 *
 * ⚠ **The mark at tick zero, not the whole map.** A producer typing in the
 * tempo field means "this session is at 128", and replacing the map would throw
 * away every tempo change they had drawn.
 */
export async function setTempo(bpm: number): Promise<void> {
  const view = useArrangement.getState().view;
  if (view === undefined) return;
  const map =
    view.tempoMap.length === 0
      ? [{ tick: 0, bpm, curve: 'instant' as const }]
      : view.tempoMap.map((mark, at) => (at === 0 ? { ...mark, bpm } : mark));
  await edit({ do: 'setTempoMap', map });
}

/** Sets the time signature at the start of the project. */
export async function setTimeSignature(numerator: number, denominator: number): Promise<void> {
  const view = useArrangement.getState().view;
  if (view === undefined) return;
  const map =
    view.timeSigMap.length === 0
      ? [{ tick: 0, numerator, denominator }]
      : view.timeSigMap.map((mark, at) => (at === 0 ? { ...mark, numerator, denominator } : mark));
  await edit({ do: 'setTimeSigMap', map });
}

/**
 * ⛔⛔ **RE-ROLL THE PROJECT'S SEED — the door six devices were waiting for.**
 *
 * ▶ `Feint`, `Wear`, `Filings`, `Muster` and the others draw every random
 * decision from `rng::stream(project seed ^ their own, domain)`. The seed has
 * been in the model since Phase 3 and **nothing in the interface could change
 * it**, so all six had exactly one behaviour each and no test could see it.
 *
 * ⚠ **The number is generated HERE and passed in.** An operation that rolled
 * its own would not replay: the log is what makes undo exact, and an operation
 * that answered differently on every application would make a re-opened project
 * sound different from the one that was saved.
 *
 * ⚠ **Below 2⁵³**, because a seed crosses to Rust as a JSON number and a `u64`
 * larger than that is not exactly representable — the round trip would change
 * it, and a seed that changed on save is worse than no seed.
 */
export async function rerollSeed(): Promise<void> {
  const seed = Math.floor(Math.random() * Number.MAX_SAFE_INTEGER);
  await edit({ do: 'rerollSeed', seed });
}

/**
 * ⛔ **Folds a track into a group, or takes it out of one** — TASK-050.
 *
 * ⚠ Refused with a sentence when it would make a track its own ancestor. A
 * cycle is silence plus an unbounded walk, and it is caught in the model rather
 * than discovered in the mixer.
 */
export async function setTrackParent(track: string, parent: string | null): Promise<void> {
  await edit({ do: 'setTrackParent', track, parent });
}
