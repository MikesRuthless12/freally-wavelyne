/**
 * ⛔⛔ **THE PATTERN RACK'S STATE** — OWNER-B3.
 *
 * ▶ Owner instruction, 2026-09-15: *"create different patterns like you can in
 * FL Studio and add as many different patterns as you want and rename the rows
 * in your patterns, and add as many rows to each pattern as you want"*.
 *
 * # ⛔ ONE DOOR, AND EVERY GESTURE GOES THROUGH IT
 *
 * ⚠ `edit()` is the only way this panel changes anything, and it calls
 * `pattern_rack_edit`, which commits an `Operation`. ▶ A rack that wrote the
 * project any other way would be invisible to undo, to the crash journal, to
 * Session Rewind, to the Split Sheet and to the room — five readings of one log,
 * broken silently, and only one of them noticed.
 *
 * # ⚠ THE OPEN PATTERN IS THE PAGE'S, NOT THE PROJECT'S
 *
 * ⛔ **Which rack a producer is looking at is a SELECTION**, and
 * `state/across.ts` already records the rule: a selection is not project
 * content, it is not in the `.wavelyne`, and a peer does not have one. ▶ So it
 * lives here and is never committed. ⚠ So does which drum rows are folded shut,
 * and which sound's velocities the lane shows (TASK-387B).
 *
 * # ⛔⛔ THE WAY FL STUDIO'S RACK WORKS — TASK-387B
 *
 * ▶ Owner, 2026-10-31. Every row owns a part, so Edit and Place work at once;
 * steps are clicked right in the rack ([[editSteps]], one edit per click or
 * drag); *Place pattern* puts every row on its track at the playhead as one undo
 * step, through the arrangement's door (`PatternRack.tsx`, as per-row Place
 * does). ⚠ The read names the open pattern, because
 * only its rows carry their steps (`patternrack::view`).
 */

import { create } from 'zustand';

import type { NewNote } from '../bindings/NewNote';
import type { NoteVelocity } from '../bindings/NoteVelocity';
import type { PatternRackEdit } from '../bindings/PatternRackEdit';
import type { PatternRackView } from '../bindings/PatternRackView';
import { callBackend, hasBackend } from '../lib/backend';

import { sound } from './audition';
import { commitSeam } from './commit';
import { playheadNow } from './meters';

/** What the rack draws. */
interface PatternRackStore {
  /** Every pattern and every track, or `null` before the first read. */
  view: PatternRackView | null;
  /**
   * ⛔ **Which pattern is open**, or `null` for none.
   *
   * ⚠ The page's, never the project's — see the module note.
   */
  open: string | null;
  /** Whatever the model refused, in its own words. */
  problem?: string | undefined;
  /**
   * ⛔ **The drum rows folded SHUT**, by `pattern:track` — TASK-387B. ⚠ A drum
   * row opens out by default (*"one step row per sound"*, clicked right there);
   * folding is the page's, never committed.
   */
  folded: readonly string[];
  /**
   * ⛔ **Which sound's velocities the lane shows** — a row's track and the
   * sound's pitch, or `null` for none. The page's, like the grid's.
   */
  velocityOf: { readonly track: string; readonly pitch: number } | null;
}

export const usePatternRack = create<PatternRackStore>(() => ({
  view: null,
  open: null,
  folded: [],
  velocityOf: null,
}));

/**
 * ⛔ **Which read of the rack is the newest** — TASK-387B. ▶ A read names the
 * open pattern now, so a read for the OLD one answering after another was
 * opened would draw the old pattern's steps under the new one's name.
 */
let newestRead = 0;

/**
 * ⛔⛔ **THE MODEL'S OWN BOUNDS, FOR THE ONE CASE NOTHING CAN BE ASKED.**
 *
 * ▶ `refreshPatternRack` below fills a view when there is no backend. It used
 * to report `maxPatterns: 0` and `maxRows: 0` — and the panel disables *New
 * pattern* on `patterns.length >= maxPatterns`, so `0 >= 0` left the button
 * **permanently disabled**. A producer pressing it saw nothing happen, with
 * nothing anywhere reporting a fault.
 *
 * ⚠ Confirmed in the browser, 2026-09-16: `pattern-add` reported
 * `disabled: true`. That is the two places this application is most often looked
 * at — `vite dev` and every Playwright screenshot — which is exactly what the
 * fallback below was written to keep honest.
 *
 * ⛔ **`patternrack.bounds.test.ts` reads these out of
 * `crates/wavelyne-project/src/pattern.rs`**, so the two cannot drift.
 */
export const MAX_PATTERNS = 512;

/** The model's row bound. See {@link MAX_PATTERNS}. */
export const MAX_ROWS = 512;

/**
 * ⛔ **Reads the rack back from the model.**
 *
 * ⚠ **The open pattern is kept if it still exists and dropped if it does not.**
 * A selection pointing at a rack somebody else deleted would leave the panel
 * drawing an empty body with a name in its header — which reads as a pattern
 * with no rows rather than as one that is gone.
 *
 * ⛔⛔ **…and a read that opened ANOTHER pattern reads again, naming it** —
 * R5C-1, M3's closeout round five (2026-10-31). ▶ Only the pattern a read names
 * carries its steps (`patternrack::view`). The first read names none, and one
 * after the open pattern was removed, or another project opened, names one that
 * is gone — so the pattern opened in its place was drawn with no steps at all,
 * and stayed so until something else read the rack. ⚠ The second read is a read
 * like any other: it takes a ticket, and a newer one drops it.
 */
export async function refreshPatternRack(): Promise<void> {
  // ⛔⛔ **NO BACKEND IS AN ANSWER, NOT A WAIT.** ▶ Outside Tauri nothing will
  // ever answer `pattern_rack`, so leaving `view` at `null` parks the panel on
  // *"Reading the patterns…"* for the life of the page — a picture of nothing
  // that looks like it is working, which is exactly what `DeviceFace`'s header
  // forbids. ⚠ Found by the documentation screenshots: the shot drifted 6.7 %
  // run to run because whether that text had painted yet was a RACE.
  if (!hasBackend()) {
    usePatternRack.setState({
      view: {
        patterns: [],
        tracks: [],
        maxRows: MAX_ROWS,
        maxPatterns: MAX_PATTERNS,
        ppq: 960,
      },
      open: null,
    });
    return;
  }
  // ⚠ Twice at most: the second read names a pattern the first one found, so
  // only a pattern removed between the two could send it round again.
  for (let round = 0; round < 2; round += 1) {
    newestRead += 1;
    const ticket = newestRead;
    const named = usePatternRack.getState().open;
    const view = await callBackend<PatternRackView>('pattern_rack', { open: named });
    if (view === undefined || ticket !== newestRead) return;
    const { open } = usePatternRack.getState();
    const stillThere = open !== null && view.patterns.some((one) => one.id === open);
    const opened = stillThere ? open : (view.patterns[0]?.id ?? null);
    usePatternRack.setState({ view, open: opened });
    if (opened === null || opened === named) return;
  }
}

/**
 * ⛔ **Who hears the producer open a pattern** — the Pattern / Song switch's
 * follow (`state/listening.ts`), registered here so this module never imports
 * that one (it imports this).
 */
const openers = new Set<(id: string | null) => void>();

/**
 * ⛔ Hears every pattern the PRODUCER opens ([[openPattern]]), never a read's
 * fallback; answers the function that stops it.
 */
export function onPatternOpened(listener: (id: string | null) => void): () => void {
  openers.add(listener);
  return () => {
    openers.delete(listener);
  };
}

/**
 * Shows a pattern, read again (TASK-387B): only the open pattern's rows carry
 * their steps. ⚠ A selection; nothing is committed — and nothing follows it:
 * this is the rack showing what is already so (the pattern that loops, R6C-1).
 */
export function showPattern(id: string | null): void {
  usePatternRack.setState({ open: id });
  void refreshPatternRack();
}

/**
 * ⛔⛔ **The producer opens a pattern** — shown ([[showPattern]]), and said to
 * whoever follows it ([[onPatternOpened]]).
 *
 * ⛔ **Only this is a producer's open** — R6C-1, M3's closeout round six
 * (2026-10-31). ▶ The switch followed every change of `open`, a read's own
 * fallback to the first pattern included, so a rack opening in a window of its
 * own switched the loop to pattern one while pattern three played.
 */
export function openPattern(id: string | null): void {
  showPattern(id);
  for (const opened of [...openers]) opened(id);
}

/**
 * ⛔⛔ **THE ONLY WAY THIS PANEL CHANGES ANYTHING.**
 *
 * Answers `true` when the model took it. ⚠ A refusal is kept as `problem` and
 * shown, because every one of them is a sentence a producer can act on — *"that
 * track is already a row of this pattern"* is not an error, it is an answer.
 */
export async function editPatternRack(edit: PatternRackEdit): Promise<boolean> {
  // ⛔⛔ **NO BACKEND IS NOT A SUCCESS.** ▶ This function once cleared
  // `problem`, absorbed `undefined` and answered **`true`** — telling a caller an
  // edit landed when nothing left the page. Found by `/simplify`, 2026-09-16;
  // `commitSeam` now carries that rule for every caller of this shape.
  const landed = await commitSeam('pattern_rack_edit', { edit }, refusePatternRack);
  if (!landed) return false;
  await refreshPatternRack();
  return true;
}

/**
 * ⚠ **One function, not an arrow per call**, because `commitSeam` keeps its
 * ordering per `refuse` — a stale success cannot wipe a later refusal.
 */
function refusePatternRack(problem: string | undefined): void {
  usePatternRack.setState({ problem });
}

/**
 * ⛔⛔ **MAKES A PATTERN AND OPENS IT**, which is the whole gesture.
 *
 * ▶ Owner, 2026-09-19: *New pattern* **"looks like it does nothing"**. It did
 * not. `addPattern` commits, and then {@link refreshPatternRack} keeps the
 * pattern that was already open — because it still exists, which is exactly
 * the condition that rule tests for. So the body of the panel did not change
 * and the only evidence a producer got was one more entry in a closed
 * dropdown. ⚠ The edit was never the broken half; the **selection** was.
 *
 * ⛔ **The new pattern is found by difference, not by position.** ▶ Taking
 * `patterns.at(-1)` would be a second, unstated claim about the order the
 * model returns patterns in — true today, uncommitted to anywhere, and silent
 * when it stops being true. The set difference asks the only question that
 * matters: which one is here now that was not here before.
 *
 * ⚠ **A refusal opens nothing.** The bound is real — `MAX_PATTERNS` — and a
 * producer who has hit it gets the model's sentence, not a moved selection.
 */
export async function addPattern(name: string): Promise<boolean> {
  const { open, view } = usePatternRack.getState();
  const before = new Set((view?.patterns ?? []).map((one) => one.id));
  // ⛔ TASK-387B: FL's rack is one set of channels, so a new pattern takes the
  // OPEN one's rows (each with a fresh part, at its length and grid).
  const edit: PatternRackEdit =
    open === null ? { kind: 'addPattern', name } : { kind: 'addPattern', name, like: open };
  if (!(await editPatternRack(edit))) return false;
  const made = (usePatternRack.getState().view?.patterns ?? []).find((one) => !before.has(one.id));
  // ⚠ `undefined` cannot happen against a model that took the edit, and it is
  // not worth a throw: the pattern exists either way and the chooser lists it.
  if (made !== undefined) openPattern(made.id);
  return true;
}

/**
 * ⚠ **There is deliberately no `forgetProblem`.** ▶ It was written and had ZERO
 * callers — the signature defect of this codebase, committed by the person
 * writing the note warning about it. A refusal is cleared by the next successful
 * edit, which is the only moment it stops being true.
 */

/** ⛔ The key a drum row's fold is kept under. */
export function foldKey(pattern: string, track: string): string {
  return `${pattern}:${track}`;
}

/** ⛔ Folds a drum row shut, or opens it out again — TASK-387B. The page's. */
export function toggleFold(pattern: string, track: string): void {
  const key = foldKey(pattern, track);
  usePatternRack.setState(({ folded }) => ({
    folded: folded.includes(key) ? folded.filter((each) => each !== key) : [...folded, key],
  }));
}

/** ⛔ Shows one sound's velocities in the lane, or none. */
export function showVelocities(
  of: { readonly track: string; readonly pitch: number } | null,
): void {
  usePatternRack.setState({ velocityOf: of });
}

/** What a step gesture changes: notes to add, ids to take away, velocities. */
export interface StepChange {
  readonly add?: readonly NewNote[];
  readonly remove?: readonly string[];
  readonly velocities?: readonly NoteVelocity[];
}

/**
 * ⛔⛔ **STEPS, THROUGH THE RACK'S ONE DOOR** — TASK-387B: one click, one drag,
 * one velocity sweep is ONE edit and one press of undo.
 *
 * ⛔ **And a step switched on plays its sound** (owner's call, 2026-10-31, as
 * FL's does): the first new note, through the row's track, once the model has
 * it — `editor::audition_part`, the roll's own audition. ⚠ **Never while the
 * transport runs**: a step heard over the song is a second copy of a note the
 * song is about to play (or a stray one over a take), so a step drawn into a
 * playing pattern is heard when the playhead reaches it, and only then.
 */
export async function editSteps(
  pattern: string,
  track: string,
  change: StepChange,
): Promise<boolean> {
  const add = [...(change.add ?? [])];
  const had = new Set(rowOf(pattern, track)?.steps?.notes.map((note) => note.id) ?? []);
  const landed = await editPatternRack({
    kind: 'steps',
    pattern,
    track,
    add,
    remove: [...(change.remove ?? [])],
    velocities: [...(change.velocities ?? [])],
  });
  const first = add[0];
  if (landed && first !== undefined) soundStep(pattern, track, first, had);
  return landed;
}

/** One row of one pattern, as last read. */
function rowOf(pattern: string, track: string) {
  return usePatternRack
    .getState()
    .view?.patterns.find((one) => one.id === pattern)
    ?.rows.find((row) => row.track === track);
}

/**
 * ⛔ **The step just switched on, heard** — see [[editSteps]]. ⚠ Found by
 * difference against the notes the row had, at the tick it was drawn on: its
 * pitch may have been moved into key by the scale lock.
 */
function soundStep(pattern: string, track: string, drawn: NewNote, had: ReadonlySet<string>): void {
  const transport = playheadNow();
  if (transport !== null && transport.state !== 'stopped') return;
  const row = rowOf(pattern, track);
  const source = row?.source ?? null;
  const fresh = row?.steps?.notes.find(
    (note) => !had.has(note.id) && note.startTick === drawn.startTick,
  );
  if (source === null || fresh === undefined) return;
  sound({ source, track }, fresh.id);
}

/** ⚠ Test seam — the same shape every other store here carries. */
export function resetPatternRackForTest(): void {
  newestRead += 1;
  usePatternRack.setState({
    view: null,
    open: null,
    problem: undefined,
    folded: [],
    velocityOf: null,
  });
}
