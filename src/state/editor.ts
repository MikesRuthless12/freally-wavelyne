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
import type { EditorView } from '../bindings/EditorView';
import type { NoteTransform } from '../bindings/NoteTransform';
import { callBackend, callBackendResult } from '../lib/backend';
import { snapTo } from '../lib/bars';
import { absorb } from './seam';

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
  openCcLanes: [] as readonly number[],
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
  const { value, error } = await callBackendResult<EditorView>('editor_view', { clip });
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

/** Reloads what is open, after something else changed the project. */
export async function refreshEditor(): Promise<void> {
  const open = useEditor.getState().view;
  if (open === undefined) return;
  const { value } = await callBackendResult<EditorView>('editor_view', { clip: open.clip });
  if (value !== undefined) {
    useEditor.setState({ view: value });
    // ⚠ **The selection is pruned, not kept.** A note somebody else deleted
    // would otherwise stay selected, and the next gesture would name a note the
    // model does not have.
    const alive = new Set(value.notes.map((note) => note.id));
    useEditor.setState((state) => ({
      selection: state.selection.filter((id) => alive.has(id)),
    }));
  }
}

/**
 * ⛔ **Every edit the roll makes, through one door.**
 *
 * ⚠ It answers with a `SeamState`, so a note drawn lights Undo and marks the
 * project unsaved in one round trip — and then the view is re-read, because the
 * notes it drew now have ids only the model knows.
 */
export async function edit(change: EditorEdit): Promise<boolean> {
  const { value, error } = await callBackendResult<Parameters<typeof absorb>[0]>('editor_edit', {
    edit: change,
  });
  if (error !== undefined) {
    useEditor.setState({ problem: error });
    return false;
  }
  if (value === undefined) return false;
  useEditor.setState({ problem: undefined });
  absorb(value);
  await refreshEditor();
  return true;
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
  const notes = [...state.selection];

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
        // ⚠ About the LOWEST selected note when nothing says otherwise —
        // a fold about the phrase's own floor, which is what a producer sees.
        return {
          do: 'invert' as const,
          axis: argument ?? lowestPitch(view, state.selection),
        };
      case 'stretch':
        return { do: 'stretch' as const, factor: argument ?? 2 };
      default:
        return undefined;
    }
  })();
  if (transform === undefined) return false;

  return edit({ do: 'transform', source: view.sourceId, notes, transform });
}

/** The lowest pitch in the selection, or in the whole pattern. */
function lowestPitch(view: EditorView, selection: readonly string[]): number {
  const looked =
    selection.length === 0 ? view.notes : view.notes.filter((note) => selection.includes(note.id));
  return looked.reduce((low, note) => Math.min(low, note.pitch), 127);
}

export function runRollCommand(command: EditorCommand): boolean {
  const state = useEditor.getState();
  const view = state.view;
  if (view === undefined) return false;

  const chosen = view.notes.filter((note) => state.selection.includes(note.id));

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
      // ⚠ **A copy is a NEW note**, not a moved one — `addNotes`, so the
      // originals stay exactly where they are.
      void editNotes((source) => ({
        do: 'addNotes',
        source,
        notes: chosen.map((note) => ({
          startTick: note.startTick + offset,
          lengthTicks: note.lengthTicks,
          pitch: note.pitch,
          velocity: note.velocity,
        })),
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

/** How many ticks the current snap is worth. ⚠ Zero when snapping is off. */
export function snapTicks(): number {
  const state = useEditor.getState();
  const ppq = state.view?.ppq ?? 960;
  switch (state.snap) {
    case 'off':
      return 0;
    case 'bar':
      // ⚠ Four quarters. The roll edits a SOURCE, which has no metre of its own
      // — a pattern is a length in ticks, and the bar it is drawn against comes
      // from wherever it is placed. Four is the honest default.
      return ppq * 4;
    case 'half':
      return ppq * 2;
    case 'quarter':
      return ppq;
    case 'eighth':
      return Math.round(ppq / 2);
    case 'sixteenth':
      return Math.round(ppq / 4);
    default:
      return Math.round(ppq / 3);
  }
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

/** Folds the roll to the scale, or unfolds it. */
export function setFolded(folded: boolean): void {
  useEditor.setState({ folded });
}

/** Shows or hides the velocity lane. */
export function setVelocityLane(velocityLane: boolean): void {
  useEditor.setState({ velocityLane });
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

/** What the roll should act on: the selection, or the note under the pointer. */
export function targets(id: string): readonly string[] {
  const selection = useEditor.getState().selection;
  return selection.includes(id) ? selection : [id];
}

/** ⚠ Re-exported so a caller does not reach past the store for the transport. */
export async function playFrom(tick: number): Promise<void> {
  await callBackend('transport_locate', { subticks: Math.max(0, Math.round(tick)) });
}
