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

import { create } from 'zustand';

import type { Admitted } from '../bindings/Admitted';
import type { ArrangementClip } from '../bindings/ArrangementClip';
import type { ArrangementEdit } from '../bindings/ArrangementEdit';
import type { MarkerAction } from '../bindings/MarkerAction';
import type { PatternOutline } from '../bindings/PatternOutline';
import type { Peaks } from '../bindings/Peaks';
import type { SeamState } from '../bindings/SeamState';
import { callBackend, callBackendResult } from '../lib/backend';
import type { TransportReading } from '../lib/meterBridge';
import { duplicateOffset, type EditorCommand } from '../components/editors/gestures';
import { signatureAt, snapTicks, snapWithin, type SnapMode } from '../lib/bars';
import { coalesced } from '../lib/coalesced';

import {
  absorb,
  projectMovedUnder,
  seamClipRevision,
  useArrangement,
  whenClipsMove,
  DEFAULT_PIXELS_PER_TICK,
  type Tool,
} from './seam';
import { commitSeam } from './commit';
import { fetchLanded, landDrop } from './drop';
import { markPass } from './passmark';
import { whenPeerEdits, whenProjectArrives } from './room';

export { useArrangement, DEFAULT_PIXELS_PER_TICK, TOOLS, type Tool } from './seam';

/**
 * ⛔ **Subticks per tick, mirrored from `wavelyne_audio::transport`.**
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
 * How much room [[zoomToFit]] leaves past the end of the song.
 *
 * ⚠ **Four per cent, so the end marker lands INSIDE the canvas.** Fitting
 * exactly puts it on the last column of pixels, where the ruler's 2 px bar and
 * its grab triangle are half clipped — and that marker is the one thing a
 * producer pressed *fit* in order to look at.
 */
const FIT_MARGIN = 0.04;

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
 *
 * ⛔⛔ **AND THE CLIPS ARE READ ONLY WHEN THEY MOVED** — TASK-368A. ▶ This read
 * them every time, and `state/windows.ts` calls it for every change another
 * window makes — so a fader dragged in a detached mixer was a clip read here
 * per frame. ⚠ The answer's clip revision decides: `absorb` fetches the window
 * when it moved, and [[clipsCaughtUp]] reads it when nothing has yet.
 */
export async function refreshArrangement(): Promise<void> {
  absorb(await callBackend<SeamState>('arrangement_state'));
  await clipsCaughtUp();
}

/**
 * ⛔ **The one door from a gesture to the model.**
 *
 * ⚠ `callBackendResult` — through `commitSeam` — not `callBackend`: every
 * refusal here is a sentence a producer can act on — the two-hour ceiling, a fold that would make a track its
 * own parent, a pattern dropped on an audio track. Swallowing them leaves a drag
 * that appears to do nothing, which is the failure this application is least
 * allowed to have with somebody's arrangement.
 */
export async function edit(change: ArrangementEdit): Promise<boolean> {
  // ⛔ **Through `commitSeam`** — DRIFT, code review 2026-09-24. This left
  // clearing its refusal to `absorb`, which did it on ANY newer answer, so a
  // peer's edit or a drag sent before the refused one wiped the sentence. See
  // `state/commit.ts` for the rule.
  if (!(await commitSeam('arrangement_edit', { edit: change }, refuseArrangement))) return false;
  // ⚠ `commitSeam` has absorbed the answer, so it is not handed on.
  await projectChanged();
  return true;
}

/**
 * ⛔⛔ **A COMMAND CHANGED THE PROJECT, AND EVERYTHING THIS WINDOW DRAWS OF IT
 * CATCHES UP** — `/code-review`, 2026-10-28; TASK-368A.
 *
 * ▶ Three things follow a change: the seam lands (`absorb`), the clip window is
 * fetched again — a separate read, see [[refreshArrangement]] — and whatever is
 * open re-reads itself (`projectMovedUnder`). ⚠ Each door wrote its own pair
 * and the pairs had drifted, so M1 routed eleven doors through here — and the
 * audio editor, the piano roll and a landed take were still not among them.
 *
 * ⛔⛔ **The clip window is no longer this function's to fetch** (TASK-368A).
 * Every answer says which clips it is about (`clipRevision`), and `absorb`
 * fetches the window when that moves — for every door, this window's or a
 * peer's, whether or not it comes through here. ⚠ So an undo of a fader move
 * reads no clips, where it used to read them all; this only waits for the read
 * the change started, so `await edit(…)` still means the clips are drawn.
 *
 * ⛔ **What is still this function's: the open editors.** ▶ They are NOT
 * followed on the revision, because an undo of a knob turn must reach the open
 * device panel and moves no clip, and a follow per clip-moving answer would
 * read the roll twice for every note it drew itself. A door that can change
 * what an editor or a panel draws comes through here.
 *
 * `answer` is the seam the command answered with, absorbed here — ⚠ left out by
 * a caller whose `commitSeam` already absorbed it. ⚠ **Not for what the room
 * hands this window**: its two doors at the foot of this module absorb with
 * `local: false`, which follows the open editors itself (IT1).
 */
export async function projectChanged(answer?: SeamState): Promise<void> {
  if (answer !== undefined) absorb(answer);
  // ⛔ **An open editor follows** — CRA1, 2026-09-24. A trim, a fade or a clip
  // gain made here changes the clip the audio editor is drawing, and its next
  // trim was computed from the view before this one; an undo or an open changes
  // it without passing any editor's own door. See `seam.ts`'s
  // `projectMovedUnder`.
  //
  // ⚠ **Started FIRST, and not awaited** (`/code-review`, 2026-10-28). It came
  // after the clip read was awaited, so the open editors waited a round trip,
  // or for ever if the read stalled. The editors re-read the backend, never the
  // clip window, so the two run together; the follow is coalesced, as it was.
  projectMovedUnder();
  await clipsCaughtUp();
}

/**
 * ⛔ **One clip read in flight, and at most one more owed after it** —
 * `lib/coalesced.ts`, which `seam.ts`'s `projectMovedUnder` uses for the same
 * reason.
 *
 * ⚠ A burst of clip-moving answers — a peer's comp swipe, a stroke of the
 * blade across many clips, a burst of undo — must be one read out and one owed,
 * not one each. ⚠ The promise settles once a read sent after the caller's
 * change has landed.
 */
const clipReadAfterChange = coalesced(() => reloadClips(true));

/**
 * ⛔ **The clip revision the drawn clip window was read at**, or `undefined`
 * when what is drawn was read at none — see [[clipsCaughtUp]]. ⚠ Set only when
 * a read is DRAWN: a read that was dropped or answered nothing leaves it where
 * it was, so the next door asks again.
 */
let drawnFor: string | undefined;

/**
 * ⛔⛔ **THE CLIP WINDOW IS THE PROJECT'S, WITHOUT A SECOND READ** — TASK-368A.
 *
 * ▶ The read a change needs is usually already out: `absorb` started it when
 * the answer's clip revision moved. ⚠ So this waits for that one — never
 * `run()`, which owes a second read when one is out — and reads only when what
 * is drawn is not of the revision this window holds: nothing read yet, a read
 * that failed, or the caches forgotten (an open, a branch, a room's project).
 *
 * ⚠ **An answer that named no revision cannot say the clips stood still** — a
 * build older than the field — so the door that changed the project is taken
 * at its word and the window is read, as before TASK-368A. ⛔ AT ONCE, not after
 * the read in flight: that one was sent before the change, and waiting for it
 * would draw it — a dragged clip where it had been, for a round trip.
 *
 * ⚠ With a revision, waiting is safe: a read sent at an older one was dropped
 * when `absorb` saw it move, and one sent at this one is of these clips.
 */
async function clipsCaughtUp(): Promise<void> {
  if (seamClipRevision() === undefined) return reloadForChange();
  await clipReadAfterChange.idle();
  const revision = seamClipRevision();
  if (revision === undefined || drawnFor !== revision) await reloadForChange();
}

/*
 * ⛔⛔ **WHERE `absorb`'S REVISION REACHES THE CLIP WINDOW** — TASK-368A.
 *
 * ⚠ Registered rather than imported the other way, like the room's doors at
 * the foot of this module: `state/seam.ts` is imported by this one and cannot
 * import it back. ⚠ Through [[reloadForChange]], so a read sent before the
 * change never lands over it.
 */
whenClipsMove(() => {
  void reloadForChange();
});

/**
 * ⛔⛔ **A CHANGE DROPS THE CLIP READ IN FLIGHT, AND OWES THE NEXT ONE** —
 * `/code-review`, 2026-10-28.
 *
 * ▶ Every edit's forced read used to bump [[newestRequest]], so the reply of a
 * read sent before the edit was dropped. ⚠ Coalesced, a change that lands while
 * a read is out (a peer's operation sent it) only owes the next read, and the
 * one out still landed: a dragged clip drew where it had been for a round trip,
 * and after an open the old project's sources refilled the outline and peak
 * caches. ⚠ So the counter moves here, before the read is owed: the reply out
 * is no longer the newest and is dropped, and the owed read is the one drawn.
 * With nothing out, the read this starts moves it again and nothing changes.
 */
function reloadForChange(): Promise<void> {
  newestRequest += 1;
  return clipReadAfterChange.run();
}

/**
 * ⚠ **Where every arrangement gesture shows a refusal — one function, not an
 * arrow per call**, because `commitSeam` keeps its ordering per `refuse`. ⛔ The
 * arrangement picker's edits (`state/arrangements.ts`) show theirs here too.
 */
export function refuseArrangement(problem: string | undefined): void {
  useArrangement.setState({ problem });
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

/**
 * Fetches the clips for the visible span, if the one we have does not cover it.
 *
 * ⚠ `force` is for after an edit, where the clips changed without the window
 * moving.
 */
export async function reloadClips(force = false): Promise<void> {
  const state = useArrangement.getState();
  const view = state.view;
  if (view === undefined) return;

  const span = visibleTicks(canvasWidth);
  const margin = span * WINDOW_MARGIN;
  const from = Math.max(0, Math.floor(state.scrollTicks - margin));
  const to = Math.ceil(state.scrollTicks + span + margin);

  if (!force && from >= state.window.from && to <= state.window.to) return;

  // ⚠ The revision the read is SENT at: Rust answers with the clips as they
  // stand now, so the window drawn from this reply is of this revision even if
  // a newer one has been absorbed by the time it lands — and that one has a
  // read of its own coming.
  //
  // ⚠ **And only when it was asked with the LIVE view's tracks.** Session Rewind
  // puts a replay's view in the store without absorbing it; a scroll during a
  // scrub reads the window for the past's track list, and *Return to now* must
  // then read it again — so that read is drawn for no revision.
  const revision = seamClipRevision();
  const drawnAt = view.clipRevision === revision ? revision : undefined;
  const tracks = view.tracks.map((track) => track.id);
  if (tracks.length === 0) {
    newestRequest += 1;
    drawnFor = drawnAt;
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
  drawnFor = drawnAt;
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
 *
 * ⛔⛔ **KEYED BY SOURCE AND THE SOURCE'S OWN TOKEN** — TASK-368A, then M2's
 * `/simplify`, 2026-10-30. ▶ It was a set of source ids, cleared only when a
 * project was replaced — so a note written in the roll changed the pattern and
 * the arrangement went on drawing the outline from before it, for the rest of
 * the session. ▶ TASK-368A keyed it by the project's one clip revision, which
 * fixed that and cost the opposite: a clip nudged, or one note in one pattern,
 * asked again for the outline and the waveform of every source in the window.
 * ⚠ Each clip now carries its source's token (`ArrangementClip.sourceRevision`,
 * Rust's `arrangement::source_revision`), which moves only when what the source
 * draws moves — so a clip move asks for nothing, and a note for its own
 * pattern's outline alone. ⚠ What is drawn stays drawn until the new answer
 * lands — emptied first, every clip on screen would draw blank for a round trip.
 */
const asked = new Map<string, string | undefined>();

/** ⚠ Whether `source` was asked for at `token` and not given back since. */
function askedAt(source: string, token: string | undefined): boolean {
  return asked.has(source) && asked.get(source) === token;
}

/**
 * ⚠ **The token `source` is drawn at now**, from the clip window — or
 * `undefined` when no clip in it shows `source` (an editor opened on a clip
 * scrolled off screen), which is a token nobody can vouch for.
 */
function tokenOf(source: string): string | undefined {
  return useArrangement.getState().clips.find((clip) => clip.sourceId === source)?.sourceRevision;
}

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
 *
 * ⚠ **And what is drawn is drawn for no revision now** (TASK-368A), so the
 * next [[clipsCaughtUp]] reads the window again and refills what this emptied.
 * Every caller follows it with one — `projectChanged`, or the room's door.
 */
export function forgetLoadedContent(): void {
  asked.clear();
  drawnFor = undefined;
  useArrangement.setState({ outlines: {}, peaks: {} });
}

async function loadContentFor(clips: readonly ArrangementClip[]): Promise<void> {
  const midi = new Set<string>();
  const audio = new Set<string>();
  /** Each source's token as this window drew it — every clip of a source carries the same. */
  const tokens = new Map<string, string | undefined>();
  for (const clip of clips) {
    if (askedAt(clip.sourceId, clip.sourceRevision)) continue;
    tokens.set(clip.sourceId, clip.sourceRevision);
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
  for (const [source, token] of tokens) asked.set(source, token);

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
  //
  // ⛔ **And an answer lands only while its ask is still the newest for that
  // source** (TASK-368A). ▶ Asked again per token, two asks for one source can
  // be out at once and the older can answer last — drawing the notes from
  // before an edit over the ones after it. ⚠ A forget in between owns the
  // source too: the project the answer belongs to is gone.
  const gotOutlines: Record<string, PatternOutline> = {};
  for (const [source, outline] of outlines) {
    if (!askedAt(source, tokens.get(source))) continue;
    if (outline === undefined) asked.delete(source);
    else gotOutlines[source] = outline;
  }
  const gotPeaks: Record<string, Peaks> = {};
  for (const [source, found] of peaks) {
    if (!askedAt(source, tokens.get(source))) continue;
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
 *
 * ⚠ **Held only while it is of the source's token** (TASK-368A, then M2's
 * `/simplify`), the rule `loadContentFor` keeps. A source no clip in the window
 * shows has no token anybody can vouch for, so it is asked again. ⚠ A fetch
 * that fails hands back what was held: the same file's picture from before a
 * change is truer than a blank editor.
 */
export async function peaksFor(source: string): Promise<Peaks | undefined> {
  const token = tokenOf(source);
  const held = useArrangement.getState().peaks[source];
  if (held !== undefined && token !== undefined && askedAt(source, token)) return held;

  const found = await callBackend<Peaks>('arrangement_peaks', { source });
  if (found === undefined) return held;
  // ⚠ Kept only if the source did not move while it was out: the window's ask
  // at the newer token is coming, and its answer is the one to keep.
  if (tokenOf(source) !== token) return found;
  // ⚠ Marked asked, or the next `loadContentFor` fetches it all over again.
  asked.set(source, token);
  useArrangement.setState((state) => ({ peaks: { ...state.peaks, [source]: found } }));
  return found;
}

/** ⛔ How much one press of a zoom key multiplies by — the toolbar's and the zoom bar's. */
export const KEY_ZOOM_STEP = 1.4;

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
  holdFollow();
  // The tick the pointer is over, before and after.
  const tickUnder = state.scrollTicks + pointerX / before;
  const scrollTicks = Math.max(0, tickUnder - pointerX / after);
  useArrangement.setState({ pixelsPerTick: after, scrollTicks });
  void reloadClips();
}

/**
 * ⛔⛔ **THE VIEW SET TO A SPAN, ONE END HELD** — TASK-437P, the zoom bar's ends.
 *
 * ▶ Owner, 2026-11-04: *"a horizontal scrollbar above the arrangement view that
 * you can click and scroll into to enlarge and retract the size of the
 * arrangement view's zoom"*. A drag of the thumb's right end zooms about its
 * left (`keep: 'start'`), of its left end about its right (`keep: 'end'`).
 * ⚠ Clamped to the zoom's range, and the HELD end stays put when it clamps —
 * an end that reached the floor stops, it does not drag the other one with it.
 */
export function setViewSpan(fromTick: number, toTick: number, keep: 'start' | 'end'): void {
  const span = Math.max(1, toTick - fromTick);
  const pixelsPerTick = Math.min(
    MAX_PIXELS_PER_TICK,
    Math.max(MIN_PIXELS_PER_TICK, canvasWidth / span),
  );
  const scrollTicks =
    keep === 'start' ? Math.max(0, fromTick) : Math.max(0, toTick - canvasWidth / pixelsPerTick);
  const state = useArrangement.getState();
  if (state.pixelsPerTick === pixelsPerTick && state.scrollTicks === scrollTicks) return;
  holdFollow();
  useArrangement.setState({ pixelsPerTick, scrollTicks });
  void reloadClips();
}

/** Scrolls the timeline, never past the beginning. */
export function scrollTicksBy(delta: number): void {
  holdFollow();
  useArrangement.setState((state) => ({
    scrollTicks: Math.max(0, state.scrollTicks + delta),
  }));
  void reloadClips();
}

/**
 * Scrolls to an absolute tick.
 *
 * ⛔ **This is the PRODUCER's door, and it hands them the view.** Everything a
 * producer can do to move the view goes through here or through
 * [[scrollTicksBy]] — the wheel, the scrollbar's thumb, its arrows, Home, End
 * and [[zoomToFit]] — and following has to lose to all of them; see
 * [[holdFollow]]. [[keepPlayheadInView]] moves the view through [[moveViewTo]]
 * instead, which is the same scroll without the latch: a follow that came back
 * through this door would suspend itself on its own page and never move again.
 */
export function scrollToTick(tick: number): void {
  holdFollow();
  moveViewTo(tick);
}

/** Moves the view, without handing it to the producer. See [[scrollToTick]]. */
function moveViewTo(tick: number): void {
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

/**
 * ⛔⛔ **THE WHOLE SONG ON SCREEN, IN ONE PRESS.**
 *
 * ▶ Owner's report, 2026-09-05: *"i forgot exactly how to zoom out, but i need
 * to be able to zoom out farther to see the entire song if it is only 3-5
 * minutes long, i should not be able to see only a small portion of the entire
 * track."*
 *
 * ## ⛔ The floor was NOT what stopped them, and the arithmetic says so
 *
 * A new project is five minutes long (`length::DEFAULT_LENGTH_MINUTES`). At
 * 960 PPQ and 120 BPM a second is 1 920 ticks, so five minutes is **576 000
 * ticks**; fitting them across an 800 px canvas needs 800 / 576 000 =
 * **0.00139** pixels a tick, and [[MIN_PIXELS_PER_TICK]] is **0.0008**. The
 * floor already shows 1 000 000 ticks — **8.7 minutes** — so a producer who
 * reached it would have seen the whole song with room to spare.
 *
 * ⚠ **And the floor is a memory budget, not an eyesight setting.**
 * [[reloadClips]] fetches the visible span plus half a screen either way, and
 * FR-013's project is 200 tracks × 2 000 clips; widening the floor tenfold
 * makes the clip window the whole project, which is the shape this module's
 * header names as the mistake the window exists to avoid. ⚠ `barsBetween` also
 * stops at 4 096 lines, so past about four thousand bars in view the ruler
 * would simply stop drawing part-way across. Both say leave it alone.
 *
 * ## ⛔ What was missing is a way to GET there
 *
 * From the opening zoom to the floor is `ln(0.05 / 0.0008) / ln(1.4)` ≈
 * **twelve presses** of a glyph button, and nothing in the interface says
 * `Ctrl`+wheel exists. *"i forgot exactly how to zoom out"* is a
 * discoverability report, and the answer that does not need a remembered
 * gesture is one control that does the whole job.
 *
 * ⚠ **It measures [[contentEndTick]]** — the same `max(lengthTicks,
 * contentEndTicks)` the canvas draws its end marker at and the scrollbar sizes
 * its thumb against — so *the whole song* is the real end and not a guess.
 */
export function zoomToFit(): void {
  const end = contentEndTick();
  // ⚠ No project, or a length of nothing: `canvasWidth / 0` is `Infinity`, and
  // there is nothing on screen to fit anyway.
  if (!(end > 0)) return;
  const want = canvasWidth / (end * (1 + FIT_MARGIN));
  const pixelsPerTick = Math.min(MAX_PIXELS_PER_TICK, Math.max(MIN_PIXELS_PER_TICK, want));
  // ⚠ **A producer view gesture, so it hands the view to them** like every
  // other one. A project longer than the floor can show does not wholly fit,
  // and following would page straight away from the answer they just asked for.
  //
  // ⚠ **It costs nothing in the ordinary case**, and that is the point of the
  // re-catch being unconditional on the transport: fitting a song whose
  // playhead is already on screen — which is every fit of a song that fits —
  // has following back on the next frame, stopped or rolling.
  holdFollow();
  useArrangement.setState({ pixelsPerTick, scrollTicks: 0 });
  void reloadClips();
}

// ── Following the playhead ──────────────────────────────────────────────────

/**
 * ⛔⛔ **WHETHER THE VIEW FOLLOWS THE PLAYHEAD.**
 *
 * ▶ Owner's report, 2026-09-05: *"there should be a way to enable/disable
 * following the playahead as it's going through the arrangement view."*
 *
 * ⚠ **Its own store rather than a field on `ArrangementStore`.** That one is
 * declared in `state/seam.ts` and holds what a `SeamState` lands in — the
 * projection of the model, which `absorb` overwrites wholesale. This is not
 * part of the project: it is what this producer wants *this window* to do, and
 * an answer from Rust must not be able to change it.
 *
 * ⚠ **On by default**, for the reason `preferences.keyboardOpen` is: a
 * behaviour that defaults to off is one most producers never find, and every
 * DAW follows by default. A producer who turns it off means it.
 *
 * ⛔ **NOT PERSISTED, and the whole recipe is written down here so nobody has
 * to rediscover it.** ▶ The adversarial review is right that it *should* be —
 * a producer who switches this off, works for an hour and quits gets it back on
 * at the next launch — and it is left undone only because `state/preferences.ts`
 * belongs to another agent in this working tree, not because it is hard.
 *
 * ⚠ **No Rust-side change is needed**, which was the condition: `preferences_write`
 * takes the whole document as one string and `usePreferences.update` derives what
 * it writes from `DEFAULTS`, so it is three lines in that module —
 *
 * ```ts
 * readonly followPlayhead: boolean;          // on `Preferences`, beside keyboardOpen
 * followPlayhead: true,                      // in DEFAULTS
 * followPlayhead: source.followPlayhead !== false,   // in parsePreferences
 * ```
 *
 * ⚠ **`!== false`, like `keyboardOpen` and unlike a `=== true` flag**, because the
 * safe direction here is *on*: a missing key, a document written by an older
 * build or a hand-edited `"followPlayhead": "no"` must not silently take a
 * behaviour away that the producer never switched off.
 *
 * ⛔ **And a REAL reader, not a mention.** `preferences.read.test.ts` scans the
 * source for `\bfollowPlayhead\b`, and neither `useFollowPlayhead` nor
 * `setFollowPlayhead` matches it — the capital `F` is what saves that gate from
 * being one that matches its own text. The reader belongs in `Arrangement`: a
 * mount effect calling `setFollowPlayhead(usePreferences.getState().followPlayhead)`
 * and `usePreferences.getState().update({ followPlayhead: next })` beside the
 * toggle's `setFollowPlayhead`.
 *
 * ⚠ **`following` is the field to persist and `suspended` is NOT** — the first
 * is what the producer chose, the second is where they happen to be looking
 * this minute, and restoring it would open a session with following inert.
 */
export interface FollowStore {
  /** Did the producer ask for the view to follow the playhead? */
  readonly following: boolean;
  /**
   * ⛔ **Is the view theirs for the moment?** See [[holdFollow]].
   *
   * ⚠ **Drawn, not hidden.** The toolbar's toggle shows `following &&
   * !suspended` — *is it following right now* rather than *was the setting
   * ever switched on* — because a producer who cannot see that following has
   * stepped aside has no way to tell it from following being broken.
   */
  readonly suspended: boolean;
}

export const useFollowPlayhead = create<FollowStore>(() => ({
  following: true,
  suspended: false,
}));

/**
 * Turns following on or off — the toolbar's toggle.
 *
 * ⛔ **Switching it ON is also the explicit RE-CATCH.** A producer whose view
 * is held (see [[holdFollow]]) sees an unpressed toggle, and pressing it has to
 * mean *follow now*, not *set a flag that is already set and change nothing*.
 */
export function setFollowPlayhead(following: boolean): void {
  useFollowPlayhead.setState(following ? { following, suspended: false } : { following });
}

/**
 * ⛔⛔ **THE PRODUCER MOVED THE VIEW. IT IS THEIRS UNTIL THE PLAYHEAD COMES
 * BACK TO IT.**
 *
 * ⛔ **A latch, and it replaced a 1 200 ms timer.** ▶ Found by the adversarial
 * review of the first version: a timed hold does not mean *"following loses to
 * the producer"*, it means *"the producer's scroll is UNDONE 1.2 seconds
 * later"* — and undone into a page, because the playhead is off screen
 * precisely *because* they scrolled away from it. Shift-wheel back to bar 5 to
 * read a clip name during playback and the view snatched itself to bar 60
 * before you had finished reading, with no way to look at any other part of the
 * arrangement while it played except by turning following off altogether.
 *
 * ⚠ **What lifts it is the playhead arriving, not a clock.** Live switches
 * Follow off when the view is moved and Logic asks for a re-locate; this does
 * both without throwing the setting away. [[keepPlayheadInView]] lifts it on
 * three things and not one of them is a clock: the playhead arriving back
 * inside the view the producer chose (a loop wrapping round, a locate, a
 * rewind); the transport stopping, because holding the view is a *playback*
 * behaviour and the pass is over; and the toggle, which is the manual way to
 * say *follow now*.
 */
function holdFollow(): void {
  if (useFollowPlayhead.getState().suspended) return;
  useFollowPlayhead.setState({ suspended: true });
}

// ── A pointer gesture in flight ─────────────────────────────────────────────

/**
 * ⛔⛔ **A SURFACE WHOSE GESTURES ARE MEASURED AGAINST THE SCROLL.**
 *
 * ▶ Found by the adversarial review. The first version passed the *timeline
 * canvas's own* gesture into [[keepPlayheadInView]] as a boolean, and knew
 * nothing about the ruler beside it — which holds a second, independent gesture
 * ref for `scrub`, `end`, `loop-start`, `loop-end`, `loop-move` and
 * `loop-draw`. A follow that paged mid-drag committed `setLoop` — or
 * `setLength`, the project's own length — a whole screenful from where the
 * handle was released, and made a ruler scrub run away from the pointer at
 * gesture rate.
 *
 * ⛔ **So it is a union and a registry rather than a parameter, and that is the
 * point.** A boolean argument can be answered `false` by any caller and still
 * typecheck, which is exactly how the ruler ended up unguarded; asking the
 * registry itself means there is no argument left to get wrong. Every surface
 * whose gestures convert a pointer x through the current scroll belongs in this
 * union — adding one is a compiler error until it registers.
 */
export type GestureSurface = 'timeline' | 'ruler' | 'scrollbar';

const gesturing = new Set<GestureSurface>();

/**
 * ⛔ **Publishes whether a pointer gesture is in flight on one surface.**
 *
 * ⚠ **A set keyed by surface, not a count.** A count leaks: a `pointerdown`
 * whose `pointerup` never arrives — capture lost, the component unmounted
 * mid-drag — would leave the number above zero and following dead for the rest
 * of the session, which is the shape of defect this whole change is about.
 * Adding a surface twice is the same as adding it once, and the next completed
 * gesture on that surface clears it whatever happened to the last one.
 */
export function setGestureInFlight(surface: GestureSurface, inFlight: boolean): void {
  if (inFlight) gesturing.add(surface);
  else gesturing.delete(surface);
}

/**
 * ⛔ How far in from the left edge a paged view leaves the playhead.
 *
 * ⚠ A little lead rather than flush against the edge, so the bar the playhead
 * is about to leave is still readable — a page that lands it on column zero
 * throws away the context of what just played.
 */
const FOLLOW_LEAD = 0.08;

/**
 * ⛔⛔ **KEEPS THE PLAYHEAD IN VIEW — AND DOES NOT FIGHT FOR IT.**
 *
 * Called from the arrangement canvas's frame loop with the position the engine
 * published, which is the only thing that knows where the playhead actually
 * reached (see `state/meters.ts`; it is never interpolated).
 *
 * ⛔ **It PAGES, it does not chase.** While the playhead is anywhere on screen
 * this does *nothing at all*. That is what makes it liveable: a chase that
 * re-centred every frame would slide the arrangement under a producer trying to
 * read it, and it would fight every small scroll they made. Only when the
 * playhead leaves the view does the view jump, once, to put it near the left
 * edge — which is what Live and Logic do and what a producer expects.
 *
 * ⛔ **Four separate ways it declines**, and each of them is a defect if it is
 * missing: a pointer gesture is in flight on **any** surface whose gestures are
 * measured against the scroll; the producer turned it off; they moved the view
 * themselves and the playhead has not come back to it; or the transport is not
 * rolling.
 *
 * ⛔ **It takes no `busy` argument, deliberately** — see [[GestureSurface]].
 * The first version did, the ruler never passed one, and a boolean a caller can
 * answer `false` to is not a guard.
 */
export function keepPlayheadInView(playhead: TransportReading | null): void {
  // ⛔ **A gesture in flight beats everything below.** A clip drag, a marquee,
  // a blade stroke, a pencil span, a ruler scrub, a loop handle, the end
  // marker: every one of them is measured in pixels against the *current*
  // scroll, so moving the view underneath one lands it somewhere the producer
  // never drew it. ⚠ Before the re-catch too — a gesture is not the producer
  // asking to be caught up with.
  if (gesturing.size > 0) return;

  const follow = useFollowPlayhead.getState();
  if (!follow.following) return;

  // ▶ *"as it's going through the arrangement view"* — a stopped playhead is
  // not going anywhere, and a view that jumped to it would move while nobody
  // asked for anything. ⚠ A count-in is not rolling either: the transport has
  // not started and the position is wherever the producer left it.
  //
  // ⛔⛔ **AND THE LATCH DOES NOT SURVIVE A STOPPED TRANSPORT.** Holding the
  // view is a *playback* behaviour: it exists so that following cannot take the
  // view back off somebody while the song runs past them. Nothing is running
  // here, so there is nothing to lose to — and without this a producer who
  // scrolled, or pressed *fit*, with the transport stopped would see the toggle
  // unlit and get no following on the next press of Play, which is not what any
  // DAW does. ⚠ Stop clears it too, and that is right: the pass is over.
  if (playhead === null || (playhead.state !== 'playing' && playhead.state !== 'recording')) {
    if (follow.suspended) useFollowPlayhead.setState({ suspended: false });
    return;
  }

  const span = visibleTickSpan();
  if (!(span > 0)) return;
  const tick = playhead.position / SUBTICKS_PER_TICK;
  const from = useArrangement.getState().scrollTicks;
  const onScreen = tick >= from && tick < from + span;

  // ⛔⛔ **THE RE-CATCH.** While the view is theirs, this does exactly one
  // thing: notice that the playhead has come back to where they are looking and
  // hand following back — a loop wrapping round, a locate, a rewind. It never
  // moves the view to make that happen, which is the whole difference between
  // this and the 1 200 ms timer it replaced.
  if (follow.suspended) {
    if (onScreen) useFollowPlayhead.setState({ suspended: false });
    return;
  }

  // ⛔ **On screen: nothing happens.** See the note above.
  if (onScreen) return;
  // ⚠ `moveViewTo`, not `scrollToTick`: this is not the producer scrolling, so
  // it must not hand itself the view and suspend on its own page.
  moveViewTo(Math.max(0, tick - span * FOLLOW_LEAD));
}

/** Scrolls the track list. */
export function scrollTracksBy(delta: number, max: number): void {
  useArrangement.setState((state) => ({
    scrollY: Math.min(Math.max(0, max), Math.max(0, state.scrollY + delta)),
  }));
}

/**
 * Puts the track list at `y`, never past `max` — the vertical bar's drag and
 * keys, and a header revealed from the keyboard (M3's closeout).
 */
export function scrollTracksTo(y: number, max: number): void {
  useArrangement.setState({ scrollY: Math.min(Math.max(0, max), Math.max(0, y)) });
}

/**
 * ⛔⛔ **CHOOSES THE SNAP GRID, AND THE PROJECT REMEMBERS IT.**
 *
 * ▶ Wiring review, 2026-09-17. This wrote the local zustand field and nothing
 * else: `ProjectSettings::snap_ticks` had **zero readers anywhere in the
 * product**, and `ArrangementEdit::SetSnap` was handled by Rust and sent by no
 * one. So the choice worked for the session, reverted to *Adaptive* on every
 * restart, and differed between the main window and each detached one — which
 * each hold their own store.
 *
 * ⚠ **The local field is set FIRST, before the round trip.** A grid that
 * waited for the backend would lag a keystroke behind the picker, and the
 * picker is a control a producer changes mid-drag. ⛔ `absorb` then reads the
 * project's own answer back over it, so the two cannot drift: if the edit is
 * refused, the next absorb puts the picker back to what the project says.
 *
 * ⚠ **A mode, not a tick count.** `adaptive` is a rule about zoom and
 * `triplet`/`bar` follow the time signature in force — see
 * `ProjectSettings::snap`, which used to be a `u64` for exactly one of the eight
 * modes this offers.
 */
export function setSnap(snap: SnapMode): void {
  useArrangement.setState({ snap });
  void edit({ do: 'setSnap', mode: snap });
}

/** Chooses the tool the pointer performs. */
export function setTool(tool: Tool): void {
  useArrangement.setState({ tool });
}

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

/**
 * A tick, snapped to the grid in force **where it lands** — ⛔ or, with the *events* snap
 * (TASK-437S), to another clip's edge within [[EVENT_MAGNET_PX]] of it.
 */
export function snapTick(tick: number): number {
  const state = useArrangement.getState();
  if (state.snap === 'events') {
    const edge = nearestEdge(tick, eventEdges(), EVENT_MAGNET_PX / state.pixelsPerTick);
    if (edge !== undefined) return edge;
  }
  const { grid, from } = gridAt(tick);
  return snapWithin(tick, grid, from);
}

/**
 * ⛔ **How near an edge pulls, on screen, in the *events* snap** — FL Studio's *snap to events*,
 * by function: a magnet, never a jump across the song to the nearest clip. Past it, the grid.
 */
const EVENT_MAGNET_PX = 16;

/** The loaded clips' edges and the timeline's start, sorted — `exclude`'s clips left out. */
function eventEdges(exclude: ReadonlySet<string> = new Set()): number[] {
  const edges = new Set<number>([0]);
  for (const clip of useArrangement.getState().clips) {
    if (exclude.has(clip.id)) continue;
    edges.add(clip.startTick);
    edges.add(clip.startTick + clip.lengthTicks);
  }
  return [...edges].sort((left, right) => left - right);
}

/** The edge nearest `tick` within `reach` ticks, or `undefined`. */
function nearestEdge(tick: number, edges: readonly number[], reach: number): number | undefined {
  let best: number | undefined;
  for (const edge of edges) {
    const distance = Math.abs(edge - tick);
    if (distance <= reach && (best === undefined || distance < Math.abs(best - tick))) best = edge;
  }
  return best;
}

/**
 * ⛔⛔ **WHERE A DRAGGED SPAN LANDS WITH THE *EVENTS* SNAP** — its start on an edge, or its end
 * flush against one, whichever is nearer; `undefined` when the snap is another, or no edge is
 * within the magnet (the grid decides then). ⚠ `exclude` is what is moving: a clip is never its
 * own magnet. A `length` of zero lands a single edge — a trim.
 */
export function landOnEvents(
  start: number,
  length: number,
  exclude: ReadonlySet<string>,
): number | undefined {
  const state = useArrangement.getState();
  if (state.snap !== 'events') return undefined;
  const edges = eventEdges(exclude);
  const reach = EVENT_MAGNET_PX / state.pixelsPerTick;
  const head = nearestEdge(start, edges, reach);
  const tail = length > 0 ? nearestEdge(start + length, edges, reach) : undefined;
  if (head === undefined && tail === undefined) return undefined;
  if (tail === undefined) return head;
  if (head === undefined || Math.abs(tail - (start + length)) < Math.abs(head - start)) {
    return Math.max(0, tail - length);
  }
  return head;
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
      const chosen = loadedAndSelected(state.clips, state.selection);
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
      const chosen = loadedAndSelected(state.clips, state.selection);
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

/**
 * The loaded clips that are selected, in load order.
 *
 * ⚠ A `Set`, not `Array.includes`: `Ctrl`+`A` selects the whole window, and a
 * scan of the selection per clip is quadratic in it.
 */
function loadedAndSelected(
  clips: readonly ArrangementClip[],
  selection: readonly string[],
): ArrangementClip[] {
  const selected = new Set(selection);
  return clips.filter((clip) => selected.has(clip.id));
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
  const subticks = Math.max(0, Math.round(tick)) * SUBTICKS_PER_TICK;
  // ⛔⛔ **THE SPACE BAR'S RETURN POINT MOVES WITH THE HAND** — SS5, 2026-09-24.
  // `markPass` had no caller, so a ruler scrub during playback was undone by the
  // next `Space`. ⚠ Marked when the locate is POSTED, not when it answers: a
  // `Space` pressed inside the round trip must already see it. And marked with
  // what is SENT — subticks — never the tick it was given.
  markPass(subticks);
  await callBackend('transport_locate', { subticks });
}

/** ⚠ Tests only. */
export function resetArrangementForTest(): void {
  asked.clear();
  drawnFor = undefined;
  canvasWidth = 1200;
  // ⚠ And the coalesced clip read, or one a test left pending swallows the
  // next test's.
  clipReadAfterChange.reset();
  // ⚠ **The follow, its latch and any gesture still registered.** A case that
  // scrolled would otherwise leave the next one with the view held, and a case
  // that pressed a pointer down without releasing it would leave following dead
  // for every case after it in the file — a failure that depends on the order
  // the runner picks, which is the worst kind to chase.
  gesturing.clear();
  useFollowPlayhead.setState({ following: true, suspended: false });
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
 * ⚠ `path` is what a drag from Wavelyne's own File Explorer will carry. Until that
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
  //
  // ⚠ `null` is a cancelled picker, not a failure — `commitSeam` answers
  // `false` for it and clears nothing. ⛔ Through `commitSeam` for the reason
  // `edit` gives.
  const landed = await commitSeam(
    'arrangement_import',
    { track, startTick: Math.max(0, Math.round(startTick)) },
    refuseArrangement,
  );
  if (!landed) return false;
  // ⚠ The new clip moved the answer's clip revision, so `absorb` has the read
  // out already — see [[clipsCaughtUp]].
  await clipsCaughtUp();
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
  // ⛔ **A refusal is kept by `commitSeam`, not thrown and caught** — DRIFT,
  // code review 2026-09-24. `landDrop` threw the sentence and this caught it:
  // a third spelling of the rule, and the only one where a stale success could
  // not be told from a new one. ⚠ `null` is a drag that had already gone —
  // released outside the window, or belonging to another one. Not a failure.
  if (!(await landDrop(track, startTick, refuseArrangement))) return false;
  // ⛔ **What it made, for the notice to say** — TASK-361C. A whole song's
  // tracks and sections, and any part that lost its sound, by name.
  await fetchLanded();
  // ⛔ **Read**, because a dropped file's clip is new content: without it the
  // canvas would draw the clip and no waveform until something else
  // invalidated the cache. ⚠ The new clip moved the answer's clip revision, so
  // `absorb` has the read out already — see [[clipsCaughtUp]].
  await clipsCaughtUp();
  return true;
}

/**
 * ⛔ **The next number to name something by** — the highest trailing number in
 * `names` (and at least `floor`) plus one, not the count: one taken away must
 * not make the next one's name a duplicate, and one renamed by hand does not
 * reset the sequence. One rule for the markers, the arrangements and the
 * launcher's scenes.
 */
export function nextNumber(names: Iterable<string>, floor = 0): number {
  let highest = floor;
  for (const name of names) {
    const found = /(\d+)\s*$/u.exec(name);
    if (found !== null) highest = Math.max(highest, Number(found[1]));
  }
  return highest + 1;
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

/**
 * ⛔⛔ **WHAT THE TRANSPORT DOES ON REACHING A MARKER** — TASK-437S (FL Studio's time-marker
 * actions, by function): `start` is where Play from the song's start begins, `loop` returns to
 * it from the next marker, `skip` jumps on to the next, `pause` stops there. One `setMarkers`
 * edit; the engine acts on it (`wavelyne_audio::transport`).
 */
export async function setMarkerAction(tick: number, action: MarkerAction): Promise<boolean> {
  const view = useArrangement.getState().view;
  if (view === undefined || !view.markers.some((marker) => marker.tick === tick)) return false;
  return edit({
    do: 'setMarkers',
    markers: view.markers.map((marker) => (marker.tick === tick ? { ...marker, action } : marker)),
  });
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
 * ⛔⛔ **A METRE CHANGE MID-SONG** — TASK-437S (FL Studio's time-signature marker, by function):
 * `numerator`/`denominator` from `tick` on, one `setTimeSigMap` edit. ⚠ A mark already at that
 * tick is replaced; the map stays in tick order, its first mark at zero (the toolbar's).
 */
export async function setMetreAt(
  tick: number,
  numerator: number,
  denominator: number,
): Promise<boolean> {
  const view = useArrangement.getState().view;
  if (view === undefined) return false;
  const at = Math.max(0, Math.round(tick));
  const map = [
    ...view.timeSigMap.filter((mark) => mark.tick !== at),
    { tick: at, numerator, denominator },
  ].sort((left, right) => left.tick - right.tick);
  return edit({ do: 'setTimeSigMap', map });
}

/** ⛔ **Takes the metre change at `tick` off** — never the first mark, which is the song's own. */
export async function removeMetreAt(tick: number): Promise<boolean> {
  const view = useArrangement.getState().view;
  if (view === undefined || tick <= 0) return false;
  if (!view.timeSigMap.some((mark) => mark.tick === tick)) return false;
  return edit({ do: 'setTimeSigMap', map: view.timeSigMap.filter((mark) => mark.tick !== tick) });
}

/**
 * ⛔⛔ **RE-ROLL THE PROJECT'S SEED — the door six devices were waiting for.**
 *
 * ▶ `Wavelyne Stutter`, `Wavelyne Lo-Fi`, `Wavelyne Granular Player`, `Wavelyne Section Player` and the others draw every random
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

/**
 * ⛔⛔ **Locks a track, or unlocks it** — TASK-393A (owner, 2026-11-02: the
 * sheet tray chip's *Lock* locks the track).
 *
 * ⚠ One door for the header's lock, the mixer strip's and the tray's chip,
 * and one truth they all draw: the track row's `locked`. While it is on, the
 * model refuses every change to the track's notes and clips — the piano roll,
 * the drum grid, the rack, the arrangement, a drop, a take, a peer — and the
 * refusal is a sentence on the arrangement's bar, never silence.
 */
export function setTrackLocked(track: string, locked: boolean): Promise<boolean> {
  return edit({ do: 'setTrackLocked', track, locked });
}

// ── What the room hands this window ─────────────────────────────────────────

/*
 * ⛔⛔ **REGISTERED HERE, NOT IN `state/seam.ts`** — `/code-review`, 2026-10-28.
 * ▶ Both used to be `absorb(state, false)` there, which landed the seam and
 * followed the open editors but never fetched the clip window — and the room's
 * answer is absorbed in THIS window, so the counter `state/windows.ts` watches
 * is never ahead of it either: a peer's clip move stayed drawn where the clip
 * had been until something else refetched. ⚠ The seam cannot import this
 * module (it is imported by it), so the two registrations moved here.
 *
 * ⛔ **Since TASK-368A the answer's clip revision fetches the window**, a
 * peer's as much as this window's — so a peer's fader is no longer a clip read
 * per frame. ⚠ What is left here is what the revision cannot see: a take whose
 * file is linked OUTSIDE the log, and a whole project's caches forgotten.
 */

/**
 * ⛔⛔ **A PROJECT ARRIVED FROM A PEER, AND THE WHOLE WINDOW REDRAWS** —
 * TASK-106A.
 *
 * ⚠ **`local: false`**, like an inbound operation: nothing of this machine's is
 * waiting to go out, so the outbox must not be pumped for it.
 */
whenProjectArrives((state, replaced) => {
  if (state === undefined) return;
  // ⛔ **A peer's whole project forgets what was fetched for this one**, as an
  // open and a recovery do (`/code-review`, 2026-10-28). ▶ Source ids are a
  // project's own, and one the peer's reuses drew this project's outline or
  // waveform. ⚠ First, so the follow `absorb` starts finds nothing stale either;
  // only an adopted project, never a take (`state/room.ts`'s `absorbProject`).
  if (replaced) forgetLoadedContent();
  absorb(state, false);
  // ⛔⛔ **A TAKE IS LINKED TO ITS FILE OUTSIDE THE LOG** — TASK-368A. ▶
  // `Session::take_landed` points the take's source at the file it just wrote
  // with `relink_audio`, which is no operation, so the clip revision does not
  // move for it — and the waveform the earlier ask could not find (the file was
  // not there yet) would never be asked for again. ⚠ So a take is read here
  // whatever the revision says; an adopted project only catches up, because
  // `forgetLoadedContent` has left nothing drawn for any revision.
  if (replaced) void clipsCaughtUp();
  else void reloadForChange();
});

/**
 * ⛔⛔ **A PEER'S OPERATION, APPLIED** — TASK-106.
 *
 * ⚠ **Registered rather than imported the other way**, so `state/room.ts` does
 * not have to know what a `SeamState` is and the two modules stay a straight
 * line instead of a cycle.
 *
 * ⛔ **The raw string is passed straight through.** Nothing on this side reads
 * an operation: `sync_admit` hands it to `wavelyne_project::sync`, which bounds it,
 * orders it against everything already applied, and keeps the peer's own author
 * id — which is what leaves it out of this producer's `Ctrl+Z`.
 *
 * ⛔⛔ **AND `from` GOES WITH IT** — TASK-112A. ▶ It is the peer id of the data
 * channel the bytes arrived on, which `Envelope::route` guarantees for a
 * non-relayable kind. ⚠ Rust binds it to the operation's declared `AuthorId`
 * first-writer-wins and refuses any later disagreement, which is what stops a
 * peer stamping a third party's author on an operation to write inside their
 * Takeover grant. **This side does not check anything** — a check here would be
 * a second, looser opinion than the one that is enforced.
 */
whenPeerEdits(async (from, raw) => {
  const answer = await callBackendResult<Admitted>('sync_admit', { raw, from });
  // ⚠ The command itself could not be reached. Not the peer's doing.
  if (answer.error !== undefined || answer.value === undefined) return null;

  // ⛔⛔ **ONLY `refused` IS A STRIKE, AND THAT DISTINCTION IS THE WHOLE POINT
  // OF THIS SHAPE.**
  //
  // ⚠ **This used to return every error**, and three of them disconnects a
  // peer. ▶ But `ApplyError` is *this machine's own model saying no* — and
  // until TASK-106A a joiner holds a different project, so **every** operation
  // from them fails `NoSuchTarget`. The peer was dropped on their third edit,
  // silently, and the roster just lost a member. `failed` is that case and it
  // blames nobody.
  if (answer.value.failed !== null) return null;
  if (answer.value.refused !== null) return answer.value.refused;

  // ⚠ **A missing state is not a failure.** A superseded operation is ordinary
  // traffic: something newer had already written to one of its targets — and
  // it changed nothing here, so there is nothing to catch up with.
  //
  // ⛔ **No clip read of its own** (TASK-368A). ▶ This fetched the window after
  // every peer operation, so a collaborator dragging a fader was a clip read per
  // frame here. ⚠ The answer's clip revision fetches it in `absorb` when the
  // peer's operation moved a clip, and not otherwise — and that read is not
  // awaited either: the relay waits on this answer for its strike count, and a
  // clip read is not the peer's business.
  if (answer.value.state !== null) {
    absorb(answer.value.state, false);
  }
  return null;
});
