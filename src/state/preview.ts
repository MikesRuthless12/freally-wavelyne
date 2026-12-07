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
import { shallow } from 'zustand/shallow';

import type { BrowseEntry } from '../bindings/BrowseEntry';
import type { PreviewShape } from '../bindings/PreviewShape';
import type { PreviewState } from '../bindings/PreviewState';
import type { Axes } from '../bindings/Axes';
import type { Role } from '../bindings/Role';
import type { Indexing } from '../bindings/Indexing';
import type { MidiShape } from '../bindings/MidiShape';
import type { Overtaken } from '../bindings/Overtaken';
import type { Rendered } from '../bindings/Rendered';
import type { Sounded } from '../bindings/Sounded';
import { callBackend } from '../lib/backend';
import { isPanelAwake } from './panels';

export { formatSeconds } from '../lib/bars';

/** What the panel is showing, and what it is playing. */
interface PreviewStore {
  /** What the engine says it is doing. */
  readonly state: PreviewState;
  /** The drawn shape of what is loaded. */
  readonly shape: PreviewShape;
  /**
   * ⛔ **What is loaded**, so the panel can name it above the waveform.
   *
   * ⚠ Held here rather than derived from a folder listing: an instrument is
   * not in one at all, and the panel must say *"Wavelyne Modelled Synth"* the same way it says
   * *"kick_01.wav"*.
   */
  readonly loaded: {
    readonly label: string;
    readonly kind: 'device' | 'file' | 'midi';
    /**
     * ⛔ **The file's path, for a file** — TASK-466: what Wavelyne Grain Layers puts on a layer
     * when asked for "the explorer's previewed file". ⚠ The backend lets it in only through
     * `Roots::knows` (`grain_layers_take`); the page never names a file it was not shown.
     */
    readonly path?: string;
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

const EMPTY_SHAPE: PreviewShape = { low: [], high: [], rms: [], seconds: 0 };

export const usePreview = create<PreviewStore>(() => ({
  state: EMPTY_STATE,
  shape: EMPTY_SHAPE,
  loaded: null,
  refusal: null,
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
  // ⛔ TASK-679D: every press that sounds something (or stops it) claims, so the
  // player's position is followed fast from here.
  wakePoll();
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

/**
 * ⛔⛔ **"A NEWER AUDITION OWNS THE VOICE"** — the backend's own answer for an
 * audition it overtook (`Overtaken`, F2P-1 of M3's closeout round two).
 *
 * ▶ The page's ticket cannot always see it: the backend's newer audition can
 * be one the page never numbered (a stop, a kit sound from the drum machine).
 * It came back as a refused call, and the sync auditions as `false` — so a
 * `.wav` pressed then was called *unreadable*. ⚠ Handled, by the newer one:
 * say nothing, fall back to nothing.
 */
export function isStale(answer: Sounded | Rendered | undefined): answer is Overtaken {
  return typeof answer === 'object' && answer !== null && 'stale' in answer;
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
  // ⛔ **It claims the ticket as well**, found by reading 2026-09-24: without
  // one, a slow `.wav` still in flight landed after this and put the file's
  // label and waveform over the instrument that was sounding — and a slow
  // refusal here wiped a file pressed after it. See `requested`.
  const ticket = claim();
  const sounded = await callBackend<Sounded>('preview_device', { typeId });
  if (!current(ticket) || isStale(sounded)) return;
  if (sounded !== true) {
    // ⛔⛔ **WHICH REFUSAL IT IS, FROM THE ROW THAT KNOWS.**
    //
    // ▶ A sampler needs a file; an effect has no voice and never will. ⚠ This
    // used to consult a separate list fetched by the panel — and when the panel
    // was rebuilt, nothing fetched it any more, so every sampler was told it
    // had no voice. **Third time in this one feature that a mechanism outlived
    // its only caller.** `DeviceRow` already carries the answer; it comes from
    // the row now, and there is no second list to fall out of step.
    previewDeviceRefused(needsSample ? 'needsSample' : 'noVoice');
    return;
  }
  usePreview.setState({ loaded: { label, kind: 'device' }, refusal: null });
  await readShape(ticket);
}

/**
 * ⛔ **Claim the next ticket** — for a caller outside this file that asks the
 * backend for a sound itself (`state/soundbook.ts`) and must hold its answer to
 * the same *"the newest press wins"* rule. See `requested`.
 */
export function claimPreview(): number {
  return claim();
}

/** ⛔ **Nothing to hear, and why** — the panel's refusal line, for `previewDevice` and every rendered audition. */
export function previewDeviceRefused(refusal: 'needsSample' | 'noVoice'): void {
  usePreview.setState({ refusal, loaded: null, shape: EMPTY_SHAPE });
}

/**
 * ⛔⛔ **A RENDERED AUDITION, APPLIED TO THE PANEL** — the track's own notes
 * through an instrument, or a saved sound (TASK-382).
 *
 * ⚠ **Drawn as what it is.** A phrase of the track's notes comes back with its
 * clip, and the strip draws it the way it draws a `.mid` — the notes the
 * producer is hearing, the playhead dividing by the music's own length rather
 * than the buffer's (TASK-093's second recorded bug). A sound auditioned on its
 * own note comes back with no notes, and gets a waveform like any instrument.
 *
 * Answers whether the panel now holds it; a newer press answers `true` too —
 * it is handled, by that press.
 */
export async function applyHeard(
  ticket: number,
  label: string,
  answer: Rendered | undefined,
  refused: () => void,
): Promise<boolean> {
  if (!current(ticket)) return true;
  // ⛔ R4-3 (M3's closeout): **an overtaken render is not "nothing to
  // play".** The backend says so (`Overtaken`), and a render that did not
  // finish answers nothing at all — handled either way, and nothing more
  // plays. Only `null`, *this track has nothing to play*, falls back.
  if (answer === undefined || isStale(answer)) return true;
  if (answer === null) {
    refused();
    return false;
  }
  if (answer.shape.notes.length > 0) {
    usePreview.setState({
      loaded: { label, kind: 'midi', music: answer.seconds, clip: answer.shape },
      refusal: null,
      shape: EMPTY_SHAPE,
    });
    return true;
  }
  usePreview.setState({ loaded: { label, kind: 'device' }, refusal: null });
  await readShape(ticket);
  return true;
}

/**
 * ⛔⛔ **MOVING ONTO AN INSTRUMENT PLAYS THE TRACK'S OWN MIDI THROUGH IT** —
 * FR-102, § 8.13.
 *
 * ▶ A producer choosing a bass for a bassline wants to hear THAT bassline on
 * each candidate. So with a MIDI track selected, every gesture that auditions
 * an instrument row — a click, ↑/↓, ←/→, the pointer resting on it — asks for
 * a stretch of the track's own notes from the playhead, rendered through the
 * row's instrument off the project's graph (`preview_on_track`).
 *
 * ⚠ **One function decides, for every gesture** — the rule TASK-091 learnt from
 * *"every `.wav` playing twice per arrow press"*: a second place deciding what
 * a row plays is how two sounds start for one press.
 *
 * ⚠ **A track with nothing to play falls back to the instrument's own note**
 * (`preview_device`, its baked one-shot), as does no MIDI track at all — the
 * audition the browser always had.
 */
export async function hearInstrument(
  row: {
    readonly typeId: string;
    readonly name: string;
    readonly needsSample: boolean;
    readonly domain: string;
  },
  midiTrack: string | null,
): Promise<void> {
  if (midiTrack !== null && row.domain === 'instrument' && !row.needsSample) {
    const ticket = claim();
    const answer = await callBackend<Rendered>('preview_on_track', {
      typeId: row.typeId,
      track: midiTrack,
    });
    // ⚠ Refused means *nothing to play from this track* — not a failure, so
    // the instrument's own note plays instead, under a ticket of its own.
    if (await applyHeard(ticket, row.name, answer, () => undefined)) return;
  }
  await previewDevice(row.typeId, row.name, row.needsSample);
}

/** ⛔ **Sound a file the producer browsed to.** */
export async function previewFile(path: string, label: string): Promise<void> {
  await previewSounded(() => callBackend<Sounded>('preview_file', { path }), label, path);
}

/**
 * ⛔⛔ **AN AUDITION ANOTHER PANEL ASKS THE VOICE FOR, SHOWN BY THE PLAYER** — what `previewFile`
 * does for a browsed file, for any command that answers `Sounded` (Find Similar's A, B and A+B).
 * ⚠ Under the page's ticket like every press (`requested`), so the player's title, waveform and
 * transport belong to the sound heard (488.2, R7-7: an audition that told the player nothing left
 * the last file's — or *nothing*, its Stop disabled — over the sound playing).
 *
 * `path` is the one file it is, where it is one (Grain Layers takes it); none for a pair.
 */
export async function previewSounded(
  ask: () => Promise<Sounded | undefined>,
  label: string,
  path?: string,
): Promise<void> {
  const ticket = claim();
  const sounded = await ask();
  // ⛔ **A newer press has already happened — say nothing.** See `requested`
  // — and the backend's own word for one the page did not number (`isStale`).
  if (!current(ticket) || isStale(sounded)) return;
  if (sounded !== true) {
    usePreview.setState({ refusal: 'unreadable', loaded: null, shape: EMPTY_SHAPE });
    return;
  }
  usePreview.setState({
    loaded: path === undefined ? { label, kind: 'file' } : { label, kind: 'file', path },
    refusal: null,
  });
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
  const answer = await callBackend<Rendered>('preview_midi', { path });
  if (!current(ticket) || isStale(answer)) return;
  if (answer === undefined || answer === null) {
    usePreview.setState({ refusal: 'unreadable', loaded: null, shape: EMPTY_SHAPE });
    return;
  }
  usePreview.setState({
    loaded: { label, kind: 'midi', music: answer.seconds, clip: answer.shape },
    refusal: null,
    // ⛔ **No waveform is fetched for a `.mid`** — TASK-093. It draws as a CLIP,
    // and the waveform of the render is a picture of the piano rather than of
    // the music. ⚠ The strip is cleared so a `.wav` selected before it does not
    // leave its outline under the notes.
    shape: EMPTY_SHAPE,
  });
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
  wakePoll();
}

/** ⛔ **Play from a point on the waveform**, `0…1` across it. */
export async function previewSeek(fraction: number): Promise<void> {
  await callBackend('preview_seek', { fraction });
  wakePoll();
}

/** The same without re-triggering, for a drag along the waveform. */
export async function previewScrub(fraction: number): Promise<void> {
  await callBackend('preview_scrub', { fraction });
  wakePoll();
}

/** Start it again from wherever the playhead is. */
export async function previewPlay(): Promise<void> {
  await callBackend('preview_play', {});
  wakePoll();
}

/**
 * Stop and rewind.
 *
 * ⛔⛔ **A STOP IS THE NEWEST ASK, AND IT CLAIMS THE TICKET** — R5-2, M3's
 * closeout (2026-10-31). ▶ It claimed nothing, so an audition still rendering
 * when the pointer left its row (or ■ was pressed) answered afterwards as the
 * newest: the panel drew it as playing, and a track with nothing to play fell
 * back to the instrument's own note — a sound starting after the producer had
 * moved away. ⚠ Both halves: the page's ticket here, the backend's audition in
 * `preview_stop` (`claim_audition`), so the render is neither drawn nor loaded.
 */
export async function previewStop(): Promise<void> {
  claim();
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
  wakePoll();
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

/**
 * ⛔ **Poll the playhead while the panel is on screen.**
 *
 * ⚠ **Thirty a second, not sixty.** The playhead is a progress fill and a
 * seconds readout, and neither needs frame accuracy — a meter does, which is
 * why `meters.ts` runs faster. Half the traffic for a difference nobody can
 * see.
 */
const POLL_MS = 33;

/**
 * ⛔ TASK-679D: how often a player that is not sounding is asked (ms) — four
 * times a second, so a sound another window started is caught soon enough.
 */
export const IDLE_POLL_MS = 250;

let watchers = 0;
let timer: ReturnType<typeof setTimeout> | null = null;
let lastGeneration = 0;
/**
 * ⛔ TASK-679D: whether the last answer was sounding — the next ask comes at
 * [[POLL_MS]] if so, at [[IDLE_POLL_MS]] if not.
 */
let sounding = false;
/** ⛔ TASK-679D: until when a press holds the fast poll, `performance.now()`. */
let fastUntil = 0;
/** ⚠ How long a press holds the fast poll while its sound loads (ms). */
const PRESS_HOLDS_MS = 1_000;
/**
 * ⚠ **One `preview_state` in flight at a time**, as `meters.ts`'s `reading`. A
 * tick that lands while one is still out is skipped: the next read reports the
 * same position or a later one, and two in flight could answer out of order.
 */
let polling = false;

/** ⛔ TASK-679D: whether the next ask comes fast — a sound playing, or a press just made. */
function fast(): boolean {
  return sounding || performance.now() < fastUntil;
}

/** ⚠ The next ask, fast or slow. */
function next(): void {
  timer = setTimeout(ask, fast() ? POLL_MS : IDLE_POLL_MS);
}

/**
 * ⛔⛔ **THE FAST POLL BACK, NOW** — TASK-679D: a press that sounds, seeks,
 * scrubs or turns a sound, and held [[PRESS_HOLDS_MS]] while it loads. ⚠ Nothing
 * while no panel is polling.
 */
function wakePoll(): void {
  fastUntil = performance.now() + PRESS_HOLDS_MS;
  if (timer === null) return;
  clearTimeout(timer);
  next();
}

function ask(): void {
  next();
  // ⛔ TASK-679D (L6): nothing asked while this window is out of sight — the
  // Explorer is a window of its own by default, and a hidden one lives on.
  if (polling || !isPanelAwake()) return;
  polling = true;
  void (async () => {
    let state: PreviewState | undefined;
    try {
      state = await callBackend<PreviewState>('preview_state', {});
    } finally {
      polling = false;
    }
    if (!state) return;
    // ⛔ TASK-679D: a sound found playing — started in another window — is
    // followed from the next ask, not after the slow one already waiting.
    const was = fast();
    sounding = state.playing;
    if (!was && sounding && timer !== null) {
      clearTimeout(timer);
      next();
    }
    // ⚠ **Only when it changed.** Thirty reads a second of a player that is
    // stopped, or of a readout that has not moved, were thirty store writes
    // and thirty listener sweeps for the same seven fields. ▶ The rule
    // `state/convert.ts` and `state/exporting.ts` follow on their channels.
    if (!shallow(usePreview.getState().state, state)) usePreview.setState({ state });
    // ⛔ **A new sound needs a new waveform**, and the generation is the only
    // way to tell one that just started from the one already drawn — both are
    // at position zero.
    if (state.generation !== lastGeneration) {
      lastGeneration = state.generation;
      await readShape();
    }
  })();
}

/**
 * ⛔⛔ **ASKED FOUR TIMES A SECOND WHILE NOTHING SOUNDS** — TASK-679D (the
 * owner, 2026-11-14: *"fast and nimble"*). ▶ This was a thirty-a-second
 * `setInterval` for as long as the player was on screen — and the Explorer is
 * open by default — sounding or not: thirty `invoke`s a second for a position
 * that was not moving. ⚠ A press brings the fast poll back at once
 * ([[wakePoll]]); a sound another window started is caught within one slow ask.
 */
function start(): void {
  if (timer !== null) return;
  // ⚠ Opening is a look at the player: the first answers come fast.
  fastUntil = performance.now() + PRESS_HOLDS_MS;
  next();
}

function stop(): void {
  if (timer === null) return;
  clearTimeout(timer);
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
