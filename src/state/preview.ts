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

import type { Auditionable } from '../bindings/Auditionable';
import type { BrowseEntry } from '../bindings/BrowseEntry';
import type { BrowseListing } from '../bindings/BrowseListing';
import type { PreviewShape } from '../bindings/PreviewShape';
import type { PreviewState } from '../bindings/PreviewState';
import type { Axes } from '../bindings/Axes';
import type { Role } from '../bindings/Role';
import type { Indexing } from '../bindings/Indexing';
import type { MidiPreview } from '../bindings/MidiPreview';
import type { MidiShape } from '../bindings/MidiShape';
import { formatSeconds } from '../components/explorer/waveform';
import { callBackend } from '../lib/backend';

export { formatSeconds };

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
  readonly loaded: {
    readonly label: string;
    readonly kind: 'device' | 'file' | 'midi';
    /**
     * ⛔⛔ **HOW LONG THE MUSIC IS**, for a `.mid` — shorter than the rendered
     * buffer by the release tail.
     *
     * ⚠ **This is the number the playhead and the readout divide by**, and it
     * is the fix for TASK-093's second recorded bug: *"rendering a longer
     * buffer than the clip"*. `undefined` for everything else, where the buffer
     * and the sound are the same length.
     */
    readonly music?: number;
    /** ⛔ The clip to draw, for a `.mid` — TASK-093. */
    readonly clip?: MidiShape;
  } | null;
  /**
   * ⛔ **Why nothing is loaded**, when a producer clicked something and got
   * silence. ⚠ `'needsSample'` is the honest answer for the five samplers, not
   * a failure — they cannot sound until a file is in them.
   */
  readonly refusal: 'needsSample' | 'noVoice' | 'unreadable' | null;
  /**
   * ⛔ **Which devices can be previewed, and which need a file first.**
   *
   * ⚠ Read from the roster rather than guessed from the row: an effect, a
   * sampler with nothing in it and a synth are three different answers, and the
   * panel used to give all of them the sampler's.
   */
  readonly auditionable: Auditionable;
  /**
   * ⛔ **What the producer has typed to narrow the folder.**
   *
   * ⚠ **Over the folder you are IN, not over the disk.** A search that walked
   * every root would be a different feature with a different cost — this is the
   * one the plugin list above already has, applied to the rows below it.
   */
  readonly filter: string;
  /**
   * ⛔⛔ **WHICH HALF OF THE ROSTER THE PITCH-MOD PILL IS SHOWING.**
   *
   * ▶ Owner instruction, 2026-09-02: *"i also want to ensure that this app
   * actually 'filters' the 'pitch modulateable' instruments by a pill just like
   * 'Freally MIDI Master' does, so that way you know exactly which instruments
   * you can modulate the pitch within"*.
   *
   * ⚠ **Three states, and `null` is the default rather than a fourth.** `null`
   * is *both* — the unfiltered roster. `true` is the 91 that have it, `false`
   * the 157 that do not. Pressing the pill that is already down returns to
   * `null`, which is `Freally MIDI Master`'s own gesture and the one a producer
   * already has in their hands.
   *
   * ⛔ **A filter, never a folder.** The split cuts straight through the
   * families — Percussion alone is 11 with and 82 without — so a folder would
   * have to duplicate most of the tree and a producer hunting a Marimba would
   * have to know which of two copies to open.
   */
  readonly pitchMod: boolean | null;
  /**
   * ⛔⛔ **THE TWO TAG AXES — TASK-091B.**
   *
   * ⚠ **Two arrays, not one.** *Within* an axis the pills are an OR (pressing a
   * second family widens the answer, which is what a set of pills means);
   * *between* the axes they are an AND (Plucked + Chords is a plucked
   * instrument that serves chords). One array could not express the difference,
   * and the intersection is the whole feature.
   */
  readonly families: readonly string[];
  readonly roles: readonly Role[];
  /** What there is to draw, fetched once when the panel opens. */
  readonly axes: Axes;
  /**
   * ⛔⛔ **THE INDEXING PASS, AND IT IS ALWAYS A NUMBER — TASK-092.**
   *
   * ▶ *"A determinate indexing bar with a file count — never an indeterminate
   * spinner."* ⚠ `null` when nothing is indexing, which is **not** the same as
   * a pass at zero: one draws nothing, the other draws an empty bar.
   */
  readonly indexing: Indexing | null;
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
  auditionable: { plays: [], needsSample: [] },
  filter: '',
  pitchMod: null,
  families: [],
  roles: [],
  axes: { families: [], roles: [] },
  indexing: null,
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

/**
 * ⛔⛔ **WHICH PREVIEW THE PRODUCER ACTUALLY ASKED FOR LAST.**
 *
 * ▶ TASK-091A: *"every press must cut the previous preview dead first. Walking
 * a folder quickly is the normal way to use this, and a preview that overlaps
 * its predecessor turns a sample browser into a drone."* And: *"the decode has
 * to be cancellable, not merely fast — a two-minute stem selected by accident
 * must stop the instant the next arrow press arrives."*
 *
 * ⛔⛔ **THIS IS ALSO TASK-091's FIRST RECORDED BUG.** *"A `.mid` sounding the
 * previously selected `.wav`"* has a second cause besides the kind not
 * travelling with the row (fixed at EXP-06): **a slow preview resolving after a
 * fast later one.** Hold `↓` down a folder and three requests are in flight;
 * whichever the backend finishes LAST used to win the panel, so the label, the
 * waveform and the sound could each belong to a different file.
 *
 * ⚠ **A ticket, not an `AbortController`.** The work is in Rust behind a Tauri
 * command that has already been dispatched; the honest thing this side can do
 * is refuse to *apply* a stale answer. The backend replaces the voice's buffer
 * on each load, so the sound is already cut — what was not cut was the state
 * update trailing behind it.
 */
let requested = 0;

/** Claims the next ticket. The caller applies its result only if it still holds it. */
function claim(): number {
  requested += 1;
  return requested;
}

/** Is this ticket still the one the producer is waiting on? */
function current(ticket: number): boolean {
  return ticket === requested;
}

/** ⚠ For a test that needs the counter not to leak between cases. */
export function resetPreviewTicketForTest(): void {
  requested = 0;
}

/** ⚠ Refreshes the waveform for whatever is now loaded. */
async function readShape(ticket?: number): Promise<void> {
  const shape = await callBackend<PreviewShape>('preview_shape', { columns: COLUMNS });
  // ⛔ **A waveform belongs to the sound it was fetched for.** Without this the
  // panel can draw the shape of a file that is no longer playing — the visible
  // half of the same race.
  if (ticket !== undefined && !current(ticket)) return;
  usePreview.setState({ shape: shape ?? EMPTY_SHAPE });
}

/**
 * ⛔ **Sound a stock device that is on no track.**
 *
 * ⚠ Answers `false` when the device cannot demonstrate itself. The panel shows
 * the reason rather than a button that does nothing.
 */
export async function previewDevice(
  typeId: string,
  label: string,
  needsSample = false,
): Promise<void> {
  const sounded = await callBackend<boolean>('preview_device', { typeId });
  if (sounded !== true) {
    // ⛔⛔ **WHICH REFUSAL IT IS, FROM THE ROW THAT KNOWS.**
    //
    // ▶ A sampler needs a file; an effect has no voice and never will. ⚠ This
    // used to consult a separate list fetched by the panel — and when the panel
    // was rebuilt, nothing fetched it any more, so every sampler was told it
    // had no voice. **Third time in this one feature that a mechanism outlived
    // its only caller.** `DeviceRow` already carries the answer; it comes from
    // the row now, and there is no second list to fall out of step.
    usePreview.setState({
      refusal: needsSample ? 'needsSample' : 'noVoice',
      loaded: null,
      shape: EMPTY_SHAPE,
    });
    return;
  }
  usePreview.setState({ loaded: { label, kind: 'device' }, refusal: null });
  await readShape();
}

/** ⛔ **Sound a file the producer browsed to.** */
export async function previewFile(path: string, label: string): Promise<void> {
  const ticket = claim();
  const sounded = await callBackend<boolean>('preview_file', { path });
  // ⛔ **A newer press has already happened — say nothing.** See `requested`.
  if (!current(ticket)) return;
  if (sounded !== true) {
    usePreview.setState({ refusal: 'unreadable', loaded: null, shape: EMPTY_SHAPE });
    return;
  }
  usePreview.setState({ loaded: { label, kind: 'file' }, refusal: null });
  await readShape(ticket);
}

/**
 * ⛔⛔ **PLAY A `.mid` THROUGH THE NAMED DEFAULT INSTRUMENT.**
 *
 * ▶ `build-explorer-prompts.md` § 4A: *"the midi plays with a 'default' sound
 * like in Ableton for midi files."* The instrument is named once, in Rust —
 * `preview::MIDI_DEFAULT_INSTRUMENT` — so nothing here decides what "default"
 * means.
 *
 * ⛔⛔ **A DIFFERENT FUNCTION FROM `previewFile`, AND THAT IS THE FIX.** ▶ The
 * bug TASK-091 records is *"a `.mid` sounding the previously selected `.wav`"*,
 * and its cause was one path that sniffed what to do. The caller reads
 * `BrowseEntry.kind` — which the listing put there — and calls the one that
 * matches, so the player is **told** the kind changed rather than inferring it.
 *
 * ⚠ **`music` is shorter than the buffer**, by the release tail. It is kept so
 * the playhead can be driven by the length of the music rather than the length
 * of what was rendered — the second of the two ways Freally MIDI Master got
 * this playhead wrong.
 */
export async function previewMidi(path: string, label: string): Promise<void> {
  const ticket = claim();
  const answer = await callBackend<MidiPreview | null>('preview_midi', { path });
  if (!current(ticket)) return;
  if (answer === undefined || answer === null) {
    usePreview.setState({ refusal: 'unreadable', loaded: null, shape: EMPTY_SHAPE });
    return;
  }
  usePreview.setState({
    loaded: { label, kind: 'midi', music: answer.seconds, clip: answer.shape },
    refusal: null,
  });
  // ⛔ **No waveform is fetched for a `.mid`** — TASK-093. It draws as a CLIP,
  // and the waveform of the render is a picture of the piano rather than of the
  // music. ⚠ The strip is cleared so a `.wav` selected before it does not leave
  // its outline under the notes.
  usePreview.setState({ shape: EMPTY_SHAPE });
}

/**
 * ⛔ **Play whichever kind this row is.**
 *
 * ⚠ **One place that maps a kind to a call**, so the browser's rows, the
 * keyboard walk and anything added later cannot each grow their own opinion
 * about what a `.mid` does. A `folder` answers `false` — it navigates, and the
 * caller does that rather than this deciding to.
 */
export async function previewEntry(entry: BrowseEntry): Promise<boolean> {
  switch (entry.kind) {
    case 'audio':
      await previewFile(entry.path, entry.name);
      return true;
    case 'midi':
      await previewMidi(entry.path, entry.name);
      return true;
    case 'folder':
      return false;
  }
}

/**
 * ⛔ **Which devices to offer a preview on**, read once when the panel opens.
 *
 * ⚠ Without it the browser drew a play button on all seventy-five, sixty-four
 * of which have no voice at all — and clicking `Whetstone`, a compressor,
 * answered *"this instrument is silent until you load a sample into it"*.
 */
export async function previewRefreshAuditionable(): Promise<void> {
  const answer = await callBackend<Auditionable>('preview_auditionable', {});
  usePreview.setState({
    auditionable: answer ?? { plays: [], needsSample: [] },
  });
}

/**
 * ⛔ **Fetch the axes once**, when the panel opens.
 *
 * ⚠ Not per keystroke and not per navigation: the taxonomy is compiled in and
 * cannot change while the application runs.
 */
export async function refreshAxes(): Promise<void> {
  const axes = await callBackend<Axes>('browser_axes', {});
  if (axes !== undefined) usePreview.setState({ axes });
}

/**
 * ⛔ **Press a family pill, or press it again to lift it.**
 *
 * ⚠ **Toggling rather than a radio**, because the axis is an OR — a producer
 * looking for a plucked *or* a keyed instrument presses both.
 */
export function toggleTagFamily(family: string): void {
  const { families } = usePreview.getState();
  usePreview.setState({
    families: families.includes(family)
      ? families.filter((had) => had !== family)
      : [...families, family],
  });
}

/** The same, on the role axis. */
export function toggleTagRole(role: Role): void {
  const { roles } = usePreview.getState();
  usePreview.setState({
    roles: roles.includes(role) ? roles.filter((had) => had !== role) : [...roles, role],
  });
}

/** ⚠ Both axes at once — see `TagFilter`'s note on why Clear exists. */
export function clearTagFilter(): void {
  usePreview.setState({ families: [], roles: [] });
}

/**
 * ⛔⛔ **THE INTERSECTION, ON THE ROWS THE PAGE ALREADY HAS.**
 *
 * ▶ TASK-091B: *"the filter is an INDEX, built once and cached, never a scan
 * per keystroke."* The tags travel on each `DeviceRow`, so narrowing is a
 * predicate over an array already in memory rather than a round trip — which is
 * what has to stay true when `synth/`'s Phase 4.8 takes the roster from 248
 * instruments to 975.
 *
 * **OR within an axis, AND between them**, and an empty axis is not a filter.
 * ⚠ The same rule as `tags::matching` in Rust, stated in both places because
 * both narrow — and asserted in `tagfilter.test.tsx` so they cannot drift.
 */
export function keepTagged(
  row: { readonly family: string; readonly roles: readonly Role[] },
  families: readonly string[],
  roles: readonly Role[],
): boolean {
  if (families.length > 0 && !families.includes(row.family)) return false;
  if (roles.length > 0 && !roles.some((role) => row.roles.includes(role))) return false;
  return true;
}

/**
 * ⛔ **Index a folder's waveforms**, so the first look at each one is instant.
 *
 * ⚠ **The bar is cleared when the pass finishes**, not left at 100 %: a full
 * bar that never goes away is a control saying *something happened once*.
 */
export async function indexFolder(path: string): Promise<void> {
  // ⛔ **The pass is started BEFORE the first poll**, not after it. A poll that
  // ran first would read the state of a pass that has not begun — which on the
  // very first run is a total of zero, and that is the spinner this bar exists
  // to not be.
  const running = callBackend<Indexing>('preview_index', { path });

  const poll = setInterval(() => {
    void tick();
  }, INDEX_POLL_MS);

  try {
    await running;
  } finally {
    clearInterval(poll);
    // ⚠ **Cleared when the pass finishes, not left at 100 %**: a full bar that
    // never goes away is a control saying *something happened once*.
    usePreview.setState({ indexing: null });
  }
}

/**
 * ⛔ **How often the page asks where the pass has got to.**
 *
 * ⚠ **Four times a second, and it is a POLL on purpose.** `invoke` is a queue
 * and the meters take the snapshot to avoid it — but a progress line read at a
 * glance is not a meter, 250 ms of lateness in *"4 000 of 11 000"* is invisible,
 * and the line carries a **file name**, which a fixed-size snapshot header
 * cannot. ▶ Nothing polls when no pass is running.
 */
const INDEX_POLL_MS = 250;

/** One ask. ⚠ A pass that has finished answers `done === total` and stops. */
async function tick(): Promise<void> {
  const progress = await callBackend<Indexing>('preview_indexing', {});
  // ⛔⛔ **A TOTAL OF ZERO IS NOT A PASS, IT IS THE ABSENCE OF ONE.** TASK-092:
  // *"a determinate indexing bar with a file count — never an indeterminate
  // spinner."* Drawing 0 of 0 is that spinner wearing a bar's clothes, so the
  // bar's first frame is the first answer that has a denominator in it.
  if (progress !== undefined && progress.total > 0) absorbIndexing(progress);
}

/**
 * ⚠ What the last poll said.
 *
 * ⛔ **This used to be fed by a Tauri event and could never have run.**
 * `preview_index` published each file with `app.emit("preview://indexing")`,
 * which needs `core:event:allow-listen` — a capability this product grants
 * nowhere. See the closing note in `lib/backend.ts`.
 */
export function absorbIndexing(progress: Indexing): void {
  usePreview.setState({ indexing: progress });
}

/** ⚠ Holds where it is — distinct from stop, which rewinds. */
export async function previewPause(): Promise<void> {
  await callBackend('preview_pause', {});
}

/** ⛔ **Play from a point on the waveform**, `0…1` across it. */
export async function previewSeek(fraction: number): Promise<void> {
  await callBackend('preview_seek', { fraction });
}

/** The same without re-triggering, for a drag along the waveform. */
export async function previewScrub(fraction: number): Promise<void> {
  await callBackend('preview_scrub', { fraction });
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

/** ⛔ **Narrow the folder to what matches.** */
export function setPreviewFilter(filter: string): void {
  usePreview.setState({ filter });
}

/**
 * ⛔ **Narrow the instrument list to one half of the pitch-modulation split.**
 *
 * ⚠ **`null` clears it**, and pressing the pill that is already down is how a
 * producer gets back there — see [`PreviewStore.pitchMod`].
 */
export function setPitchModFilter(pitchMod: boolean | null): void {
  usePreview.setState({ pitchMod });
}

/**
 * ⛔ **The rows that survive the filter.**
 *
 * ⚠ **Folders are kept when their own name matches**, and are not searched
 * into: a filter that silently descended would show a `kick.wav` from a folder
 * the producer is not looking at, with nothing on the row to say where it came
 * from.
 *
 * ⚠ Case-insensitive and trimmed, because a producer typing into a box is not
 * spelling a path.
 */
export function matching(entries: readonly BrowseEntry[], filter: string): BrowseEntry[] {
  const needle = filter.trim().toLowerCase();
  if (needle === '') return [...entries];
  return entries.filter((entry) => entry.name.toLowerCase().includes(needle));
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

/**
 * ⛔ **Clear what a test typed into the filter.**
 *
 * ⚠ **The filter is module state too.** A test that typed *compressor* leaves
 * it there for the next one, which then cannot find a plugin for a reason that
 * has nothing to do with what it is checking. `resetBrowserForTest` exists for
 * the same reason, one module over, and this is the second store that needed
 * it.
 */
export function resetPreviewForTest(): void {
  usePreview.setState({
    indexing: null,
    families: [],
    roles: [],
    filter: '',
    pitchMod: null,
    loaded: null,
    refusal: null,
  });
}
