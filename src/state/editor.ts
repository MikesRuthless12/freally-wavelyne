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
import type { EditorPart } from '../bindings/EditorPart';
import type { EditorView } from '../bindings/EditorView';
import type { GhostSource } from '../bindings/GhostSource';
import type { NoteTransform } from '../bindings/NoteTransform';
import { callBackendResult } from '../lib/backend';
import { FOUR_FOUR, snapTicks as gridTicks, snapTo } from '../lib/bars';
import type { RollToggle } from '../lib/shortcuts';
import { commitSeam } from './commit';
import { useArrangement } from './arrangement';
import { refreshAudioEditor } from './audioEditor';

import { duplicateOffset, type EditorCommand } from '../components/editors/gestures';
import {
  MAX_PITCH,
  MAX_ROW_HEIGHT,
  MIN_PITCH,
  MIN_ROW_HEIGHT,
  ROW_HEIGHT,
  rowsOf,
} from '../components/editors/pianoroll/layout';

/** What the roll can be doing with a pointer. */
export type RollTool = 'select' | 'draw' | 'erase';

/** How far a note is snapped, as a fraction of a bar. */
export type RollSnap = 'bar' | 'half' | 'quarter' | 'eighth' | 'sixteenth' | 'triplet' | 'off';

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
};

export const useEditor = create<EditorState>(() => ({
  view: undefined,
  selection: [],
  problem: undefined,
  scrollY: 0,
  ...OPENING,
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
          grid: Math.max(1, snapTicks() || view.ppq),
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
        // start of the source, which the model refuses.
        const step = command.steps * Math.max(1, snapTicks() || 1);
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
  // ⚠ Zoom is only read by `adaptive`, which the roll does not offer.
  return gridTicks(state.snap, FOUR_FOUR, state.view?.ppq ?? 960, 0);
}

/** A tick, snapped. */
export function snapTick(tick: number): number {
  return snapTo(tick, snapTicks());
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

/** Scrolls it sideways, never before the start of the source. */
export function scrollRollTicksBy(delta: number): void {
  useEditor.setState((state) => ({ scrollTicks: Math.max(0, state.scrollTicks + delta) }));
}

/** Zooms the rows. ⚠ Clamped, or a row can be zoomed to nothing. */
export function zoomRows(factor: number): void {
  useEditor.setState((state) => ({
    rowHeight: Math.min(MAX_ROW_HEIGHT, Math.max(MIN_ROW_HEIGHT, state.rowHeight * factor)),
  }));
}

/** Zooms the timeline. */
export function zoomTicks(factor: number): void {
  useEditor.setState((state) => ({
    pixelsPerTick: Math.min(2, Math.max(0.002, state.pixelsPerTick * factor)),
  }));
}

/** ⚠ Tests only. */
export function resetEditorForTest(): void {
  useEditor.setState({
    view: undefined,
    selection: [],
    problem: undefined,
    scrollY: 0,
    ...OPENING,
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
