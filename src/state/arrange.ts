/**
 * ⛔⛔ **THE ARRANGEMENT AT FL STUDIO'S PLAYLIST'S BAR — ITS OPERATIONS** —
 * TASK-437Q (the owner, 2026-11-04: *"the arrangement view and piano rolls have
 * just as many options as FL Studio's arrangement view"*). Parity of FUNCTION,
 * never another program's look or names.
 *
 * Each is ONE edit through the arrangement's one door, so one undo:
 *
 * - **selection**: every copy of the selected clips' patterns; the selection
 *   inverted; muted or unmuted together;
 * - **clips**: their starts quantized to the snap; chopped at every snap line;
 *   copied and pasted at the playhead;
 * - **time**: room opened or closed at the loop (`spans.rs`);
 * - **the view**: zoomed to the selection; the playhead to the next or previous
 *   marker; every track at a preset height.
 *
 * ⚠ What the page can see is the loaded window (`state.clips`), so the
 * selection's operations reach what is loaded — the rule `runEditorCommand`
 * keeps. The time edits are the model's, and reach the whole song.
 */

import type { ArrangementClip } from '../bindings/ArrangementClip';
import type { ChopBy } from '../bindings/ChopBy';
import type { CutAt } from '../bindings/CutAt';
import { callBackend, callBackendResult } from '../lib/backend';

import {
  edit,
  gridAt,
  locateTick,
  selectClips,
  setViewSpan,
  snapTick,
  useArrangement,
} from './arrangement';
import { claimPreview, previewStop } from './preview';

/** The loaded clips that are selected. */
function chosen(): ArrangementClip[] {
  const { clips, selection } = useArrangement.getState();
  const selected = new Set(selection);
  return clips.filter((clip) => selected.has(clip.id));
}

/** ⚠ The loaded clips `keep` answers yes for become the selection. */
function selectWhere(keep: (clip: ArrangementClip) => boolean): void {
  selectClips(
    useArrangement
      .getState()
      .clips.filter(keep)
      .map((clip) => clip.id),
  );
}

/** ⛔ **Whether a clip is in a group** (TASK-437S) — one moves, mutes and deletes with it. */
export function isGrouped(clip: Pick<ArrangementClip, 'group'>): boolean {
  return clip.group !== undefined && clip.group !== null;
}

/** ⛔ **Every copy of what is selected** — every loaded clip on the same source. */
export function selectEveryCopy(): void {
  const sources = new Set(chosen().map((clip) => clip.sourceId));
  if (sources.size === 0) return;
  selectWhere((clip) => sources.has(clip.sourceId));
}

/** ⛔ **The selection turned inside out**, over the loaded clips. */
export function invertSelection(): void {
  const selected = new Set(useArrangement.getState().selection);
  selectWhere((clip) => !selected.has(clip.id));
}

/** ⛔ **The muted clips** (TASK-437S, FL's *select muted*), over the loaded clips. */
export function selectMuted(): void {
  selectWhere((clip) => clip.muted);
}

/**
 * ⛔ **The clips that share a lane with another and cross it** (TASK-437S): `exact` asks only
 * for those stacked exactly on another — the same start and length. ⚠ A lane is a track's take
 * lane: an alternate take under the main one is a take, not an overlap.
 */
function selectCrossing(exact: boolean): void {
  const lanes = new Map<string, ArrangementClip[]>();
  for (const clip of useArrangement.getState().clips) {
    const lane = `${clip.trackId}/${String(clip.takeLane)}`;
    const held = lanes.get(lane);
    if (held === undefined) lanes.set(lane, [clip]);
    else held.push(clip);
  }
  const found = new Set<string>();
  for (const lane of lanes.values()) {
    lane.sort((left, right) => left.startTick - right.startTick);
    lane.forEach((clip, at) => {
      const end = clip.startTick + clip.lengthTicks;
      // ⚠ Read in place, never a copy of the rest per clip: the lane is sorted, so the
      // first one starting past this one's end ends the look.
      for (let next = at + 1; next < lane.length; next += 1) {
        const other = lane[next];
        if (other === undefined || other.startTick >= end) break;
        const crosses =
          !exact || (other.startTick === clip.startTick && other.lengthTicks === clip.lengthTicks);
        if (crosses) {
          found.add(clip.id);
          found.add(other.id);
        }
      }
    });
  }
  selectWhere((clip) => found.has(clip.id));
}

/** ⛔ **The clips that overlap another on their lane.** */
export function selectOverlapping(): void {
  selectCrossing(false);
}

/** ⛔ **The clips stacked exactly on another** — a paste landed twice, a copy left behind. */
export function selectStacked(): void {
  selectCrossing(true);
}

/** ⛔ **Mutes (or unmutes) the selection**, one step. */
export function muteSelection(muted: boolean): Promise<boolean> {
  const clips = chosen().map((clip) => clip.id);
  if (clips.length === 0) return Promise.resolve(false);
  return edit({ do: 'setClipsMuted', clips, muted });
}

/** ⛔ **The selection's starts on the snap**, each to its nearest line. */
export function quantizeStarts(): Promise<boolean> {
  const moves = chosen()
    .map((clip) => ({ clip, to: Math.max(0, snapTick(clip.startTick)) }))
    .filter(({ clip, to }) => to !== clip.startTick)
    .map(({ clip, to }) => ({ clip: clip.id, track: clip.trackId, startTick: to }));
  if (moves.length === 0) return Promise.resolve(false);
  return edit({ do: 'moveClips', moves });
}

/**
 * ⛔ **Whether the selection can merge** (TASK-437S): two pattern clips or more, all on one
 * track — the model refuses the rest with a sentence too.
 */
export function canMerge(): boolean {
  const clips = chosen();
  return (
    clips.length > 1 &&
    clips.every((clip) => clip.content === 'midi' && clip.trackId === clips[0]?.trackId)
  );
}

/** ⛔ **The selected pattern clips merged into one pattern** (FL's *merge*), one step. */
export function mergeSelection(): Promise<boolean> {
  if (!canMerge()) return Promise.resolve(false);
  return edit({ do: 'mergePatterns', clips: chosen().map((clip) => clip.id) });
}

/** Whether any selected clip is audio — what a chop by transients or regions acts on. */
export function hasAudioSelected(): boolean {
  return chosen().some((clip) => clip.content === 'audio');
}

/**
 * ⛔⛔ **CHOP THE SELECTED AUDIO AT ITS TRANSIENTS, OR AT ITS FILE'S REGIONS** — TASK-437S (FL's
 * *chop by transients* and *by file regions*). Rust reads the files and answers the cuts
 * (`arrangement_chop_points`: the audio editor's own detector, the file's cue points); they go
 * back as ONE `cut`, so one undo. ⚠ None found is a sentence on the bar, never silence.
 */
export async function chopSelection(by: ChopBy): Promise<boolean> {
  const clips = chosen()
    .filter((clip) => clip.content === 'audio')
    .map((clip) => clip.id);
  if (clips.length === 0) return false;
  const answer = await callBackendResult<CutAt[]>('arrangement_chop_points', { clips, by });
  if (answer.error !== undefined) {
    useArrangement.setState({ problem: answer.error });
    return false;
  }
  const cuts = answer.value ?? [];
  if (cuts.length === 0) return false;
  return edit({ do: 'cut', cuts });
}

/**
 * ⛔⛔ **THE SELECTION GROUPED** — TASK-437S (FL's *group*): one edit, and from then on a press on
 * any of them selects them all, so they move, mute and delete as one. ⚠ A clip already in a group
 * leaves it for the new one.
 */
export function groupSelection(): Promise<boolean> {
  const clips = chosen().map((clip) => clip.id);
  if (clips.length < 2) return Promise.resolve(false);
  return edit({ do: 'groupClips', clips });
}

/** ⛔ **The selected clips' groups undone** — every group one of them is in. */
export function ungroupSelection(): Promise<boolean> {
  const clips = chosen();
  if (!clips.some(isGrouped)) return Promise.resolve(false);
  return edit({ do: 'ungroupClips', clips: clips.map((clip) => clip.id) });
}

/** Whether any selected clip is in a group. */
export function hasGroupSelected(): boolean {
  return chosen().some(isGrouped);
}

/** ⛔ **The selected track cloned**, its chain and its clips, right under it — one step. */
export function cloneTrack(track: string): Promise<boolean> {
  return edit({ do: 'cloneTrack', track });
}

/** ⛔ **The selected track named after its first clip** (FL's *auto name*). */
export function autoNameTrack(track: string): Promise<boolean> {
  return edit({ do: 'autoNameTrack', track });
}

/** ⛔ **The selected track moved up (−1) or down (+1)** past its neighbour. */
export function moveTrack(track: string, step: 1 | -1): Promise<boolean> {
  return edit({ do: 'moveTrack', track, step });
}

/** ⚠ The most pieces one chop makes, per clip: past this, it is a slip of the hand. */
const MAX_PIECES = 256;

/** ⛔ **Chops the selection at every snap line inside it**, one step. */
export function chopToSnap(): Promise<boolean> {
  const cuts = chosen().flatMap((clip) => {
    const end = clip.startTick + clip.lengthTicks;
    const { grid, from } = gridAt(clip.startTick);
    if (!(grid > 0)) return [];
    const ticks: number[] = [];
    let at = from + Math.ceil((clip.startTick + 1 - from) / grid) * grid;
    while (at < end && ticks.length < MAX_PIECES) {
      ticks.push(at);
      at += grid;
    }
    return ticks.map((tick) => ({ clip: clip.id, tick, crossfadeMs: 0 }));
  });
  if (cuts.length === 0) return Promise.resolve(false);
  return edit({ do: 'cut', cuts });
}

/**
 * ⛔ **What was copied**: each clip's id, track and distance from the first.
 * ⚠ The page's, like the selection — a paste is a copy of clips still in the
 * project, so one deleted since is refused by the model with a sentence.
 */
let clipboard: { clip: string; track: string; offset: number }[] = [];

/** ⛔ **Copies the selection.** Answers how many clips were copied. */
export function copySelection(): number {
  const clips = chosen();
  // ⚠ Nothing chosen keeps what was copied: a stray `Ctrl`+`C` must not empty the clipboard.
  if (clips.length === 0) return 0;
  const first = Math.min(...clips.map((clip) => clip.startTick));
  clipboard = clips.map((clip) => ({
    clip: clip.id,
    track: clip.trackId,
    offset: clip.startTick - first,
  }));
  return clipboard.length;
}

/** Whether there is anything to paste. */
export function canPaste(): boolean {
  return clipboard.length > 0;
}

/** ⛔ **Pastes what was copied at `atTick`**, on the tracks it came from, one step. */
export function pasteAt(atTick: number): Promise<boolean> {
  if (clipboard.length === 0) return Promise.resolve(false);
  const start = Math.max(0, snapTick(atTick));
  return edit({
    do: 'copyClips',
    moves: clipboard.map((entry) => ({
      clip: entry.clip,
      track: entry.track,
      startTick: start + entry.offset,
    })),
  });
}

/** The loop brace's span, or `undefined` when there is none to act on. */
function loopSpan(): { start: number; end: number } | undefined {
  const span = useArrangement.getState().view?.loopSpan;
  return span === undefined || span.end <= span.start ? undefined : span;
}

/** ⛔ **Opens the loop's length of room at its start** (`spans::insert_time`). */
export function insertLoopTime(): Promise<boolean> {
  const span = loopSpan();
  if (span === undefined) return Promise.resolve(false);
  return edit({ do: 'insertTime', at: span.start, ticks: span.end - span.start });
}

/** ⛔ **Takes the loop's span out of the song** (`spans::delete_time`). */
export function deleteLoopTime(): Promise<boolean> {
  const span = loopSpan();
  if (span === undefined) return Promise.resolve(false);
  return edit({ do: 'deleteTime', from: span.start, to: span.end });
}

/** ⛔ **The view fitted to the selection**, with a little room either side. */
export function zoomToSelection(): void {
  const clips = chosen();
  if (clips.length === 0) return;
  const from = Math.min(...clips.map((clip) => clip.startTick));
  const to = Math.max(...clips.map((clip) => clip.startTick + clip.lengthTicks));
  const margin = (to - from) * 0.04;
  setViewSpan(Math.max(0, from - margin), to + margin, 'start');
}

/**
 * ⛔ **The playhead to the next (or previous) marker** from `atTick`. ⚠ Answers
 * whether there was one to go to.
 */
export function jumpToMarker(atTick: number, step: 1 | -1): boolean {
  const markers = useArrangement.getState().view?.markers ?? [];
  const here = Math.round(atTick);
  const ticks = markers.map((marker) => marker.tick).sort((left, right) => left - right);
  const next =
    step === 1 ? ticks.find((tick) => tick > here) : ticks.reverse().find((tick) => tick < here);
  if (next === undefined) return false;
  void locateTick(next);
  return true;
}

/** ⛔ The track size presets, in pixels — inside `layout.ts`'s clamp. */
export const TRACK_SIZES = { small: 40, medium: 72, large: 128 } as const;
export type TrackSize = keyof typeof TRACK_SIZES;

/** ⛔ **Every track at a preset height**, one step. */
export function sizeEveryTrack(size: TrackSize): Promise<boolean> {
  const tracks = useArrangement.getState().view?.tracks.map((track) => track.id) ?? [];
  if (tracks.length === 0) return Promise.resolve(false);
  return edit({ do: 'setTracksHeight', tracks, height: TRACK_SIZES[size] });
}

/**
 * ⛔⛔ **AUDITION ONE CLIP** — TASK-437S (FL Studio's playback tool, by function): the clip sounds
 * alone through the browser's preview voice — its samples from its own offset, or its notes
 * through its track's instrument (`preview_clip`, Rust's `clipaudition::clip_audition`) — never
 * the transport, and nothing in the song changes. ⚠ It takes the preview's ticket, so a slower
 * answer to an earlier audition cannot land over it.
 */
export function auditionClip(clip: string): void {
  claimPreview();
  void callBackend('preview_clip', { clip });
}

/** ⛔ Stops it — the release, a cancelled press. */
export function stopAudition(): void {
  void previewStop();
}

/** ⚠ Tests only. */
export function resetArrangeForTest(): void {
  clipboard = [];
}
