/**
 * ⛔ **What the editor has open, and what it is doing to it** — TASK-055.
 *
 * ⚠ **The notes are NOT here.** They live in the project and arrive as an
 * `EditorView` from the backend; this holds only what a *panel* owns — which
 * clip is open, what is selected, and where the surface is scrolled to. A store
 * that kept its own copy of the notes would be a second opinion about the
 * music, which is the defect § 5 is written against.
 *
 * ⚠ **The scale is not here either.** It is a project setting, so the picker
 * writes through and the view reports it back — FR-021.
 */

import { create } from 'zustand';

import type { EditorEdit } from '../bindings/EditorEdit';
import type { EditorNote } from '../bindings/EditorNote';
import type { EditorPart } from '../bindings/EditorPart';
import type { PlacedNote } from '../bindings/PlacedNote';
import type { EditorView } from '../bindings/EditorView';
import type { GhostSource } from '../bindings/GhostSource';
import type { NoteTransform } from '../bindings/NoteTransform';
import { callBackendResult } from '../lib/backend';
import { FOUR_FOUR, snapTicks as gridTicks, snapTo } from '../lib/bars';
import type { RollToggle } from '../lib/shortcuts';
import type { NoteValueField } from '../bindings/NoteValueField';
import type { EditorCcPoint } from '../bindings/EditorCcPoint';
import { commitSeam } from './commit';
import { addMarker, useArrangement } from './arrangement';
import { refreshAudioEditor } from './audioEditor';

import { duplicateOffset, type EditorCommand } from '../components/editors/gestures';
import { barAt, stepCell, type Signature } from '../components/editors/pianoroll/grid';
import {
  GUTTER_WIDTH,
  MAX_PITCH,
  MAX_ROW_HEIGHT,
  MIN_PITCH,
  MIN_ROW_HEIGHT,
  ROW_HEIGHT,
  rowOf,
  rowsOf,
} from '../components/editors/pianoroll/layout';

/**
 * What the roll can be doing with a pointer.
 *
 * ⛔ TASK-437R adds FL Studio's three the roll lacked, by function: **paint** (a drag lays a
 * note in every snap step it crosses), **mute** (a press mutes or unmutes a note, a drag what
 * it crosses) and **slice** (a drag cuts what it crosses). ⚠ TASK-437E's rule holds for all
 * six: the tool chooses only what a plain left press does — a right press erases everywhere,
 * Ctrl+drag is a box, a left-drag on a note moves it (but under Erase, Mute and Slice, whose
 * whole meaning is the note).
 */
export type RollTool = 'select' | 'draw' | 'paint' | 'erase' | 'mute' | 'slice';

/**
 * ⛔ **The chords a stamp draws, and the transform's Chord menu offers** — B5-5, TASK-437R:
 * semitones above the note clicked. ⚠ One table for both, so a "minor" stamped and a "minor"
 * made of a note are the same chord.
 */
export const CHORD_SHAPES = {
  major: [0, 4, 7],
  minor: [0, 3, 7],
  dim: [0, 3, 6],
  aug: [0, 4, 8],
  sus4: [0, 5, 7],
  seventh: [0, 4, 7, 10],
  minorSeventh: [0, 3, 7, 10],
  octave: [0, 12],
} as const satisfies Record<string, readonly number[]>;

/** One of the chords a stamp draws. */
export type ChordShape = keyof typeof CHORD_SHAPES;

/** ⛔ The colours a note may be — sixteen, the note's MIDI channel (TASK-437R). */
export const NOTE_COLOURS = 16;

/**
 * ⛔ **One note on the roll's clipboard** — TASK-437R. Every number a note carries, its start
 * counted from the start of the bar the earliest copied note sat in, so a phrase that began on
 * the second beat is pasted on the second beat.
 */
export type ClipboardNote = Omit<EditorNote, 'id' | 'colour' | 'group'> & {
  readonly colour: number;
};

/**
 * How far a note is snapped, as a fraction of a bar.
 *
 * ⛔ TASK-437T adds FL Studio's finer snaps, by function: a thirty-second and the sixth of a step
 * (the shared table's, `lib/bars.ts` — TASK-437S added them there, for both surfaces), the sixth
 * of a beat (a sixteenth triplet, the roll's alone), and two magnets — *events* (the other notes'
 * edges) and *markers* (the song's) — which pull within [[MAGNET_PX]] and leave the rest to the
 * zoom's own grid.
 */
export type RollSnap =
  | 'bar'
  | 'half'
  | 'quarter'
  | 'eighth'
  | 'sixteenth'
  | 'triplet'
  | 'thirtysecond'
  | 'sixthBeat'
  | 'sixthStep'
  | 'events'
  | 'markers'
  | 'off';

interface EditorState {
  /** What is open, or `undefined` when nothing is. */
  readonly view: EditorView | undefined;
  /** Which notes are selected, by id. */
  readonly selection: readonly string[];
  /** ⛔ A refusal, in the producer's words. ⚠ Cleared by the next success. */
  readonly problem: string | undefined;
  /** How tall one pitch row is. */
  readonly rowHeight: number;
  /** How far down the roll is scrolled, in pixels. */
  readonly scrollY: number;
  /** The leftmost tick drawn. */
  readonly scrollTicks: number;
  /** How wide one tick is. */
  readonly pixelsPerTick: number;
  /** ⛔ Are notes folded to the scale? FR-021's *scale folding*. */
  readonly folded: boolean;
  /** What a pointer does. */
  readonly tool: RollTool;
  /** What a gesture snaps to. */
  readonly snap: RollSnap;
  /** ⛔ Is the velocity lane showing? FR-021. */
  readonly velocityLane: boolean;
  /** ⛔ Is the chance lane showing? — B5-2. ⚠ Off by default: a producer who
   * has never set a chance has a lane of identical full bars, which is a strip
   * of screen spent saying nothing. */
  readonly chanceLane: boolean;
  /** ⛔ Is the velocity-deviation lane showing? — B5-3. ⚠ Off for the reason
   * above. */
  readonly deviationLane: boolean;
  /**
   * ⛔⛔ **WHAT IS DRAWN BEHIND THE NOTES** — B5-1.
   *
   * ⚠ **A selection, so it lives here and is never committed** — the same rule
   * the Pattern Rack's open pattern follows. ▶ It is sent with every read of
   * the view rather than kept as a second list of notes beside it, because a
   * panel holding its own copy of somebody else's clip is a second opinion
   * about the music that would go stale the moment they edited it.
   */
  readonly ghostOf: GhostSource;
  /**
   * ⛔ Which controller lanes a producer has opened by hand.
   *
   * ⚠ A lane the pattern already HAS is shown whether or not it is here —
   * see `shownCcLanes`. This is only the ones opened to draw something new.
   */
  readonly openCcLanes: readonly number[];
  /** ⛔ TASK-437R: the colour new notes are drawn in, 0–15 (0 the first). */
  readonly colour: number;
  /** ⛔ TASK-437R: the chord a click draws, or `null` for one note. */
  readonly stamp: ChordShape | null;
  /** ⛔ TASK-437R: the pan lane under the notes. ⚠ Off by default, like chance's. */
  readonly panLane: boolean;
  /** ⛔ TASK-437R: the fine-pitch lane under the notes. ⚠ Off by default. */
  readonly fineLane: boolean;
  /**
   * ⛔ TASK-437R: **the roll's clipboard** — a panel's, never committed, kept across the clips
   * opened so a phrase copied in one pattern is pasted in another.
   */
  readonly clipboard: readonly ClipboardNote[];
  /** ⛔ TASK-437T: the release-velocity lane. ⚠ Off by default, like chance's. */
  readonly releaseLane: boolean;
  /** ⛔ TASK-437T: the Mod X lane. ⚠ Off by default. */
  readonly modXLane: boolean;
  /** ⛔ TASK-437T: the Mod Y lane. ⚠ Off by default. */
  readonly modYLane: boolean;
  /**
   * ⛔ TASK-437T: **the time selection in the roll's ruler**, in source ticks, or `null` —
   * what insert space, delete space and trim act over (and an LFO is written across). ⚠ A
   * panel's, never committed; cleared when another clip opens.
   */
  readonly timeSelection: TimeSelection | null;
  /** ⛔ TASK-437T: is the note properties dialog open? */
  readonly propertiesOpen: boolean;
  /** ⛔ TASK-437T: the CC lanes' LFO — its shape, its rate (in beats) and its depth (%). */
  readonly lfo: LfoShape;
}

/** ⛔ TASK-437T: a span of the open source, `from` before `to`, in ticks. */
export interface TimeSelection {
  readonly from: number;
  readonly to: number;
}

/** ⛔ TASK-437T: the waves a CC lane's LFO draws. */
export const LFO_WAVES = ['sine', 'triangle', 'square', 'saw'] as const;
export type LfoWave = (typeof LFO_WAVES)[number];

/** ⛔ TASK-437T: an LFO for a CC lane — its wave, its rate in beats, its depth in percent. */
export interface LfoShape {
  readonly wave: LfoWave;
  readonly beats: number;
  readonly depth: number;
}

/** ⚠ Middle C in view, at a zoom where a bar is about 200 px. */
const OPENING = {
  rowHeight: ROW_HEIGHT,
  scrollTicks: 0,
  pixelsPerTick: 0.05,
  folded: false,
  tool: 'select' as RollTool,
  snap: 'sixteenth' as RollSnap,
  velocityLane: true,
  chanceLane: false,
  deviationLane: false,
  openCcLanes: [] as readonly number[],
  // ⚠ **Off when a clip opens.** A roll that opened full of somebody else's
  // grey notes would be one a producer turns the feature off in, once.
  ghostOf: { of: 'none' } as GhostSource,
  // ⛔ TASK-437T: a time selection names ticks of the clip it was drawn in.
  timeSelection: null as TimeSelection | null,
  propertiesOpen: false,
};

/**
 * ⛔ TASK-437R: what a producer chose that outlives the clip they chose it in — the colour,
 * the stamp, the two lanes and the clipboard. ⚠ Not in [[OPENING]], so opening the next clip
 * keeps them, as it keeps the tool a producer had in hand.
 */
const KEPT = {
  colour: 0,
  stamp: null as ChordShape | null,
  panLane: false,
  fineLane: false,
  clipboard: [] as readonly ClipboardNote[],
  releaseLane: false,
  modXLane: false,
  modYLane: false,
  lfo: { wave: 'sine', beats: 1, depth: 100 } as LfoShape,
};

export const useEditor = create<EditorState>(() => ({
  view: undefined,
  selection: [],
  problem: undefined,
  scrollY: 0,
  ...OPENING,
  ...KEPT,
}));

/**
 * ⛔ **Opens a clip in the editor.**
 *
 * ⚠ A refusal is kept and shown rather than swallowed: *"that clip holds audio,
 * not notes"* tells a producer which editor they wanted, and TASK-055A is the
 * one that will open it.
 */
export async function openClip(clip: string): Promise<boolean> {
  return open({ clip });
}

/**
 * ⛔⛔ **OPENS A PATTERN RACK ROW'S PART** — TASK-387B: its notes, on the row's
 * track, with no clip because nothing is placed yet. The same roll and the same
 * grid, the same store — see `editor::part_view`.
 */
export async function openPart(source: string, track: string): Promise<boolean> {
  return open({ part: { source, track } });
}

/** ⛔ **What the backend is asked to open** — a clip, or a part. */
type Opening = { readonly clip: string } | { readonly part: EditorPart };

/** ⛔ **What is open, asked again** — see [[Opening]]. */
function openingOf(view: EditorView): Opening {
  return view.clip === null
    ? { part: { source: view.sourceId, track: view.track } }
    : { clip: view.clip };
}

/**
 * ⛔ **Whether two views are of the same open notes** — the same clip, or (a part
 * having no clip) the same part on the same track. ⚠ Two parts both have
 * `clip: null`, so comparing clips alone would call every part the same.
 */
export function sameOpen(a: EditorView | undefined, b: EditorView): boolean {
  if (a === undefined || a.clip !== b.clip) return false;
  return a.clip !== null || (a.sourceId === b.sourceId && a.track === b.track);
}

/** ⛔ The one door both opens go through. */
async function open(opening: Opening): Promise<boolean> {
  // ⚠ **`OPENING` resets the ghost choice**, so the read that opens a clip is
  // the one read that always asks for none — sending the store's current value
  // here would draw the previous clip's ghosts for one frame.
  //
  // ⛔ CRS6: opening is a read too, and it outranks any refresh still in flight
  // for whatever was open before. See [[newestRead]].
  newestRead += 1;
  const { value, error } = await callBackendResult<EditorView>('editor_view', {
    ...opening,
    ghostOf: OPENING.ghostOf,
  });
  if (error !== undefined) {
    useEditor.setState({ problem: error });
    return false;
  }
  if (value === undefined) return false;
  // ⚠ R3-4: a clip opened afresh is followed afresh — the last one's hold named its view.
  rollFollowHeld = false;
  useEditor.setState({
    view: value,
    selection: [],
    problem: undefined,
    // ⚠ **Scrolled to where the music is**, not to pitch 127. A roll that opens
    // on eleven empty octaves is one a producer has to hunt through before they
    // can see the part they just double-clicked.
    scrollY: openingScrollY(value),
    ...OPENING,
  });
  return true;
}

/** Closes it. ⚠ The selection goes too — it names notes nothing is showing. */
export function closeEditor(): void {
  useEditor.setState({ view: undefined, selection: [], problem: undefined });
}

/**
 * Where the roll should be scrolled when a clip opens.
 *
 * ⚠ Centred on the notes that are actually there, and on middle C for an empty
 * pattern — which is where a producer starts drawing.
 */
function openingScrollY(view: EditorView): number {
  const rows = rowsOf(view.scale, OPENING.folded);
  const pitches = view.notes.map((note) => note.pitch);
  const middle =
    pitches.length === 0 ? 60 : Math.round((Math.min(...pitches) + Math.max(...pitches)) / 2);
  const row = rows.indexOf(middle);
  if (row === -1) return 0;
  // ⚠ Half a screen above it, so the note is centred rather than at the top.
  return Math.max(0, row * OPENING.rowHeight - 200);
}

/**
 * ⛔ **Which read of the view is the newest** — CRS6.
 *
 * ▶ `refreshEditor` used to apply whatever came back, unconditionally. A read
 * issued for clip A that answered after the producer had opened clip B put A's
 * notes back on screen under B's toolbar — and the next gesture then named A's
 * notes against B's source. Two reads of the SAME clip can cross as well (two
 * edits in quick succession), and the older answer landing last undoes the
 * newer one on screen. ⚠ Bumped by `openClip` too, so a refresh still in flight
 * when a different clip opens can never land over it.
 */
let newestRead = 0;

/** Reloads what is open, after something else changed the project. */
export async function refreshEditor(): Promise<void> {
  const { view: open, ghostOf } = useEditor.getState();
  if (open === undefined) return;
  newestRead += 1;
  const ticket = newestRead;
  const { value } = await callBackendResult<EditorView>('editor_view', {
    ...openingOf(open),
    ghostOf,
  });
  // ⛔ CRS6: only the newest read, and only while the clip it asked about is
  // still the one open. See [[newestRead]]. ⚠ TASK-387B: or the part.
  if (ticket !== newestRead || !sameOpen(useEditor.getState().view, open)) return;
  if (value !== undefined) {
    // ⚠ **The selection is pruned, not kept.** A note somebody else deleted
    // would otherwise stay selected, and the next gesture would name a note the
    // model does not have.
    const alive = new Set(value.notes.map((note) => note.id));
    useEditor.setState((state) => ({
      view: value,
      selection: state.selection.filter((id) => alive.has(id)),
    }));
  }
}

/**
 * ⛔⛔ **RE-READS WHICHEVER EDITOR IS OPEN** — CRA1.
 *
 * ▶ The piano roll re-read its view after ITS OWN edits and after nothing else,
 * and the audio editor the same. An undo, a redo, a peer's operation, or an
 * edit routed through the arrangement (a trim, a fade, a clip gain) changed the
 * project and left the open editor drawing the project as it was — and the
 * audio editor's next trim was then computed from that stale view and
 * overwrote the one before it.
 *
 * ⚠ **Every path that changes the project without going through an editor's
 * own door must call this** — `projectChanged` in `state/arrangement.ts` is the
 * one place all of them pass through, by way of `seam.ts`'s `projectMovedUnder`
 * (which `absorb` calls itself for a peer's answer). Both halves are no-ops when
 * nothing is open, so calling it on every seam answer costs one read per OPEN
 * editor and nothing otherwise.
 */
export async function refreshOpenEditors(): Promise<void> {
  await Promise.all([refreshEditor(), refreshAudioEditor()]);
}

/**
 * ⛔ **Every edit the roll makes, through one door.**
 *
 * ⚠ It answers with a `SeamState`, so a note drawn lights Undo and marks the
 * project unsaved in one round trip — and then the view is re-read, because the
 * notes it drew now have ids only the model knows.
 *
 * ⛔ **And the arrangement draws the new notes without being asked** —
 * TASK-368A. ▶ The pattern's outline was cached until a project was replaced,
 * so the clip went on showing the notes from before the edit. The answer's clip
 * revision moved, and `absorb` fetches the window and asks for the outline again.
 */
export async function edit(change: EditorEdit): Promise<boolean> {
  const landed = await commitSeam('editor_edit', { edit: change }, refuseEditor);
  if (!landed) return false;
  await refreshEditor();
  return true;
}

/**
 * ⚠ **Where every roll gesture shows a refusal — one function, not an arrow per
 * call**, because `commitSeam` keeps its ordering per `refuse`: an arrow made
 * fresh for each edit was a new key every time, so an older reply could clear a
 * newer refusal.
 */
function refuseEditor(problem: string | undefined): void {
  useEditor.setState({ problem });
}

/**
 * ⛔ **How hard a quantize pulls, and how far a humanize wanders.**
 *
 * ⚠ **Not a dialog.** Every value here is one a producer would have to type
 * into a box that then has to be dismissed — and FR-021 asks for the transform
 * to be one gesture. These are the defaults a producer would pick, and the two
 * transforms that genuinely need an argument are in the toolbar with a control.
 *
 * ⚠ `strength: 1.0` because a keyboard quantize means *put it on the grid*;
 * the partial pull is what the toolbar's own control is for.
 */
const FEEL = {
  quantizeStrength: 1.0,
  quantizeSwing: 0.0,
  /** ⚠ A thirty-second of a beat at 960 PPQ — audible, never sloppy. */
  humanizeTiming: 30,
  humanizeVelocity: 12,
};

/**
 * ⛔ **Runs one note transform** — TASK-056, FR-021.
 *
 * ⚠ An empty selection means the whole pattern, decided at the seam so the
 * roll and any other caller cannot disagree about it.
 */
export async function runTransform(
  kind: 'quantize' | 'humanize' | 'legato' | 'reverse' | 'toScale' | 'invert' | 'stretch',
  argument?: number,
): Promise<boolean> {
  const state = useEditor.getState();
  const view = state.view;
  if (view === undefined) return false;

  const transform: NoteTransform | undefined = (() => {
    switch (kind) {
      case 'quantize':
        return {
          do: 'quantize' as const,
          // ⚠ A beat with the snap off, which draws no step of its own.
          ...quantizeGrid(view.ppq),
          strength: FEEL.quantizeStrength,
          swing: FEEL.quantizeSwing,
        };
      case 'humanize':
        return {
          do: 'humanize' as const,
          timing: FEEL.humanizeTiming,
          velocity: FEEL.humanizeVelocity,
          // ⛔ **The seed is drawn HERE and sent.** The transform itself is
          // pure and reproducible; what makes two presses differ is two seeds,
          // and sending it means the operation in the log says which one.
          seed: Math.floor(Math.random() * 0xffff_ffff),
        };
      case 'legato':
        return { do: 'legato' as const };
      case 'reverse':
        return { do: 'reverse' as const };
      case 'toScale':
        return { do: 'toScale' as const };
      case 'invert':
        // ⛔⛔ **`null`, NOT A PITCH THIS PANEL WORKED OUT.**
        //
        // ▶ This used to send the lowest note of the OPEN clip — and B5-8 then
        // folded every other selected pattern about that same pitch, flattening
        // whole patterns onto 127. ⚠ `null` means *the lowest note of whichever
        // pattern is being transformed*, resolved per pattern at the seam. See
        // `NoteTransform::Invert`.
        return { do: 'invert' as const, axis: argument ?? null };
      case 'stretch':
        return { do: 'stretch' as const, factor: argument ?? 2 };
      default:
        return undefined;
    }
  })();
  if (transform === undefined) return false;

  // ⛔ **ONE path to the seam for every transform.** ▶ This used to repeat
  // `runNoteTool`'s body, which is exactly the drift its own comment warns
  // about: a producer must never find that quantize reaches every selected clip
  // and reverse does not.
  return runNoteTool(transform);
}

/**
 * ⛔⛔ **WHICH CLIPS A TRANSFORM SHOULD REACH** — B5-8.
 *
 * ▶ Owner, 2026-09-16: Ableton edits several clips at once. ⚠ The *reading* half
 * of that is B5-1's ghost notes; this is the editing half.
 *
 * ⛔⛔ **CLIP IDS, STRAIGHT FROM THE SELECTION — NOT SOURCE IDS.**
 *
 * ▶ This used to map the selection through `useArrangement.clips` to get
 * `sourceId`s. That list holds only the clips inside the **visible tick
 * window**, and `reloadClips` never prunes the selection — so a producer who
 * selected eight clips and scrolled away got a transform that reached however
 * many happened to still be on screen, with the toolbar's count agreeing with
 * the wrong answer. ⚠ A selection is not windowed; the clip list is. The model
 * holds the whole project, so it is the only place that can resolve one without
 * being wrong.
 *
 * ⛔ **A NOTE SELECTION MEANS THE OPEN CLIP, AND WINS.** ▶ `transformMany` has
 * no per-clip note list, so taking it while notes are selected silently
 * transformed **every** note of every chosen pattern. Two gestures one key apart
 * — `Delete` and `Ctrl+U` — then disagreed about what "selected" meant.
 */
function chosenClips(): string[] {
  const { selection } = useArrangement.getState();
  // ⛔ **The "more than one" rule lives HERE and nowhere else.** ▶ There were
  // three different thresholds at one point — `< 2` here, `> 0` at the caller
  // and `> 1` on the readout — and the gap between them let a transform land on
  // a clip that was not even open.
  return selection.length < 2 ? [] : [...selection];
}

/**
 * ⛔ **How many of the selected clips a transform would reach** — for the
 * toolbar's readout.
 *
 * ⚠ **An approximation, and it says so.** It can only count the clips the page
 * can see, which is the visible window; the MODEL decides what is actually
 * transformed. ▶ The readout is there to stop a press being a surprise, and
 * "two or more" is the part that matters.
 */
export function selectedMidiClips<T extends { readonly id: string; readonly content: string }>(
  clips: readonly T[],
  selection: readonly string[],
): T[] {
  if (selection.length < 2) return [];
  // ⚠ A `Set`, not `Array.includes`: `Ctrl`+`A` selects the whole window.
  const chosen = new Set(selection);
  return clips.filter((clip) => chosen.has(clip.id) && clip.content === 'midi');
}

/**
 * ⛔⛔ **THE SIX NOTE TOOLS** — B5-4, B5-5 and B5-6.
 *
 * ▶ Owner, 2026-09-16: *"ensure that it has any and all other features that
 * Ableton/FL Studio has for their piano rolls"*. FL has arpeggiate, strum, flam
 * and chop as piano-roll TOOLS; this product had the first two as devices only,
 * which is a different thing — a device changes what passes through it and
 * leaves the written notes alone, so a producer cannot then edit the result.
 *
 * ⛔ **Separate from [[runTransform]] because each takes an ARGUMENT.** ▶ The
 * seven older transforms are one press: quantize, legato, reverse. These six are
 * *arpeggiate by a sixteenth*, *chop into eighths*, *a minor triad* — and a
 * shortcut that guessed the argument would be one that did the wrong thing
 * quickly, which is the reason `stretch` and `invert` are already in the toolbar
 * rather than on a key.
 *
 * ⚠ **The step sizes arrive in TICKS from the caller**, computed from the
 * clip's own PPQ — never a constant here. A tool that assumed 960 would be
 * silently wrong in a project at any other resolution.
 */
export async function runNoteTool(tool: NoteTransform): Promise<boolean> {
  const state = useEditor.getState();
  const view = state.view;
  if (view === undefined) return false;
  // ⛔⛔ **B5-8, AND THE NOTE SELECTION COMES FIRST.**
  //
  // ⚠ `transformMany` carries no per-clip note list, so a producer with three
  // notes selected must not take that path — it would transform every note of
  // every chosen pattern while `Delete` one key away still honoured the three.
  // ▶ Notes selected means *"this clip, these notes"*; nothing selected in the
  // roll and several clips selected in the arrangement means *"all of those"*.
  const many = state.selection.length === 0 ? chosenClips() : [];
  if (many.length > 0) return edit({ do: 'transformMany', clips: many, transform: tool });
  // ⚠ **An empty selection means the whole pattern**, decided at the seam so
  // this and every other caller cannot disagree about it.
  return edit({
    do: 'transform',
    source: view.sourceId,
    notes: [...state.selection],
    transform: tool,
  });
}

/**
 * ⛔ **What an editor key does to the piano roll** — TASK-055, FR-021.
 *
 * ⛔ **The same commands the arrangement answers**, decided by the same
 * `lib/shortcuts` table and the same `gestures/commands` mapping. The roll is
 * the second consumer of TASK-054's layer, which is what makes it a layer
 * rather than a file the arrangement happens to import.
 *
 * ⚠ **This is the phase's demoable outcome** — *write a part in the piano roll
 * using only the keyboard.* Every branch is one operation and one undo press.
 */
export function runRollCommand(command: EditorCommand): boolean {
  const state = useEditor.getState();
  const view = state.view;
  if (view === undefined) return false;

  // ⚠ A `Set`, not `Array.includes`: `Ctrl`+`A` selects every note in the clip.
  const selected = new Set(state.selection);
  const chosen = view.notes.filter((note) => selected.has(note.id));

  switch (command.kind) {
    case 'selectAll':
      selectNotes(view.notes.map((note) => note.id));
      return true;

    case 'clearSelection':
      selectNotes([]);
      return true;

    case 'delete': {
      if (chosen.length === 0) return true;
      const notes = chosen.map((note) => note.id);
      selectNotes([]);
      void editNotes((source) => ({ do: 'removeNotes', source, notes }));
      return true;
    }

    case 'duplicateAfter':
    case 'duplicateInPlace': {
      if (chosen.length === 0) return true;
      const offset = duplicateOffset(
        command.kind,
        chosen.map((note) => ({ start: note.startTick, length: note.lengthTicks })),
      );
      // ⛔⛔ **THE COPY HAPPENS IN RUST, AND THAT IS NOT TIDINESS.**
      //
      // ▶ This used to be `addNotes` with a `NewNote` built here out of four
      // fields. The moment B5-2's `chance` and B5-3's `velocityDeviation`
      // existed, every duplicated note silently lost both — and nothing would
      // have failed, because a four-field copy of a seven-field note compiles.
      // ⚠ `duplicateNotes` names the notes and lets the model copy them with
      // `..note.clone()`, so a field added to `Note` is carried by
      // construction. Same lesson as `AudioSource::shared`, from the other end.
      void editNotes((source) => ({
        do: 'duplicateNotes',
        source,
        notes: chosen.map((note) => note.id),
        offsetTicks: offset,
      }));
      return true;
    }

    case 'transform':
      // ⚠ `chosen` may be empty, and that is not a refusal: an empty
      // selection means the whole pattern — see the seam.
      void runTransform(command.transform);
      return true;

    case 'nudge': {
      if (chosen.length === 0) return true;

      if (command.steps !== 0) {
        // ⚠ **By the SNAP**, FR-021's *nudge by snap* — and never before the
        // start of the source, which the model refuses. ⛔ VC-4 (488.2): the bar
        // snap's step is the drawn bars from the earliest chosen note's — a
        // waltz's bar in 3/4 — never 4/4's.
        const step =
          state.snap === 'bar'
            ? barsFrom(noteSpan(chosen).first, command.steps)
            : command.steps * Math.max(1, snapTicks() || 1);
        void editNotes((source) => ({
          do: 'moveNotes',
          source,
          moves: chosen.map((note) => ({
            note: note.id,
            startTick: Math.max(0, note.startTick + step),
          })),
        }));
      }

      if (command.lanes !== 0) {
        const rows = rowsOf(view.scale, state.folded);
        void editNotes((source) => ({
          do: 'transposeNotes',
          source,
          pitches: chosen.map((note) => ({
            note: note.id,
            pitch: transposed(note.pitch, command.lanes, command.leap, rows),
          })),
        }));
      }
      return true;
    }

    default:
      return false;
  }
}

/**
 * ⛔ **Where a pitch lands after an arrow press.**
 *
 * ⛔ **A row, not a semitone.** In a roll folded to a scale, one press of the
 * arrow moves to the next pitch that BELONGS — moving a semitone there would
 * land on a row the roll is not drawing, and the note would vanish.
 *
 * ⚠ An octave is *however many rows an octave is worth in this scale* — twelve
 * unfolded, seven in a major scale, five in a pentatonic. FR-021 says *octave*,
 * and an octave in a folded roll is still an octave.
 */
function transposed(pitch: number, lanes: number, leap: boolean, rows: readonly number[]): number {
  const at = rows.indexOf(pitch);
  // ⚠ A note the roll is not drawing is left exactly where it is: it is out
  // of key in a folded roll, and moving something invisible is worse than
  // moving nothing.
  if (at === -1) return pitch;

  // ⚠ How many rows an octave spans HERE. The scale repeats every twelve
  // semitones, so it is the row count divided by the octaves those rows cover.
  const perOctave = leap
    ? Math.max(1, Math.round(rows.length / ((MAX_PITCH - MIN_PITCH + 1) / 12)))
    : 1;
  const landed = at + lanes * perOctave;
  // ⚠ Clamped at both ends rather than wrapping: a note nudged off the top
  // of the keyboard reappearing at the bottom is a transpose nobody asked for.
  return rows[Math.min(Math.max(0, landed), rows.length - 1)] ?? pitch;
}

/**
 * ⛔ **Erases a controller lane** — FR-021.
 *
 * ⚠ Removing the lane, not leaving an empty one: an empty lane is a lane a
 * producer can see and cannot use, and the seam reads an empty point list as a
 * removal for exactly that reason.
 */
export async function removeCcLane(controller: number): Promise<boolean> {
  return editNotes((source) => ({ do: 'setCcLane', source, controller, points: [] }));
}

/**
 * ⛔ **Which controller lanes are showing.**
 *
 * ⚠ A lane the pattern already has is always shown — a curve a producer
 * cannot see is a curve they cannot find out is there. The rest are opened by
 * hand from the picker.
 *
 * ⚠ **Pure, taking both lists rather than reading the store.** A hook that
 * memoised a store read would list dependencies it does not actually use, which
 * is a lie the linter is right to refuse — and this way it is testable.
 */
export function shownCcLanes(
  held: readonly { readonly controller: number }[] | undefined,
  opened: readonly number[],
): number[] {
  const merged = (held ?? []).map((lane) => lane.controller);
  for (const controller of opened) {
    if (!merged.includes(controller)) merged.push(controller);
  }
  return merged.sort((a, b) => a - b);
}

/** Opens a controller lane in the editor, whether or not it has points yet. */
export function openCcLane(controller: number): void {
  useEditor.setState((state) =>
    state.openCcLanes.includes(controller)
      ? state
      : { openCcLanes: [...state.openCcLanes, controller] },
  );
}

/** Replaces the selection. */
export function selectNotes(ids: readonly string[]): void {
  useEditor.setState({ selection: [...ids] });
}

/** Dismisses a refusal. */
export function dismissEditorProblem(): void {
  useEditor.setState({ problem: undefined });
}

/**
 * How many ticks the current snap is worth. ⚠ Zero when snapping is off.
 *
 * ⚠ **Against 4/4, through the arrangement's own grid rule.** The roll edits a
 * SOURCE, which has no metre of its own — a pattern is a length in ticks, and
 * the bar it is drawn against comes from wherever it is placed. Four quarters is
 * the honest default.
 */
export function snapTicks(): number {
  const state = useEditor.getState();
  const ppq = state.view?.ppq ?? 960;
  switch (state.snap) {
    // ⛔ TASK-437T: a sixteenth triplet — the roll's alone.
    case 'sixthBeat':
      return Math.max(1, Math.round(ppq / 6));
    // ⛔ TASK-437T: a magnet's grid, where nothing pulls, is the zoom's own.
    case 'events':
    case 'markers':
      return gridTicks('adaptive', FOUR_FOUR, ppq, state.pixelsPerTick);
    default:
      // ⚠ Zoom is only read by `adaptive`, which the roll does not offer.
      return gridTicks(state.snap, FOUR_FOUR, ppq, 0);
  }
}

/**
 * ⛔ **The step a note is drawn, painted and rotated by** — the snap's, or a sixteenth with the
 * snap off (a note of no length is no note). ⚠ One rule for the roll's press and its menus.
 *
 * ⛔ R3-8 (488.2): with `at`, the bar snap's step is the bar the grid draws THERE — a waltz's
 * bar is three beats, not 4/4's four.
 */
export function snapStep(at?: number): number {
  const state = useEditor.getState();
  if (state.snap === 'bar' && at !== undefined) {
    const bar = barAround(at);
    return Math.max(1, Math.round(bar.to - bar.from));
  }
  const ppq = state.view?.ppq ?? 960;
  return Math.max(1, snapTicks() || Math.round(ppq / 4));
}

/**
 * ⛔⛔ R3-8 (488.2): **THE GRID THE ROLL DRAWS, AS ITS SNAP READS IT** — the song's metre map and
 * where the open source's tick 0 sits on the song (0 for a rack part), exactly as the roll's
 * frame hands them to `gridOf`. ▶ TASK-437F made the grid the song's and left the snap counting
 * 4/4 steps from the source's tick 0, so in a 3/4 song, or in a clip placed off the step, a
 * note drawn, painted, pasted or rotated landed between the lines drawn for it.
 */
function drawnGrid(state: EditorState): {
  offset: number;
  ppq: number;
  signatures: readonly Signature[];
} {
  const view = state.view;
  return {
    offset: view === undefined ? 0 : (songOffset(view) ?? 0),
    ppq: view?.ppq ?? 960,
    signatures: useArrangement.getState().view?.timeSigMap ?? [],
  };
}

/**
 * ⛔ R3-8: **the cell of the drawn grid a source tick is in** — between two of its lines (the
 * snap's steps counted from each bar's start, the bar snap's whole bars, sixteenths with the
 * snap off), in source ticks: what a note snaps to an edge of, and a paint stroke fills.
 */
export function snapCell(tick: number): { from: number; to: number } {
  const state = useEditor.getState();
  const { offset, ppq, signatures } = drawnGrid(state);
  const cell = stepCell(tick + offset, state.snap === 'bar' ? 0 : snapStep(), ppq, signatures);
  return { from: cell.from - offset, to: cell.to - offset };
}

/**
 * ⛔ R3-8: **the step the roll's grid draws between its bar lines** — the snap's; none for the
 * bar snap, whose lines ARE the bars (a 4/4 bar's step inside a 5/4 bar would be a line the
 * snap never lands on), and none with the snap off.
 */
export function gridStep(): number {
  return useEditor.getState().snap === 'bar' ? 0 : snapTicks();
}

/**
 * ⛔⛔ C10 (488.2): **THE GRID A QUANTIZE LANDS ON — THE ONE THE ROLL DRAWS.** The snap's step,
 * counted (by the model) from each bar's start; 0 under the bar snap, the bars alone, each the
 * metre's where the note is; `offStep` with the snap off. And the song tick the open source's 0
 * sits at, as the frame draws it (0 for a rack part). ▶ The step alone was counted from the
 * pattern's own tick 0, so in a clip placed off the step, under the bar snap or in a 3/4 song a
 * quantize landed notes between the lines drawn for it.
 */
export function quantizeGrid(offStep: number): { grid: number; offset: number } {
  const state = useEditor.getState();
  return {
    grid: state.snap === 'bar' ? 0 : Math.max(1, snapTicks() || offStep),
    offset: drawnGrid(state).offset,
  };
}

/** ⛔ R3-8: the bar of the drawn grid a source tick is in, in source ticks. */
function barAround(tick: number): { from: number; to: number } {
  const { offset, ppq, signatures } = drawnGrid(useEditor.getState());
  const bar = barAt(tick + offset, ppq, signatures);
  return { from: bar.from - offset, to: bar.to - offset };
}

/** ⛔ TASK-437T: how near, on screen, an edge or a marker pulls — the arrangement's magnet. */
const MAGNET_PX = 16;

/**
 * ⛔ TASK-437T: what a magnet snap pulls to, in source ticks — note edges, or the markers.
 * ⚠ R3-7: `exclude`'s notes left out — what is being dragged is never its own magnet.
 */
function magnets(state: EditorState, exclude: ReadonlySet<string> = new Set()): number[] {
  const view = state.view;
  if (view === undefined) return [];
  if (state.snap === 'markers') {
    const offset = songOffset(view);
    if (offset === null) return [];
    return (useArrangement.getState().view?.markers ?? []).map((marker) => marker.tick - offset);
  }
  return [
    0,
    ...view.notes
      .filter((note) => !exclude.has(note.id))
      .flatMap((note) => [note.startTick, note.startTick + note.lengthTicks]),
  ];
}

/** Whether the snap is one of the two magnets. */
function magnetic(state: EditorState): boolean {
  return state.snap === 'events' || state.snap === 'markers';
}

/** ⛔ The magnet nearest `tick` within [[MAGNET_PX]] of it, or `undefined`. */
function nearestMagnet(
  state: EditorState,
  tick: number,
  exclude?: ReadonlySet<string>,
): number | undefined {
  const reach = MAGNET_PX / Math.max(state.pixelsPerTick, 1e-9);
  let best: number | undefined;
  for (const at of magnets(state, exclude)) {
    const distance = Math.abs(at - tick);
    if (distance <= reach && (best === undefined || distance < Math.abs(best - tick))) best = at;
  }
  return best;
}

/**
 * A tick, snapped — ⛔ TASK-437T: or pulled to the nearest edge or marker by a magnet snap.
 * ⛔ R3-8 (488.2): to the nearer of the two lines the grid draws around it ([[snapCell]]),
 * never a 4/4 step counted from the source's start.
 */
export function snapTick(tick: number): number {
  const state = useEditor.getState();
  if (magnetic(state)) {
    const best = nearestMagnet(state, tick);
    if (best !== undefined) return Math.max(0, best);
  }
  return gridSnap(tick);
}

/**
 * ⛔⛔ VC-1 (488.2): **A TICK ON THE NEARER OF THE TWO LINES THE GRID DRAWS AROUND IT**
 * ([[snapCell]]) — [[snapTick]] with no magnet: what a dragged note's start (or dragged edge)
 * lands on when no magnet is in reach. ⚠ Off: the tick itself.
 */
export function gridSnap(tick: number): number {
  if (snapTicks() <= 0) return snapTo(tick, 0);
  const cell = snapCell(tick);
  return Math.max(0, Math.round(tick - cell.from < cell.to - tick ? cell.from : cell.to));
}

/**
 * ⛔ VC-4 (488.2): **how far `bars` of the drawn grid's bars reach** from the line of the bar
 * `tick` is in — on for a positive count, back for a negative one: a waltz's bar is three beats,
 * and a bar across a change of metre is the metre's there.
 */
function barsFrom(tick: number, bars: number): number {
  const home = barAround(tick).from;
  let line = home;
  for (let step = 0; step < Math.abs(bars); step += 1) {
    line = bars > 0 ? barAround(line).to : barAround(line - 1).from;
  }
  return line - home;
}

/**
 * ⛔ VC-4 (488.2): **the step a note tool takes at the notes it reaches** — the chosen, or every
 * note — [[snapStep]] at the earliest of them, so the bar snap's step is the bar the grid
 * draws there (One step in a waltz is a waltz's bar, not 4/4's).
 */
export function chosenStep(): number {
  const notes = chosenNotes(true);
  return snapStep(notes.length === 0 ? undefined : noteSpan(notes).first);
}

/**
 * ⛔⛔ VC-5 (488.2): **how long a note drawn from `start` is** — the snap's step there; but a
 * step whose line lies BEFORE the source's start (a clip placed mid-bar, or mid-step) is cut
 * where that step ends, so the note ends on the line the grid draws, as a paint stroke's cell
 * does. ▶ The whole bar from the source's start crossed the first bar line drawn.
 */
export function drawnLength(start: number): number {
  const step = snapStep(start);
  // ⚠ With the snap off a note starts where it was pressed, on no line: the step, whole.
  if (start > 0 || snapTicks() <= 0) return step;
  const line = snapCell(start).from;
  return line < 0 ? Math.max(1, Math.round(line + step - start)) : step;
}

/**
 * ⛔⛔ R3-7 (488.2): **WHERE A DRAGGED SPAN LANDS WITH A MAGNET SNAP** — its start on a magnet,
 * or its end flush against one, whichever is nearer; `undefined` with another snap, or with no
 * magnet in reach (the grid decides then). The arrangement's own rule (`landOnEvents`), which
 * the roll's magnet is said to be. ▶ A move pulled the POINTER, and counted the dragged notes'
 * own edges, so a note grabbed by its middle landed off every edge. ⚠ `exclude` is what is
 * moving; a `length` of zero lands a single edge — a resize.
 */
export function landOnMagnet(
  start: number,
  length: number,
  exclude: ReadonlySet<string>,
): number | undefined {
  const state = useEditor.getState();
  if (!magnetic(state)) return undefined;
  const head = nearestMagnet(state, start, exclude);
  const tail = length > 0 ? nearestMagnet(state, start + length, exclude) : undefined;
  if (head === undefined && tail === undefined) return undefined;
  if (tail === undefined) return Math.max(0, head ?? start);
  if (head === undefined || Math.abs(tail - (start + length)) < Math.abs(head - start)) {
    return Math.max(0, tail - length);
  }
  return Math.max(0, head);
}

/** Sets which tool a pointer drives. */
export function setTool(tool: RollTool): void {
  useEditor.setState({ tool });
}

/**
 * ⛔ **Draw mode on or off** — the pencil, as Ableton has it. Owner
 * instruction, 2026-08-29: *"a 'Pencil' glyph button that can be
 * enabled/disabled … enabled allows me to draw in midi clips and disabled
 * allows me to click to select and then press Delete/Backspace"*.
 *
 * ▶ **It toggles against `select` and not against whatever was last used.**
 * Turning the pencil off from the eraser has exactly one sensible destination
 * — the tool where a click selects and `Delete` deletes — and "back to the
 * previous tool" would leave the eraser armed on a press that looks like it
 * disarmed something.
 *
 * ⚠ Answers where it landed, so a caller can announce it without reading the
 * store back.
 */
export function togglePencil(on?: boolean): RollTool {
  const drawing = useEditor.getState().tool === 'draw';
  const wanted = on ?? !drawing;
  const tool: RollTool = wanted ? 'draw' : 'select';
  useEditor.setState({ tool });
  return tool;
}

/** Sets what gestures snap to. */
export function setSnap(snap: RollSnap): void {
  useEditor.setState({ snap });
}

/**
 * ⛔⛔ **PUTS ANOTHER CLIP'S NOTES BEHIND THIS ONE** — B5-1.
 *
 * ⛔ **It re-reads the view, and that is the whole reason this is a function
 * rather than a `setState` call at the picker.** ▶ The ghosts are computed in
 * Rust, against the project, and arrive on the view; setting the choice without
 * asking again would move the control and change nothing on screen — which is
 * the shape of defect a producer reports as *"the button does nothing"*.
 *
 * ⚠ It is `void`-safe to call with nothing open: `refreshEditor` returns
 * immediately, and the choice is still recorded for the next clip.
 */
export async function setGhostOf(ghostOf: GhostSource): Promise<void> {
  useEditor.setState({ ghostOf });
  await refreshEditor();
}

/** Folds the roll to the scale, or unfolds it. */
export function setFolded(folded: boolean): void {
  useEditor.setState({ folded });
}

/** Shows or hides the velocity lane. */
export function setVelocityLane(velocityLane: boolean): void {
  useEditor.setState({ velocityLane });
}

/**
 * ⛔⛔ **THE FIVE ROLL VIEW TOGGLES, FROM ONE PLACE** — bound 2026-09-16.
 *
 * ⛔ **An exhaustive `switch` with no `default`**, so a sixth toggle added to
 * `ROLL_TOGGLES` and forgotten here is a **compile error** rather than a chord
 * that silently does nothing. ▶ This codebase has found a mechanism with no
 * caller eighteen times; the type system is the cheapest place to stop the
 * nineteenth.
 *
 * ⚠ **The ghost toggle flips between OFF and the rack**, because those are the
 * two a producer wants from a key. Picking one named clip is a choice, and a
 * choice belongs to the control that can show the names.
 *
 * ⚠ It answers `false` when nothing is open: a toggle whose effect nobody can
 * see is one a producer presses twice and then distrusts.
 */
export function toggleRollView(which: RollToggle): boolean {
  const state = useEditor.getState();
  if (state.view === undefined) return false;
  switch (which) {
    case 'editor.fold':
      setFolded(!state.folded);
      return true;
    case 'editor.velocityLane':
      setVelocityLane(!state.velocityLane);
      return true;
    case 'editor.chanceLane':
      setChanceLane(!state.chanceLane);
      return true;
    case 'editor.deviationLane':
      setDeviationLane(!state.deviationLane);
      return true;
    case 'editor.ghosts':
      void setGhostOf(state.ghostOf.of === 'none' ? { of: 'rack' } : { of: 'none' });
      return true;
  }
}

/** Shows or hides the chance lane — B5-2. */
export function setChanceLane(chanceLane: boolean): void {
  useEditor.setState({ chanceLane });
}

/** Shows or hides the velocity-deviation lane — B5-3. */
export function setDeviationLane(deviationLane: boolean): void {
  useEditor.setState({ deviationLane });
}

/** Scrolls the roll vertically, kept inside its own height. */
export function scrollRollBy(delta: number, max: number): void {
  useEditor.setState((state) => ({
    scrollY: Math.min(Math.max(0, state.scrollY + delta), Math.max(0, max)),
  }));
}

/**
 * ⛔⛔ R3-4 (488.2): **THE PRODUCER MOVED THE ROLL'S VIEW — IT IS THEIRS UNTIL THE PLAYHEAD
 * COMES BACK TO IT.** The arrangement's own latch (`holdFollow` in `state/arrangement.ts`, and
 * its adversarial review's lesson): without it the roll paged back to the playhead on the very
 * next frame, so with Follow on nobody could look at, or edit, another part of a pattern while
 * it played. Set by the producer's scroll and zoom ([[holdRollFollow]]); lifted by the playhead
 * arriving in their view, by the transport stopping, and by following turned off (so turning
 * it on again is the re-catch) — never by a clock ([[rollFollow]]). ⚠ A module flag, not store
 * state: only the roll's frame reads it, and nothing re-renders for it.
 */
let rollFollowHeld = false;

/** ⛔ The producer moved the roll's view — see [[rollFollowHeld]]. */
function holdRollFollow(): void {
  rollFollowHeld = true;
}

/** Scrolls it sideways, never before the start of the source. */
export function scrollRollTicksBy(delta: number): void {
  holdRollFollow();
  useEditor.setState((state) => ({ scrollTicks: Math.max(0, state.scrollTicks + delta) }));
}

/** Zooms the rows. ⚠ Clamped, or a row can be zoomed to nothing. */
export function zoomRows(factor: number): void {
  useEditor.setState((state) => ({
    rowHeight: Math.min(MAX_ROW_HEIGHT, Math.max(MIN_ROW_HEIGHT, state.rowHeight * factor)),
  }));
}

/** A timeline zoom, kept inside the roll's limits. */
function zoomInBounds(pixelsPerTick: number): number {
  return Math.min(2, Math.max(0.002, pixelsPerTick));
}

/** Zooms the timeline. */
export function zoomTicks(factor: number): void {
  holdRollFollow();
  useEditor.setState((state) => ({ pixelsPerTick: zoomInBounds(state.pixelsPerTick * factor) }));
}

/** ⚠ Tests only. */
export function resetEditorForTest(): void {
  rollFollowHeld = false;
  useEditor.setState({
    view: undefined,
    selection: [],
    problem: undefined,
    scrollY: 0,
    ...OPENING,
    ...KEPT,
  });
}

/** Sends a note edit for the open clip's source. ⚠ `false` when nothing is open. */
export async function editNotes(make: (source: string) => EditorEdit): Promise<boolean> {
  const open = useEditor.getState().view;
  if (open === undefined) return false;
  return edit(make(open.sourceId));
}

/**
 * ⛔⛔ **A COPY-DRAG: THE NOTES DUPLICATED WHERE THEY WERE DROPPED, IN ONE
 * STEP** — CRA4.
 *
 * ▶ The roll treated a `Ctrl`/`Alt`-drag — a `copy`, by the gesture layer's own
 * rule — exactly like a move, so the phrase a producer meant to keep was moved
 * away from where it was.
 *
 * ⛔ **`duplicateNotes`, never `addNotes`** — the copy happens in Rust so every
 * field of a note is carried (see `runRollCommand`'s duplicate).
 *
 * ⛔⛔ **AND THE PITCH RIDES IN THE SAME EDIT.** ▶ A diagonal copy used to be a
 * duplicate and then a transpose of the copies: two operations, and the first
 * press of undo left the copies sitting ON TOP of the originals. ⚠ The pitch
 * each copy lands on is named by the note it copies, because in a roll folded
 * to a scale a row is not a semitone — `pitchOf` is the roll's own row rule.
 *
 * ⚠ The copies are what is selected afterwards: the thing a producer just made
 * is the thing their next gesture is about.
 */
export async function copyNotes(
  notes: readonly string[],
  offsetTicks: number,
  pitchOf: (pitch: number) => number,
): Promise<boolean> {
  const open = useEditor.getState().view;
  if (open === undefined || notes.length === 0) return false;
  const chosen = new Set(notes);
  const before = new Set(open.notes.map((note) => note.id));
  const originals = open.notes.filter((note) => chosen.has(note.id));
  const starts = new Set(originals.map((note) => Math.max(0, note.startTick + offsetTicks)));
  const pitches = originals
    .filter((note) => pitchOf(note.pitch) !== note.pitch)
    .map((note) => ({ note: note.id, pitch: pitchOf(note.pitch) }));
  const landed = await edit({
    do: 'duplicateNotes',
    source: open.sourceId,
    notes: [...notes],
    offsetTicks,
    ...(pitches.length > 0 ? { pitches } : {}),
  });
  if (!landed) return false;

  const now = useEditor.getState().view;
  if (now === undefined || !sameOpen(now, open)) return true;
  const copies = now.notes.filter((note) => !before.has(note.id) && starts.has(note.startTick));
  selectNotes(copies.map((note) => note.id));
  return true;
}

// ⛔⛔ ── TASK-437R: THE PIANO ROLL AT FL STUDIO'S PIANO ROLL'S BAR ────────────────────────
// What the parity table (`docs/product-roadmap.md` › TASK-437R) found missing, by function:
// the colours, the stamp, the clipboard, mute, the selection tools, the zoom to the notes,
// the pan and fine-pitch lanes. ⚠ Every note edit below is ONE `edit` — one press of undo.

/** ⛔ A note's colour, 0 for the first — which the wire says by saying nothing. */
export function colourOf(note: Pick<EditorNote, 'colour'>): number {
  return note.colour ?? 0;
}

/**
 * ⛔ **Muted is a chance of nothing** — B5-2's own reading of it (`ChanceLane`: *"a producer
 * muting one voice of a phrase without deleting it"*). ⚠ So a muted note is a note the model
 * already never plays, and the Mute tool is one more door onto a field that is already heard.
 */
export function isMuted(note: Pick<EditorNote, 'chance'>): boolean {
  return note.chance === 0;
}

/** ⛔ Certain — what unmuting gives back. */
const FULL_CHANCE = 100;

/**
 * ⛔ **What a mute gives these notes** — certain again when every one already is muted, none
 * otherwise. ⚠ The one rule the Mute tool's press, its stroke and its preview all follow.
 */
export function muteChance(notes: readonly Pick<EditorNote, 'chance'>[]): number {
  return notes.every(isMuted) ? FULL_CHANCE : 0;
}

/** ⛔ A new note's numbers beyond its place — as every note the roll draws is born. */
export const NEW_NOTE = {
  velocity: 100,
  chance: FULL_CHANCE,
  velocityDeviation: 0,
  pan: 0,
  fine: 0,
} as const satisfies Omit<EditorNote, 'id' | 'startTick' | 'lengthTicks' | 'pitch'>;

/** Chooses the colour new notes are drawn in. ⚠ Clamped into the sixteen. */
export function setColour(colour: number): void {
  useEditor.setState({
    colour: Math.min(NOTE_COLOURS - 1, Math.max(0, Math.round(colour))),
  });
}

/** Chooses the chord a click draws, or one note. */
export function setStamp(stamp: ChordShape | null): void {
  useEditor.setState({ stamp });
}

/** Shows or hides the pan lane. */
export function setPanLane(panLane: boolean): void {
  useEditor.setState({ panLane });
}

/** Shows or hides the fine-pitch lane. */
export function setFineLane(fineLane: boolean): void {
  useEditor.setState({ fineLane });
}

/** ⛔ The pitches a click on `pitch` draws: the stamp's chord on it, or the pitch alone. */
export function stampedOn(pitch: number): number[] {
  const { stamp } = useEditor.getState();
  if (stamp === null) return [pitch];
  return CHORD_SHAPES[stamp].map((step) => pitch + step).filter((each) => each <= MAX_PITCH);
}

/** A note to draw: where it is. */
export interface Drawn {
  readonly startTick: number;
  readonly lengthTicks: number;
  readonly pitch: number;
}

/** ⛔ Every number of a placed note — its own where it has them, a new note's where not. */
function placedOf(note: Partial<ClipboardNote> & Drawn): PlacedNote {
  return {
    startTick: note.startTick,
    lengthTicks: note.lengthTicks,
    pitch: note.pitch,
    velocity: note.velocity ?? NEW_NOTE.velocity,
    chance: note.chance ?? NEW_NOTE.chance,
    velocityDeviation: note.velocityDeviation ?? NEW_NOTE.velocityDeviation,
    pan: note.pan ?? NEW_NOTE.pan,
    fine: note.fine ?? NEW_NOTE.fine,
    colour: note.colour ?? 0,
    // ⛔ TASK-437T: what it does past its strike rides too — never its group (a paste is not
    // the group it was copied from).
    ...(note.releaseVelocity === undefined ? {} : { releaseVelocity: note.releaseVelocity }),
    ...(note.slide === true ? { slide: true } : {}),
    ...(note.portamento === true ? { portamento: true } : {}),
    ...(note.modX === undefined ? {} : { modX: note.modX }),
    ...(note.modY === undefined ? {} : { modY: note.modY }),
  };
}

/**
 * ⛔⛔ **EVERY NOTE THE ROLL DRAWS, THROUGH ONE DOOR** — a click, a drag, a paint stroke, a
 * stamp. ⚠ In the first colour it is `addNotes`, as it always was; in another, `placeNotes`,
 * which carries the colour — one edit either way.
 */
export async function drawNotes(notes: readonly Drawn[]): Promise<boolean> {
  if (notes.length === 0) return false;
  const { colour } = useEditor.getState();
  if (colour === 0) {
    return editNotes((source) => ({
      do: 'addNotes',
      source,
      notes: notes.map((note) => ({ ...note, velocity: NEW_NOTE.velocity })),
    }));
  }
  return editNotes((source) => ({
    do: 'placeNotes',
    source,
    notes: notes.map((note) => placedOf({ ...note, colour })),
  }));
}

/**
 * ⛔ Where some notes begin and end: the earliest start and the latest end. ⚠ A fold, not a
 * spread — a pattern of many thousand notes is more arguments than a call takes.
 */
function noteSpan(notes: readonly EditorNote[]): { first: number; last: number } {
  let first = Infinity;
  let last = 0;
  for (const note of notes) {
    first = Math.min(first, note.startTick);
    last = Math.max(last, note.startTick + note.lengthTicks);
  }
  return { first, last };
}

/** The chosen notes — or, with none chosen, every one (`whole` says which it may be). */
function chosenNotes(whole: boolean): EditorNote[] {
  const { view, selection } = useEditor.getState();
  if (view === undefined) return [];
  if (selection.length === 0) return whole ? [...view.notes] : [];
  const chosen = new Set(selection);
  return view.notes.filter((note) => chosen.has(note.id));
}

/**
 * ⛔ **Copies the chosen notes** — or, with none chosen, the whole pattern (as a transform
 * reads an empty choice). Answers how many.
 */
export function copySelection(): number {
  const view = useEditor.getState().view;
  const notes = chosenNotes(true);
  if (view === undefined || notes.length === 0) return 0;
  // ⛔ R3-8: from the start of the bar the GRID draws around the earliest — the song's.
  const from = barAround(noteSpan(notes).first).from;
  useEditor.setState({
    clipboard: notes.map((note) => ({
      ...placedOf({ ...note, colour: colourOf(note) }),
      startTick: note.startTick - from,
    })),
  });
  return notes.length;
}

/** ⛔ **Cuts the chosen notes**: copied, then removed in one edit. ⚠ Nothing chosen, nothing cut. */
export async function cutSelection(): Promise<boolean> {
  const notes = chosenNotes(false);
  if (notes.length === 0) return false;
  copySelection();
  selectNotes([]);
  return editNotes((source) => ({
    do: 'removeNotes',
    source,
    notes: notes.map((note) => note.id),
  }));
}

/**
 * ⛔ **Pastes the clipboard at the first bar on screen** (FL Studio's rule), every number
 * kept, as one edit — and the pasted notes are what is chosen after, the thing a producer
 * just made being what their next gesture is about.
 */
export async function pasteNotes(): Promise<boolean> {
  const { view, clipboard, scrollTicks } = useEditor.getState();
  if (view === undefined || clipboard.length === 0) return false;
  // ⛔ R3-8: the first bar line the grid draws at or after the screen's left edge.
  const left = Math.max(0, scrollTicks);
  const bar = barAround(left);
  const at = Math.round(bar.from >= left ? bar.from : bar.to);
  const before = new Set(view.notes.map((note) => note.id));
  const landed = await editNotes((source) => ({
    do: 'placeNotes',
    source,
    notes: clipboard.map((note) => ({ ...placedOf(note), startTick: note.startTick + at })),
  }));
  if (!landed) return false;
  const now = useEditor.getState().view;
  if (now !== undefined && sameOpen(now, view)) {
    selectNotes(now.notes.filter((note) => !before.has(note.id)).map((note) => note.id));
  }
  return true;
}

/**
 * ⛔ **Mutes these notes, or unmutes them when every one already is** — one edit. ⚠ The
 * chosen notes when none are named. Unmuting gives each its full chance back.
 */
export async function toggleMute(ids?: readonly string[]): Promise<boolean> {
  const { view, selection } = useEditor.getState();
  const targets = new Set(ids ?? selection);
  if (view === undefined || targets.size === 0) return false;
  const notes = view.notes.filter((note) => targets.has(note.id));
  if (notes.length === 0) return false;
  const chance = muteChance(notes);
  return editNotes((source) => ({
    do: 'setChances',
    source,
    chances: notes.map((note) => ({ note: note.id, chance })),
  }));
}

/** ⛔ Gives the chosen notes the chosen colour — every note, with none chosen. One edit. */
export async function colourSelection(): Promise<boolean> {
  const { colour } = useEditor.getState();
  return setNoteValues(
    'colour',
    chosenNotes(true).map((note) => ({ note: note.id, value: colour })),
  );
}

/**
 * ⛔ **Rotates the chosen notes by snap steps, wrapping inside the bars they fill** (FL
 * Studio's *rotate*): a note pushed past the last bar comes round to the first. Every note,
 * with none chosen. ONE `moveNotes` edit. ⚠ Negative rotates left.
 */
export async function rotateNotes(steps: number): Promise<boolean> {
  const view = useEditor.getState().view;
  const notes = chosenNotes(true);
  if (view === undefined || notes.length === 0 || steps === 0) return false;
  const { first, last } = noteSpan(notes);
  const by = snapStep(first) * steps;
  // ⛔ R3-8: the bars the GRID draws around them — the song's, whatever its metre; ⚠ never
  // before the source's start, where a bar straddles it.
  const from = Math.max(0, barAround(first).from);
  const span = Math.max(1, Math.round(barAround(Math.max(first, last - 1)).to - from));
  return editNotes((source) => ({
    do: 'moveNotes',
    source,
    moves: notes.map((note) => ({
      note: note.id,
      startTick: from + ((((note.startTick - from + by) % span) + span) % span),
    })),
  }));
}

/** What the selection tools choose. */
export type SelectWhich = 'invert' | 'colour' | 'muted' | 'offbeat';

/** ⛔ **The selection tools**: the inverse, the chosen colour, the muted, the off-beat. */
export function selectWhere(which: SelectWhich): void {
  const { view, selection, colour } = useEditor.getState();
  if (view === undefined) return;
  const chosen = new Set(selection);
  const beat = Math.max(1, view.ppq);
  const keep = (note: EditorNote): boolean => {
    switch (which) {
      case 'invert':
        return !chosen.has(note.id);
      case 'colour':
        return colourOf(note) === colour;
      case 'muted':
        return isMuted(note);
      case 'offbeat':
        return note.startTick % beat !== 0;
    }
  };
  selectNotes(view.notes.filter(keep).map((note) => note.id));
}

/** ⛔ The keyboard down the roll's left: every note of a pitch chosen (Shift adds). */
export function selectPitch(pitch: number, add: boolean): void {
  const { view, selection } = useEditor.getState();
  if (view === undefined) return;
  const of = view.notes.filter((note) => note.pitch === pitch).map((note) => note.id);
  selectNotes(add ? [...new Set([...selection, ...of])] : of);
}

/** ⚠ The roll's drawn size, written by the roll each frame, read by the zoom. */
let surface = { width: 0, height: 0 };

/** The roll tells the zoom how big it is. */
export function setRollSurface(width: number, height: number): void {
  surface = { width, height };
}

/**
 * ⛔ **Fits the notes on screen** — every one, or the choice — in time and in pitch, with a
 * little room either side. ⚠ Answers `false` when there is nothing to fit or no roll drawn.
 */
export function zoomToNotes(which: 'all' | 'selection'): boolean {
  const { view, folded } = useEditor.getState();
  const notes = which === 'all' ? (view?.notes ?? []) : chosenNotes(false);
  const width = surface.width - GUTTER_WIDTH;
  if (view === undefined || notes.length === 0 || width <= 0 || surface.height <= 0) return false;
  const { first, last } = noteSpan(notes);
  const span = Math.max(last - first, view.ppq);
  const margin = span * 0.05;
  const pixelsPerTick = zoomInBounds(width / (span + 2 * margin));

  const rows = rowsOf(view.scale, folded);
  let top = Infinity;
  let bottom = -Infinity;
  for (const note of notes) {
    const row = rowOf(note.pitch, rows);
    if (row === -1) continue;
    top = Math.min(top, row);
    bottom = Math.max(bottom, row);
  }
  const update: Partial<EditorState> = {
    pixelsPerTick,
    scrollTicks: Math.max(0, first - margin),
  };
  if (Number.isFinite(top)) {
    // ⚠ A row of room above and below; never past the zoom's limits, and centred.
    const count = bottom - top + 3;
    const rowHeight = Math.min(
      MAX_ROW_HEIGHT,
      Math.max(MIN_ROW_HEIGHT, Math.floor(surface.height / count)),
    );
    const middle = ((top + bottom + 1) / 2) * rowHeight;
    const most = Math.max(0, rows.length * rowHeight - surface.height);
    Object.assign(update, {
      rowHeight,
      scrollY: Math.min(most, Math.max(0, middle - surface.height / 2)),
    });
  }
  // ⚠ R3-4: a fit is the producer moving the view, as a scroll is.
  holdRollFollow();
  useEditor.setState(update);
  return true;
}

// ⛔⛔ ── TASK-437T: THE PIANO ROLL'S LAST GAPS AT FL STUDIO'S BAR ──────────────────────────────
// What 437R's table left: a note's release, slide, glide, two mods and group; the note
// properties dialog; a time selection in the ruler, and insert space, delete space and trim
// over it; follow, scrub and the arrangement's markers in the roll; an LFO for a CC lane.
// ⚠ Every note edit below is ONE `edit` — one press of undo.

/** Shows or hides the release-velocity lane. */
export function setReleaseLane(releaseLane: boolean): void {
  useEditor.setState({ releaseLane });
}

/** Shows or hides the Mod X lane. */
export function setModXLane(modXLane: boolean): void {
  useEditor.setState({ modXLane });
}

/** Shows or hides the Mod Y lane. */
export function setModYLane(modYLane: boolean): void {
  useEditor.setState({ modYLane });
}

/** ⛔ A note's release velocity — MIDI's 64, which the wire says by saying nothing. */
export function releaseOf(note: Pick<EditorNote, 'releaseVelocity'>): number {
  return note.releaseVelocity ?? 64;
}

/**
 * ⛔ **Sets the time selection** — `from` and `to` in either order, snapped by the caller;
 * `null`, or one of no length, clears it.
 */
export function setTimeSelection(selection: TimeSelection | null): void {
  if (selection === null) {
    useEditor.setState({ timeSelection: null });
    return;
  }
  const from = Math.max(0, Math.round(Math.min(selection.from, selection.to)));
  const to = Math.max(0, Math.round(Math.max(selection.from, selection.to)));
  useEditor.setState({ timeSelection: to > from ? { from, to } : null });
}

/** ⛔ The time selection over the chosen notes — the first start to the last end. */
export function selectTimeOfChosen(): boolean {
  const notes = chosenNotes(false);
  if (notes.length === 0) return false;
  const { first, last } = noteSpan(notes);
  setTimeSelection({ from: first, to: last });
  return true;
}

/** The time selection as the seam's two numbers, or `null` with none. */
function selectedSpan(): { at: number; length: number } | null {
  const { timeSelection } = useEditor.getState();
  if (timeSelection === null) return null;
  return { at: timeSelection.from, length: timeSelection.to - timeSelection.from };
}

/**
 * ⛔ **Insert space** (FL Studio's piano roll, by function): the time selection's length opened
 * at its start — what follows moves later and the pattern grows. One edit.
 */
export async function insertSpace(slice = false): Promise<boolean> {
  const span = selectedSpan();
  if (span === null) return false;
  // ⚠ `slice`: FL Studio's *slice and insert* — a note across the start cut there, its back
  // half moved on with what follows.
  return editNotes((source) => ({
    do: 'insertSpace',
    source,
    atTick: span.at,
    lengthTicks: span.length,
    ...(slice ? { slice: true } : {}),
  }));
}

/**
 * ⛔ **Delete space**: the time selection taken out — its notes gone, what follows moved back.
 * One edit; the selection goes with the time it named.
 */
export async function deleteSpace(): Promise<boolean> {
  const span = selectedSpan();
  if (span === null) return false;
  const landed = await editNotes((source) => ({
    do: 'deleteSpace',
    source,
    atTick: span.at,
    lengthTicks: span.length,
  }));
  if (landed) setTimeSelection(null);
  return landed;
}

/** ⛔ **Trim**: only the time selection's notes kept, cut at its edges. One edit. */
export async function trimNotes(): Promise<boolean> {
  const { timeSelection } = useEditor.getState();
  if (timeSelection === null) return false;
  return editNotes((source) => ({
    do: 'trimNotes',
    source,
    fromTick: timeSelection.from,
    toTick: timeSelection.to,
  }));
}

/** ⛔ A note's group, or 0 for none. */
export function groupOf(note: Pick<EditorNote, 'group'>): number {
  return note.group ?? 0;
}

/**
 * ⛔⛔ **A GROUP IS CHOSEN AS ONE** (FL Studio's *group notes*): these notes, and every note in
 * a group any of them is in. ⚠ The one rule a click, a box and a key press all choose through,
 * so a move or a delete reaches the whole group because the whole group is chosen.
 */
export function withGroups(ids: readonly string[]): string[] {
  const view = useEditor.getState().view;
  if (view === undefined || ids.length === 0) return [...ids];
  const named = new Set(ids);
  const groups = new Set(
    view.notes
      .filter((note) => named.has(note.id) && groupOf(note) !== 0)
      .map((note) => groupOf(note)),
  );
  if (groups.size === 0) return [...ids];
  const out = [...ids];
  for (const note of view.notes) {
    if (!named.has(note.id) && groups.has(groupOf(note))) out.push(note.id);
  }
  return out;
}

/** ⛔ The largest group number the seam takes — `NoteValueField::Group`'s `i16`. */
const MOST_GROUPS = 32_767;

/** One of a note's own numbers, for these notes — ONE `setNoteValues` edit. */
export async function setNoteValues(
  field: NoteValueField,
  values: readonly { readonly note: string; readonly value: number }[],
): Promise<boolean> {
  if (values.length === 0) return false;
  return editNotes((source) => ({
    do: 'setNoteValues',
    source,
    field,
    values: values.map((each) => ({ note: each.note, value: Math.round(each.value) })),
  }));
}

/**
 * ⛔ **Groups the chosen notes** — two or more, in the next free group. One edit. ⚠ A note in
 * another group leaves it for this one.
 */
export async function groupSelection(): Promise<boolean> {
  const view = useEditor.getState().view;
  const notes = chosenNotes(false);
  if (view === undefined || notes.length < 2) return false;
  // ⚠ A fold, not a spread: a pattern of many thousand notes is more arguments than a call takes.
  const next = Math.min(
    MOST_GROUPS,
    view.notes.reduce((most, note) => Math.max(most, groupOf(note)), 0) + 1,
  );
  return setNoteValues(
    'group',
    notes.map((note) => ({ note: note.id, value: next })),
  );
}

/** ⛔ **Ungroups the chosen notes.** One edit. */
export async function ungroupSelection(): Promise<boolean> {
  const notes = chosenNotes(false).filter((note) => groupOf(note) !== 0);
  return setNoteValues(
    'group',
    notes.map((note) => ({ note: note.id, value: 0 })),
  );
}

/** ⛔ Whether every chosen note is a slide (or a portamento) note — what the menu shows. */
export function chosenAre(flag: 'slide' | 'portamento'): boolean {
  const notes = chosenNotes(false);
  return notes.length > 0 && notes.every((note) => note[flag] === true);
}

/**
 * ⛔ **Makes the chosen notes slide (or portamento) notes, or not when every one already is** —
 * FL Studio's two note flags. One edit.
 */
export async function toggleFlag(flag: 'slide' | 'portamento'): Promise<boolean> {
  const notes = chosenNotes(false);
  const on = !notes.every((note) => note[flag] === true);
  return setNoteValues(
    flag,
    notes.map((note) => ({ note: note.id, value: on ? 1 : 0 })),
  );
}

/** ⛔ Every number the note properties dialog types. */
export const NOTE_NUMBERS = [
  'start',
  'length',
  'pitch',
  'velocity',
  'release',
  'chance',
  'deviation',
  'pan',
  'fine',
  'modX',
  'modY',
  'colour',
] as const;
export type NoteNumber = (typeof NOTE_NUMBERS)[number];

/** ⛔ Each number's range, as the model holds it. ⚠ The colour is shown 1–16. */
export const NOTE_NUMBER_RANGE: Record<NoteNumber, { min: number; max: number }> = {
  start: { min: 0, max: 2 ** 31 },
  length: { min: 1, max: 2 ** 31 },
  pitch: { min: 0, max: MAX_PITCH },
  velocity: { min: 1, max: 127 },
  release: { min: 0, max: 127 },
  chance: { min: 0, max: 100 },
  deviation: { min: 0, max: 127 },
  pan: { min: -100, max: 100 },
  fine: { min: -100, max: 100 },
  modX: { min: 0, max: 127 },
  modY: { min: 0, max: 127 },
  colour: { min: 1, max: NOTE_COLOURS },
};

/** ⛔ One number of a note, as the dialog shows it. */
export function numberOf(note: EditorNote, field: NoteNumber): number {
  switch (field) {
    case 'start':
      return note.startTick;
    case 'length':
      return note.lengthTicks;
    case 'pitch':
      return note.pitch;
    case 'velocity':
      return note.velocity;
    case 'release':
      return releaseOf(note);
    case 'chance':
      return note.chance;
    case 'deviation':
      return note.velocityDeviation;
    case 'pan':
      return note.pan;
    case 'fine':
      return note.fine;
    case 'modX':
      return note.modX ?? 0;
    case 'modY':
      return note.modY ?? 0;
    case 'colour':
      return colourOf(note) + 1;
  }
}

/** ⛔ The chosen notes' number — or `null` when they differ (the dialog's *mixed*). */
export function sharedNumber(notes: readonly EditorNote[], field: NoteNumber): number | null {
  const [first, ...rest] = notes;
  if (first === undefined) return null;
  const value = numberOf(first, field);
  return rest.every((note) => numberOf(note, field) === value) ? value : null;
}

/**
 * ⛔⛔ **ONE NUMBER TYPED FOR EVERY CHOSEN NOTE** — the note properties dialog's commit, each
 * through the edit that number already has (a start is a move, a pitch a transpose), ONE edit.
 */
export async function setChosenNumber(field: NoteNumber, value: number): Promise<boolean> {
  const notes = chosenNotes(false);
  if (notes.length === 0) return false;
  const { min, max } = NOTE_NUMBER_RANGE[field];
  const to = Math.min(max, Math.max(min, Math.round(value)));
  const ids = notes.map((note) => note.id);
  switch (field) {
    case 'start':
      return editNotes((source) => ({
        do: 'moveNotes',
        source,
        moves: ids.map((note) => ({ note, startTick: to })),
      }));
    case 'length':
      return editNotes((source) => ({
        do: 'setNoteLengths',
        source,
        lengths: ids.map((note) => ({ note, lengthTicks: to })),
      }));
    case 'pitch':
      return editNotes((source) => ({
        do: 'transposeNotes',
        source,
        pitches: ids.map((note) => ({ note, pitch: to })),
      }));
    case 'velocity':
      return editNotes((source) => ({
        do: 'setVelocities',
        source,
        velocities: ids.map((note) => ({ note, velocity: to })),
      }));
    case 'chance':
      return editNotes((source) => ({
        do: 'setChances',
        source,
        chances: ids.map((note) => ({ note, chance: to })),
      }));
    case 'deviation':
      return editNotes((source) => ({
        do: 'setVelocityDeviations',
        source,
        deviations: ids.map((note) => ({ note, deviation: to })),
      }));
    case 'colour':
      return setNoteValues(
        'colour',
        ids.map((note) => ({ note, value: to - 1 })),
      );
    case 'release':
    case 'pan':
    case 'fine':
    case 'modX':
    case 'modY': {
      const wire: NoteValueField = field === 'release' ? 'releaseVelocity' : field;
      return setNoteValues(
        wire,
        ids.map((note) => ({ note, value: to })),
      );
    }
  }
}

/** Opens the note properties dialog — over the chosen notes, so only with some chosen. */
export function openProperties(): boolean {
  if (chosenNotes(false).length === 0) return false;
  useEditor.setState({ propertiesOpen: true });
  return true;
}

/** Closes it. */
export function closeProperties(): void {
  useEditor.setState({ propertiesOpen: false });
}

/** Chooses the CC lanes' LFO — its wave, its rate or its depth. */
export function setLfo(lfo: Partial<LfoShape>): void {
  useEditor.setState((state) => ({ lfo: { ...state.lfo, ...lfo } }));
}

/** ⛔ How far apart an LFO's points are written — a sixty-fourth note. */
function lfoStep(ppq: number): number {
  return Math.max(1, Math.round(ppq / 16));
}

/** One LFO wave at a phase (0 to 1), from −1 to 1. */
function waveAt(wave: LfoWave, phase: number): number {
  switch (wave) {
    case 'sine':
      return Math.sin(phase * 2 * Math.PI);
    case 'triangle':
      return phase < 0.25 ? phase * 4 : phase < 0.75 ? 2 - phase * 4 : phase * 4 - 4;
    case 'square':
      return phase < 0.5 ? 1 : -1;
    case 'saw':
      return phase * 2 - 1;
  }
}

/**
 * ⛔⛔ **AN LFO, AS A CC LANE'S POINTS** — FL Studio's event editor's LFO, by function: `wave`
 * repeating every `beats`, swinging `depth` per cent of the lane either side of its middle,
 * from `from` to `to`. ⚠ Pure: the points are what is committed, so what is drawn is played.
 */
export function lfoPoints(shape: LfoShape, from: number, to: number, ppq: number): EditorCcPoint[] {
  const period = Math.max(1, Math.round(ppq * shape.beats));
  const step = lfoStep(ppq);
  const reach = (63.5 * Math.min(100, Math.max(0, shape.depth))) / 100;
  const points: EditorCcPoint[] = [];
  for (let tick = from; tick <= to; tick += step) {
    const phase = ((((tick - from) % period) + period) % period) / period;
    const wave = waveAt(shape.wave, phase);
    points.push({ tick, value: Math.min(127, Math.max(0, Math.round(63.5 + wave * reach))) });
  }
  return points;
}

/**
 * ⛔ **Writes the LFO into a CC lane** — over the time selection, or the whole pattern — the
 * lane's points outside it kept. ONE `setCcLane` edit.
 */
export async function writeLfo(controller: number): Promise<boolean> {
  const { view, timeSelection, lfo } = useEditor.getState();
  if (view === undefined) return false;
  const from = timeSelection?.from ?? 0;
  const to = timeSelection?.to ?? Math.max(1, view.lengthTicks);
  const kept = (view.ccLanes.find((lane) => lane.controller === controller)?.points ?? []).filter(
    (point) => point.tick < from || point.tick > to,
  );
  const points = [...kept, ...lfoPoints(lfo, from, to, view.ppq)].sort((a, b) => a.tick - b.tick);
  return editNotes((source) => ({ do: 'setCcLane', source, controller, points }));
}

/**
 * ⛔ **Where the roll's view goes to keep the playhead on screen** (TASK-437T: the roll
 * follows, as the arrangement does): `null` while it is on screen, else a page on with the
 * playhead a sixteenth in from the left.
 */
export function followedScroll(
  playheadTick: number,
  scrollTicks: number,
  spanTicks: number,
): number | null {
  if (!(spanTicks > 0)) return null;
  if (playheadTick >= scrollTicks && playheadTick < scrollTicks + spanTicks) return null;
  return Math.max(0, playheadTick - spanTicks / 16);
}

/**
 * ⛔ **One frame of the roll's following**: where its view goes, or `null` to leave it — the
 * page [[followedScroll]] answers, unless the producer holds the view ([[rollFollowHeld]]).
 * `following` is the transport rolling AND the shared Follow on.
 */
export function rollFollow(
  following: boolean,
  playheadTick: number | null,
  scrollTicks: number,
  spanTicks: number,
): number | null {
  if (!following) {
    rollFollowHeld = false;
    return null;
  }
  // ⚠ The song's playhead outside the open clip: nothing to follow, and the hold stays.
  if (playheadTick === null) return null;
  const next = followedScroll(playheadTick, scrollTicks, spanTicks);
  if (next === null) {
    // ⚠ On screen: the playhead has come back to where they are looking.
    rollFollowHeld = false;
    return null;
  }
  return rollFollowHeld ? null : next;
}

/**
 * ⛔ **The note a scrub sounds at a tick** — the highest of those sounding there, the voice a
 * line is heard as; `null` over a rest.
 */
export function noteAtTick(notes: readonly EditorNote[], tick: number): EditorNote | null {
  let found: EditorNote | null = null;
  for (const note of notes) {
    if (note.startTick <= tick && tick < note.startTick + note.lengthTicks) {
      if (found === null || note.pitch > found.pitch) found = note;
    }
  }
  return found;
}

/**
 * ⛔ **Where the open source's tick 0 sits on the song** — the open clip's start less its
 * window; `null` for a rack part, which is on no timeline.
 */
export function songOffset(view: EditorView): number | null {
  if (view.clip === null) return null;
  const placed = useArrangement.getState().clips.find((clip) => clip.id === view.clip);
  return placed === undefined ? null : placed.startTick - view.windowStartTick;
}

/**
 * ⛔ **A marker put on the song from the roll** — at a tick of the open source, moved to the
 * song (the arrangement's markers, TASK-437Q's). ⚠ `false` for a rack part.
 */
export async function addRollMarker(sourceTick: number, name: string): Promise<boolean> {
  const view = useEditor.getState().view;
  if (view === undefined) return false;
  const offset = songOffset(view);
  if (offset === null) return false;
  await addMarker(Math.max(0, sourceTick + offset), name);
  return true;
}
