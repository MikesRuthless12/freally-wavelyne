/**
 * ⛔⛔ **THE BROWSER'S PREVIEW PLAYER.**
 *
 * ▶ **A name and a sentence are not a sound.** The browser lists seventy-five
 * devices and, once a folder is chosen, every sample under it. Deciding between
 * two of them used to mean adding one to a track, drawing a note, pressing
 * play, listening, deleting it and doing the same for the other.
 *
 * ⛔ **The playhead is polled, not pushed.** It is written by the audio thread
 * on every block; an event per block would be six hundred messages a second
 * across the webview bridge. ⚠ **And only while something is watching** — the
 * loop starts on the first subscriber and stops on the last, so a session with
 * the browser hidden is not polling for nobody. Same rule as `meters.ts`.
 */

import { useEffect } from 'react';
import { create } from 'zustand';

import type { BrowseListing } from '../bindings/BrowseListing';
import type { PreviewShape } from '../bindings/PreviewShape';
import type { PreviewState } from '../bindings/PreviewState';
import { callBackend } from '../lib/backend';

/** What the panel is showing, and what it is playing. */
interface PreviewStore {
  /** What the engine says it is doing. */
  readonly state: PreviewState;
  /** The drawn shape of what is loaded. */
  readonly shape: PreviewShape;
  /** The folder listing, or the empty one before a root is chosen. */
  readonly listing: BrowseListing;
  /**
   * ⛔ **What is loaded**, so the panel can name it above the waveform.
   *
   * ⚠ Held here rather than derived from the listing: an instrument is not in
   * the listing at all, and the panel must say *"Crucible"* the same way it
   * says *"kick_01.wav"*.
   */
  readonly loaded: { readonly label: string; readonly kind: 'device' | 'file' } | null;
  /**
   * ⛔ **Why nothing is loaded**, when a producer clicked something and got
   * silence. ⚠ `'needsSample'` is the honest answer for the five samplers, not
   * a failure — they cannot sound until a file is in them.
   */
  readonly refusal: 'needsSample' | 'unreadable' | null;
}

const EMPTY_STATE: PreviewState = {
  playing: false,
  looping: false,
  reverse: false,
  position: 0,
  frames: 0,
  sampleRate: 0,
  generation: 0,
};

const EMPTY_SHAPE: PreviewShape = { low: [], high: [], seconds: 0 };

const EMPTY_LISTING: BrowseListing = {
  path: '',
  parent: null,
  entries: [],
  hasRoot: false,
};

export const usePreview = create<PreviewStore>(() => ({
  state: EMPTY_STATE,
  shape: EMPTY_SHAPE,
  listing: EMPTY_LISTING,
  loaded: null,
  refusal: null,
}));

/**
 * ⛔ **How many columns of waveform to ask for.**
 *
 * ⚠ Asked for once at a fixed width rather than measured per render: the shape
 * is fetched from the backend, and re-fetching on every pixel of a drag would
 * be a round trip per animation frame. The SVG scales to whatever width the
 * panel has, and 480 columns is finer than any panel this narrow can draw.
 */
const COLUMNS = 480;

/** ⚠ Refreshes the waveform for whatever is now loaded. */
async function readShape(): Promise<void> {
  const shape = await callBackend<PreviewShape>('preview_shape', { columns: COLUMNS });
  usePreview.setState({ shape: shape ?? EMPTY_SHAPE });
}

/**
 * ⛔ **Sound a stock device that is on no track.**
 *
 * ⚠ Answers `false` when the device cannot demonstrate itself. The panel shows
 * the reason rather than a button that does nothing.
 */
export async function previewDevice(typeId: string, label: string): Promise<void> {
  const sounded = await callBackend<boolean>('preview_device', { typeId });
  if (sounded !== true) {
    usePreview.setState({ refusal: 'needsSample', loaded: null, shape: EMPTY_SHAPE });
    return;
  }
  usePreview.setState({ loaded: { label, kind: 'device' }, refusal: null });
  await readShape();
}

/** ⛔ **Sound a file the producer browsed to.** */
export async function previewFile(path: string, label: string): Promise<void> {
  const sounded = await callBackend<boolean>('preview_file', { path });
  if (sounded !== true) {
    usePreview.setState({ refusal: 'unreadable', loaded: null, shape: EMPTY_SHAPE });
    return;
  }
  usePreview.setState({ loaded: { label, kind: 'file' }, refusal: null });
  await readShape();
}

/** Start it again from wherever the playhead is. */
export async function previewPlay(): Promise<void> {
  await callBackend('preview_play', {});
}

/** Stop and rewind. */
export async function previewStop(): Promise<void> {
  await callBackend('preview_stop', {});
}

/** ⚠ Owner instruction: *"loop button that can be enabled/disabled"*. */
export async function previewSetLooping(looping: boolean): Promise<void> {
  await callBackend('preview_set_looping', { looping });
}

/**
 * ⛔ **Which way it plays.**
 *
 * ⚠ Owner instruction: *"Left arrow plays the instrument/sample backwards,
 * Right arrow plays the instrument/sample forwards."* Setting a direction also
 * starts it, because pressing an arrow is a request to hear it that way — not a
 * preference to apply the next time somebody presses play.
 */
export async function previewSetReverse(reverse: boolean): Promise<void> {
  await callBackend('preview_set_reverse', { reverse });
  await callBackend('preview_play', {});
}

/** ⛔ **Choose a folder to browse, in a native dialog.** */
export async function previewPickRoot(): Promise<void> {
  const listing = await callBackend<BrowseListing>('preview_pick_root', {});
  usePreview.setState({ listing: listing ?? EMPTY_LISTING });
}

/** Open a folder that is already inside a chosen root. */
export async function previewBrowse(path: string): Promise<void> {
  const listing = await callBackend<BrowseListing>('preview_browse', { path });
  usePreview.setState({ listing: listing ?? EMPTY_LISTING });
}

/** ⚠ The folders already chosen, read once when the panel opens. */
export async function previewRefreshRoots(): Promise<void> {
  const listing = await callBackend<BrowseListing>('preview_roots', {});
  usePreview.setState({ listing: listing ?? EMPTY_LISTING });
}

/**
 * ⛔ **Poll the playhead while the panel is on screen.**
 *
 * ⚠ **Thirty a second, not sixty.** The playhead is a progress fill and a
 * seconds readout, and neither needs frame accuracy — a meter does, which is
 * why `meters.ts` runs faster. Half the traffic for a difference nobody can
 * see.
 */
const POLL_MS = 33;

let watchers = 0;
let timer: ReturnType<typeof setInterval> | null = null;
let lastGeneration = 0;

function start(): void {
  if (timer !== null) return;
  timer = setInterval(() => {
    void (async () => {
      const state = await callBackend<PreviewState>('preview_state', {});
      if (!state) return;
      usePreview.setState({ state });
      // ⛔ **A new sound needs a new waveform**, and the generation is the only
      // way to tell one that just started from the one already drawn — both are
      // at position zero.
      if (state.generation !== lastGeneration) {
        lastGeneration = state.generation;
        await readShape();
      }
    })();
  }, POLL_MS);
}

function stop(): void {
  if (timer === null) return;
  clearInterval(timer);
  timer = null;
}

/**
 * ⛔ **Runs the poll for as long as a component wants it.**
 *
 * ⚠ Counted rather than a boolean: two panels open at once must not have the
 * first one closing turn the second one's playhead off.
 */
export function usePreviewPolling(): void {
  useEffect(() => {
    watchers += 1;
    start();
    return () => {
      watchers -= 1;
      if (watchers <= 0) {
        watchers = 0;
        stop();
      }
    };
  }, []);
}

/**
 * ⛔ **Seconds, as a producer reads them.**
 *
 * ⚠ Owner instruction: *"it should have a seconds / total seconds."* One
 * decimal: a preview is seconds long and a hundredth of a second is noise on a
 * number that moves thirty times a second.
 */
export function formatSeconds(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return '0.0s';
  return `${seconds.toFixed(1)}s`;
}

/** How far through, `0…1`. ⚠ Zero rather than `NaN` when nothing is loaded. */
export function progressOf(state: PreviewState): number {
  if (state.frames <= 0) return 0;
  return Math.min(1, Math.max(0, state.position / state.frames));
}

/** How long it has been playing, in seconds. */
export function elapsedOf(state: PreviewState): number {
  if (state.sampleRate <= 0) return 0;
  return state.position / state.sampleRate;
}

/** How long the whole thing is, in seconds. */
export function totalOf(state: PreviewState): number {
  if (state.sampleRate <= 0) return 0;
  return state.frames / state.sampleRate;
}
