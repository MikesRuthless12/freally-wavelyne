/**
 * ⛔ **What the audio editor has open, and what it is doing to it** — TASK-055A.
 *
 * ⚠ **The samples are NOT here, and neither are the peaks.** The view arrives
 * from the backend and the peaks come from the cache the arrangement fills, by
 * source. A store that kept its own copy of either would be a second opinion
 * about the audio — the defect Build Philosophy § 5 is written against — and a
 * second read of every file for a picture already in memory.
 *
 * ⚠ **It is a SECOND store rather than a mode of `editor.ts`** because the two
 * editors share no state at all: one has a pitch scroll, a fold and a selection
 * of notes, the other a frame offset and an envelope. One store carrying both
 * would be one where half the fields are always meaningless, and every reader
 * would have to know which half.
 */

import { create } from 'zustand';

import type { AudioEditorEdit } from '../bindings/AudioEditorEdit';
import type { AudioEditorView } from '../bindings/AudioEditorView';
import type { WaveWindow } from '../bindings/WaveWindow';
import { callBackend, callBackendResult } from '../lib/backend';
import { commitSeam } from './commit';

import {
  tickToFrame,
  zoomedAt,
  type Span,
  type WaveLayout,
} from '../components/editors/audio/layout';

/**
 * ⛔ **Below this many frames per pixel, the peak cache is a flat line.**
 *
 * ⚠ It is not a taste: the arrangement's peaks hold one bucket per
 * `framesPerPeak` frames, so once a pixel covers fewer frames than that, every
 * pixel in a bucket draws the same pair of numbers. Past the threshold the
 * samples are read from the file — *"down to the sample"*, FR-021.
 */
export const SAMPLE_ZOOM_FRAMES = 256;

/** How many columns a read window asks for. ⚠ Wider than any panel gets. */
const WINDOW_COLUMNS = 1_200;

interface AudioEditorState {
  /** What is open, or `undefined` when nothing is. */
  readonly view: AudioEditorView | undefined;
  /** ⛔ A refusal, in the producer's words. ⚠ Cleared by the next success. */
  readonly problem: string | undefined;
  /** The leftmost tick of the clip that is drawn. */
  readonly scrollTicks: number;
  /** How many ticks the canvas covers. ⚠ `0` means "the whole clip". */
  readonly shownTicks: number;
  /** How wide the canvas is, in CSS pixels. */
  readonly width: number;
  /** What is selected, in ticks from the start of the clip. */
  readonly selection: Span | undefined;
  /** ⛔ Samples read from the file, when the zoom is finer than the peaks. */
  readonly window: WaveWindow | undefined;
  /**
   * ⛔ **Where the hits are, in frames from the start of the clip** — transient
   * markers, carried from TASK-055A.
   *
   * ⚠ **Asked for, never automatic.** Scanning a take reads the whole file, and
   * a producer who opened a clip to move its fade has not asked for that. The
   * button is the ask; `undefined` is "never asked", an empty list is "asked,
   * and there are none".
   */
  readonly transients: readonly number[] | undefined;
  /** ⚠ Is the scan running? The button says so rather than appearing dead. */
  readonly scanning: boolean;
}

/** ⚠ The whole clip, unselected, at whatever width the panel turns out to be. */
const OPENING = {
  scrollTicks: 0,
  shownTicks: 0,
  selection: undefined,
  window: undefined,
  // ⚠ The markers belong to the clip that was open; a new one has not been
  // scanned, and showing the old one's hits over it would be a lie.
  transients: undefined,
  scanning: false,
};

export const useAudioEditor = create<AudioEditorState>(() => ({
  view: undefined,
  problem: undefined,
  width: 0,
  ...OPENING,
}));

/**
 * What the editor is showing, as the drawing and the gestures both need it.
 *
 * ⚠ **One derivation, used by both.** `shownTicks: 0` means "the whole clip",
 * which is what a freshly opened editor is — and resolving that in two places is
 * how a pointer ends up landing somewhere other than where it looks.
 */
export function waveLayout(state: AudioEditorState): WaveLayout {
  const length = state.view?.lengthTicks ?? 0;
  return {
    scrollTicks: state.scrollTicks,
    shownTicks: state.shownTicks > 0 ? state.shownTicks : Math.max(1, length),
    width: Math.max(1, state.width),
  };
}

/**
 * Opens one audio clip.
 *
 * ⚠ Called by the routing rule, not by a surface — see
 * `components/editors/routing.ts`.
 */
export async function openAudioClip(clip: string): Promise<boolean> {
  // ⚠ Opening outranks any re-read still in flight for what was open before.
  newestView += 1;
  const { value, error } = await callBackendResult<AudioEditorView>('audio_editor_view', {
    clip,
  });
  if (error !== undefined) {
    useAudioEditor.setState({ problem: error });
    return false;
  }
  if (value === undefined) return false;
  useAudioEditor.setState({ view: value, problem: undefined, ...OPENING });
  void refreshWindow();
  return true;
}

/** Closes it. ⚠ The selection goes too — it names ticks nothing is showing. */
export function closeAudioEditor(): void {
  useAudioEditor.setState({ view: undefined, problem: undefined, ...OPENING });
}

/** Dismisses the refusal. */
export function dismissEditorProblem(): void {
  useAudioEditor.setState({ problem: undefined });
}

/** ⚠ The panel measures itself; the store does not guess. */
export function setCanvasWidth(width: number): void {
  if (useAudioEditor.getState().width === width) return;
  useAudioEditor.setState({ width });
  void refreshWindow();
}

/** ⛔ Zoom, anchored under the pointer — the arrangement's rule. */
export function zoomAt(factor: number, pointerX: number): void {
  const state = useAudioEditor.getState();
  if (state.view === undefined) return;
  useAudioEditor.setState(zoomedAt(waveLayout(state), factor, pointerX, state.view.lengthTicks));
  void refreshWindow();
}

/** Scrolls sideways, held inside the clip. */
export function scrollTicksBy(delta: number): void {
  const state = useAudioEditor.getState();
  if (state.view === undefined) return;
  const layout = waveLayout(state);
  const most = Math.max(0, state.view.lengthTicks - layout.shownTicks);
  useAudioEditor.setState({
    scrollTicks: Math.min(Math.max(0, state.scrollTicks + delta), most),
  });
  void refreshWindow();
}

/** What a range gesture selected. ⚠ `undefined` clears it. */
export function select(span: Span | undefined): void {
  useAudioEditor.setState({ selection: span });
}

/**
 * ⛔ **Which window read is the newest** — CRS5.
 *
 * ▶ A read had no ticket, so two things went wrong. Zooming in started a read,
 * zooming back out past [[SAMPLE_ZOOM_FRAMES]] dropped the window — and then the
 * read landed and put the fine-zoom picture back over a coarse view it no longer
 * matched. And two reads in flight at once (a scroll, then another) could land
 * in the wrong order and leave the canvas drawing the span the producer had
 * already scrolled away from. ⚠ EVERY call bumps it, including the coarse
 * branch that reads nothing — that is what invalidates a read still in flight.
 */
let newestWindow = 0;

/**
 * ⛔ **Reads the samples under the canvas, when the peaks cannot answer.**
 *
 * ⚠ Above the threshold the window is dropped rather than left stale: a picture
 * from a zoom a producer has left is a picture of the wrong thing.
 */
export async function refreshWindow(): Promise<void> {
  newestWindow += 1;
  const ticket = newestWindow;
  const state = useAudioEditor.getState();
  const view = state.view;
  if (view === undefined) {
    useAudioEditor.setState({ window: undefined });
    return;
  }
  const layout = waveLayout(state);
  // ⛔⛔ **A REVERSED CLIP PLAYS ITS SPAN BACKWARDS, SO THE READ IS MIRRORED** —
  // CRS5. ▶ The peak path already turned tick `t` into `length − t` for a
  // reversed clip; the sample path read the FORWARD span, so at sample zoom a
  // reversed clip drew the wrong end of its own take. ⚠ The drawing mirrors the
  // columns to match — see `paintSamples`.
  const [spanFrom, spanTo] = view.reversed
    ? [
        view.lengthTicks - (layout.scrollTicks + layout.shownTicks),
        view.lengthTicks - layout.scrollTicks,
      ]
    : [layout.scrollTicks, layout.scrollTicks + layout.shownTicks];
  const first = tickToFrame(spanFrom, view);
  const last = tickToFrame(spanTo, view);
  const frames = Math.max(1, Math.round(last - first));
  if (frames / layout.width > SAMPLE_ZOOM_FRAMES) {
    if (state.window !== undefined) useAudioEditor.setState({ window: undefined });
    return;
  }

  const found = await callBackend<WaveWindow>('audio_editor_window', {
    source: view.sourceId,
    fromFrame: Math.max(0, Math.round(first)),
    frames,
    buckets: WINDOW_COLUMNS,
  });
  // ⛔ CRS5: a read that is no longer the newest is a picture of a zoom or a
  // scroll the producer has left. See [[newestWindow]].
  if (ticket !== newestWindow) return;
  // ⚠ Checked against the clip that is open NOW: a slow read that lands after
  // the producer opened another clip must not draw that clip's waveform.
  if (useAudioEditor.getState().view?.clip !== view.clip) return;
  useAudioEditor.setState({ window: found });
}

/**
 * ⛔ **One edit, one operation, one press of undo.**
 *
 * ⚠ Re-reads the view afterwards rather than patching the store's copy: the
 * backend is what the project says, and a store that guessed what its own edit
 * did would disagree with it the first time one was refused.
 *
 * ⛔ **And the arrangement redraws the clip without being asked** — TASK-368A.
 * ▶ A move of the start, a stretch, a repeat or a reverse answered within a
 * frame and the arrangement went on drawing the clip as it was. The answer's
 * clip revision moved, and `absorb` fetches the window and the caches for it.
 */
export async function audioEdit(change: AudioEditorEdit): Promise<boolean> {
  // ⛔ **Through `commitSeam`** — DRIFT, code review 2026-09-24. This was the
  // one surface whose refusal a later, successful edit never cleared: reverse a
  // clip that cannot be reversed, then normalise it, and the reverse's sentence
  // stayed on screen describing a failure that was no longer true.
  const landed = await commitSeam('audio_editor_edit', { edit: change }, refuseAudioEditor);
  if (!landed) return false;
  await refreshAudioEditor();
  return true;
}

/**
 * ⚠ **Where every audio-editor gesture shows a refusal — one function, not an
 * arrow per call**, because `commitSeam` keeps its ordering per `refuse`.
 */
function refuseAudioEditor(problem: string | undefined): void {
  useAudioEditor.setState({ problem });
}

/** ⛔ Silences what is selected. ⚠ Refused with a sentence when nothing is. */
export async function silenceSelection(): Promise<boolean> {
  const state = useAudioEditor.getState();
  const view = state.view;
  const span = state.selection;
  if (view === undefined || span === undefined) return false;
  return audioEdit({
    do: 'silence',
    clip: view.clip,
    fromTick: span.fromTick,
    toTick: span.toTick,
  });
}

/**
 * ⛔ **Finds the hits in the open clip** — transient markers.
 *
 * ⛔ **The detector is `wavelyne_explorer::onsets`, and there is one of it.**
 * TASK-055A pointed its transients at TASK-094's onset code rather than write a
 * second one; this asks that one.
 *
 * ⚠ It reads the whole take, so it is a gesture rather than something that
 * happens when a clip opens.
 */
export async function findTransients(): Promise<void> {
  const open = useAudioEditor.getState().view;
  if (open === undefined) return;
  useAudioEditor.setState({ scanning: true });
  const { value, error } = await callBackendResult<number[]>('audio_editor_transients', {
    clip: open.clip,
  });
  if (error !== undefined) {
    useAudioEditor.setState({ problem: error, scanning: false });
    return;
  }
  useAudioEditor.setState({
    transients: value ?? [],
    problem: undefined,
    scanning: false,
  });
}

/** ⛔ Takes the markers off the waveform. ⚠ The same button, pressed again. */
export function clearTransients(): void {
  useAudioEditor.setState({ transients: undefined });
}

/** Which read of the view is the newest. ⚠ Bumped by `openAudioClip` as well. */
let newestView = 0;

/**
 * Re-reads what is open.
 *
 * ⚠ Keeps the zoom, the scroll and the selection: an edit is not a reason to
 * throw away where a producer was looking.
 */
export async function refreshAudioEditor(): Promise<void> {
  const open = useAudioEditor.getState().view;
  if (open === undefined) return;
  newestView += 1;
  const ticket = newestView;
  const { value, error } = await callBackendResult<AudioEditorView>('audio_editor_view', {
    clip: open.clip,
  });
  // ⛔ **Only the newest read, and only for the clip still open** — the rule
  // `refreshEditor` follows (CRS6). ▶ With `refreshOpenEditors` answering every
  // seam change (CRA1), two reads in flight at once is the ordinary case, and
  // the older one landing last would put the clip back as it was.
  if (ticket !== newestView || useAudioEditor.getState().view?.clip !== open.clip) return;
  if (error !== undefined) {
    useAudioEditor.setState({ problem: error });
    return;
  }
  if (value === undefined) return;
  useAudioEditor.setState({ view: value, problem: undefined });
  await refreshWindow();
}

/** ⚠ Tests only. */
export function resetAudioEditorForTest(): void {
  useAudioEditor.setState({ view: undefined, problem: undefined, width: 0, ...OPENING });
}
