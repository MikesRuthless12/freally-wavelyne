/**
 * ⛔⛔ **DRAGS OUT OF THE DAW — TASK-367, the page's half.**
 *
 * A track, several tracks or the whole arrangement, dragged to the desktop or
 * into another program, as MIDI (a `.mid` per part, or one type-1 with Ctrl)
 * or as audio with the mix kept. Rust renders the files
 * (`wavelyne_app::dragout`) and Freally MIDI Master's `freally-drag` hands
 * them to the operating system.
 *
 * ## ⛔ Nothing here is an HTML5 drag, and that is the whole point
 *
 * A `dragstart` inside a webview is handed to the *page*, not to the window
 * server, so the desktop never sees a file — and inside WebView2 Tauri's own
 * file-drop handler takes every in-page drag before the page sees it anyway
 * (`lib/pointerDrag.ts`). So: no `draggable`, no `dataTransfer`, no
 * `setDragImage`. A pointer press, a threshold, and four commands — MIDI
 * Master's own gesture (`src/state/drag.ts` there), which is the one that
 * has been dropped into a DAW by a human.
 *
 * 1. `pointerdown` → nothing yet: a press that never travels is a click,
 *    which picks the track (review, 2026-10-30: C-2, C-3).
 * 2. `pointermove` past {@link THRESHOLD_PX} → the producer means it: the
 *    picture under the cursor is drawn and `drag_prepare` starts rendering on
 *    a thread of its own.
 * 3. When the files are ready and the button is still held → `drag_start`,
 *    which blocks until they let go.
 *
 * ⛔ **The producer can let go before the files are ready, and that is the case
 * to get right.** Starting the OS drag then would drop the files wherever the
 * cursor happened to be. So a release before the drag begins sends
 * `drag_cancel` instead — and the drag source checks the button natively too.
 */

import { create } from 'zustand';

import { callBackend, callBackendResult } from '../lib/backend';

/** How far the pointer moves before a press counts as a drag rather than a click. */
export const THRESHOLD_PX = 6;

/** How often the page asks whether the files are written. */
export const DRAG_POLL_MS = 40;

/**
 * ⛔ **How long to wait WITHOUT PROGRESS before giving up** — a stall clock,
 * re-armed every time the render reports it got further, so a long render is
 * bounded by stalling rather than by taking a long time.
 *
 * ⚠ **Thirty seconds, where MIDI Master waits ten**, and the reason is the
 * plugins: an audio drag starts a sandbox of its own for every VST 3 and CLAP
 * on the session before its first render reports anything (TASK-368's
 * `OfflineVoices`), and a session with a dozen of them is honestly that slow
 * to begin.
 */
export const DRAG_STALL_MS = 30_000;

/** MIDI, or audio with the mix kept. */
export type DragFormat = 'midi' | 'audio';

/** What is being picked up: some tracks, or the whole arrangement. */
export type DragSubject =
  { readonly whole: true } | { readonly whole: false; readonly tracks: readonly string[] };

/** What `drag_status` answers — `freally_drag::Status`, mirrored by hand. */
type DragStatus =
  | { state: 'idle' }
  | { state: 'preparing'; done?: number }
  | { state: 'ready' }
  | { state: 'failed'; reason: string };

/** The picture under the cursor, as `drag_start` takes it. */
export interface PreviewPayload {
  readonly width: number;
  readonly height: number;
  /** Straight RGBA, top row first, base64. */
  readonly rgba: string;
}

/**
 * ⚠ **What the shell says beside the picture**, per layout: with no modifier,
 * and while Ctrl is held. Windows rewrites it mid-drag as the modifier moves;
 * the picture cannot change once the drag has begun. Translated here, because
 * a sentence written in Rust would be the one thing the producer reads during
 * a drag and the only one not in their language.
 */
export interface Told {
  readonly plain: string;
  readonly stacked: string;
}

/**
 * The live state of one press, owned by the handle it started on.
 *
 * ⚠ Mutable and outside React on purpose: it changes on raw pointer events and
 * must not cost a render. Owned by the handle, not the store, so a second
 * handle pressed mid-gesture cannot clear the first one's `held`.
 */
export interface Gesture {
  /** False once the producer lets go. */
  held: boolean;
  /** True once the pointer has travelled past the threshold. */
  moved: boolean;
  /** Drawn at the threshold, sent with `drag_start`. */
  preview: PreviewPayload | null;
  /** Sent with `drag_start`, or `null` where Ctrl has nothing to choose. */
  told: Told | null;
}

interface DragOutState {
  /**
   * ⛔ **Whether this build has a native drag source at all — answered by
   * Rust, never inferred.** A handle that looks draggable and drops nothing is
   * worse than no handle: the producer blames the other program. `false` until
   * asked, and `false` with no backend.
   */
  readonly supported: boolean;
  /** What a handle drags as. */
  readonly format: DragFormat;
  /**
   * ⛔ **The tracks picked to go together.** A click on a handle picks its
   * track (the handle lights green); dragging any picked handle takes every
   * picked track, and dragging one that is not picked takes that track alone.
   */
  readonly picked: readonly string[];
  readonly phase: 'idle' | 'preparing' | 'dragging' | 'failed';
  /** How far the render has got, 0–1, while `phase` is `preparing`. */
  readonly progress: number;
  /** Why the last drag could not be made, as Rust said it. */
  readonly problem: string | null;
  /**
   * ⚠ The render stopped reporting for {@link DRAG_STALL_MS} and was given up
   * on — the page's own sentence, so it is a flag the bar translates rather
   * than English written into the store.
   */
  readonly stalled: boolean;
}

const INITIAL: DragOutState = {
  supported: false,
  format: 'midi',
  picked: [],
  phase: 'idle',
  progress: 0,
  problem: null,
  stalled: false,
};

export const useDragOut = create<DragOutState>(() => INITIAL);

/** ⚠ Asked once, when the arrangement mounts: the answer is compiled in. */
export async function loadDragSupport(): Promise<void> {
  const supported = await callBackend<boolean>('drag_supported');
  useDragOut.setState({ supported: supported === true });
}

export function setDragFormat(format: DragFormat): void {
  useDragOut.setState({ format });
}

/** Pick a track to go with the others, or put it back. */
export function togglePicked(track: string): void {
  const { picked } = useDragOut.getState();
  useDragOut.setState({
    picked: picked.includes(track) ? picked.filter((id) => id !== track) : [...picked, track],
  });
}

/**
 * ⛔ **What a press on `track`'s handle picks up**: every picked track still in
 * the arrangement when this one is among them, or this one alone.
 *
 * ⚠ `existing` is the arrangement's tracks now, so a pick that an undo or a
 * peer's edit took away is not sent to be refused.
 */
export function subjectFor(track: string, existing: readonly string[]): DragSubject {
  const picked = useDragOut.getState().picked.filter((id) => existing.includes(id));
  return { whole: false, tracks: picked.includes(track) ? picked : [track] };
}

export function dismissDragProblem(): void {
  useDragOut.setState({ problem: null, stalled: false, phase: 'idle' });
}

const sleep = (ms: number): Promise<void> =>
  new Promise((done) => {
    setTimeout(done, ms);
  });

/**
 * ⛔ **Run one drag, from the press to the drop.** Resolves when it has ended,
 * one way or another.
 */
export async function beginDrag(
  subject: DragSubject,
  format: DragFormat,
  gesture: Gesture,
): Promise<void> {
  const state = useDragOut.getState();
  // ⛔ `failed` is a state a fresh press clears, not one it bounces off.
  if (!state.supported || state.phase === 'preparing' || state.phase === 'dragging') return;
  useDragOut.setState({ phase: 'preparing', problem: null, stalled: false, progress: 0 });

  const prepared = await callBackendResult<null>('drag_prepare', {
    tracks: subject.whole ? [] : subject.tracks,
    whole: subject.whole,
    format,
  });
  if (prepared.error !== undefined) {
    useDragOut.setState({ phase: 'failed', problem: prepared.error });
    return;
  }

  let until = Date.now() + DRAG_STALL_MS;
  // ⚠ Cached, so the poll stops once the answer can no longer change.
  let ready = false;
  for (;;) {
    // ⛔ Checked before the status: a producer who let go never reaches
    // `drag_start`, however ready the files are.
    if (!gesture.held) {
      await callBackend('drag_cancel');
      useDragOut.setState({ phase: 'idle' });
      return;
    }
    if (Date.now() > until) {
      await callBackend('drag_cancel');
      useDragOut.setState({ phase: 'failed', stalled: true });
      return;
    }
    if (!ready) {
      const asked = await callBackendResult<DragStatus>('drag_status');
      const status = asked.value;
      if (asked.error !== undefined || status === undefined) {
        useDragOut.setState({
          phase: asked.error === undefined ? 'idle' : 'failed',
          problem: asked.error ?? null,
        });
        return;
      }
      if (status.state === 'failed') {
        useDragOut.setState({ phase: 'failed', problem: status.reason });
        return;
      }
      // ⚠ `idle` means a newer press took the slot: this one was superseded.
      if (status.state === 'idle') {
        useDragOut.setState({ phase: 'idle' });
        return;
      }
      if (status.state === 'preparing') {
        const done = typeof status.done === 'number' ? status.done : 0;
        // ⛔ Any CHANGE re-arms the stall clock — a second press zeroes the
        // figure, so it can legitimately go down.
        if (done !== useDragOut.getState().progress) {
          until = Date.now() + DRAG_STALL_MS;
          useDragOut.setState({ progress: done });
        }
      }
      ready = status.state === 'ready';
    }
    // ⛔⛔ **Re-tested after the await.** A producer who let go during the
    // round trip would otherwise fall straight through to `drag_start`.
    if (ready && gesture.moved && gesture.held) break;
    await sleep(DRAG_POLL_MS);
  }

  useDragOut.setState({ phase: 'dragging' });
  // ⚠ Blocks for the whole gesture — Rust is inside the OS drag loop.
  const dropped = await callBackendResult<'copied' | 'refused' | 'cancelled'>('drag_start', {
    preview: gesture.preview,
    told: gesture.told,
  });
  useDragOut.setState(
    dropped.error === undefined ? { phase: 'idle' } : { phase: 'failed', problem: dropped.error },
  );
}

/**
 * The producer let go before it became a drag.
 *
 * ⚠ `preparing` is left to `beginDrag`'s own loop, which is about to see the
 * gesture is no longer held and cancel it; and `failed` is left so the
 * sentence stays up long enough to be read.
 */
export function abandonDrag(): void {
  if (useDragOut.getState().phase !== 'dragging') return;
  void callBackend('drag_cancel');
  useDragOut.setState({ phase: 'idle' });
}

/** ⚠ For a test that needs the store not to leak between cases. */
export function resetDragOutForTest(): void {
  useDragOut.setState(INITIAL, true);
}
