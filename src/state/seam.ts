/**
 * ⛔ **What the seam hands back, and the three stores it lands in.**
 *
 * # Why the stores are declared here rather than beside their actions
 *
 * ⚠ **Because one answer updates all three.** Owner's requirement, 2026-08-26:
 * pressing a button has to feel instantaneous. Every gesture in the arrangement
 * or the mixer can change the project's dirty state and undo label, the rack (a
 * solo press changes `audible` on every strip) and the arrangement itself — and
 * asking for those one at a time meant three sequential IPC hops before
 * anything visibly moved. So the commands answer with a whole
 * [[SeamState]] and [[absorb]] takes it apart.
 *
 * ⛔ **And declaring them here is what keeps the module graph acyclic.** With
 * the stores in `project.ts`, `mixer.ts` and `arrangement.ts`, a shared
 * `absorb` has to import all three *and* be imported by two of them. That cycle
 * happens to work under ES modules — the calls are at call time, not at module
 * init — and it is exactly the kind of thing that stops working after an
 * unrelated refactor, in a way whose error message names neither file. One
 * module that imports nothing from the three, and three that import it, has no
 * such edge.
 *
 * ⚠ The *actions* stay where they belong: `project.ts` owns Save and Undo,
 * `mixer.ts` owns the rack's gestures, `arrangement.ts` owns the timeline's.
 * This module owns only the state they all write.
 */

import { create } from 'zustand';

import type { ArrangementClip } from '../bindings/ArrangementClip';
import type { ArrangementView } from '../bindings/ArrangementView';
import type { ChannelStrip } from '../bindings/ChannelStrip';
import type { PatternOutline } from '../bindings/PatternOutline';
import type { Peaks } from '../bindings/Peaks';
import type { ProjectSummary } from '../bindings/ProjectSummary';
import type { RecentProjects } from '../bindings/RecentProjects';
import type { RecoveryOffer } from '../bindings/RecoveryOffer';
import type { Admitted } from '../bindings/Admitted';
import type { SeamState } from '../bindings/SeamState';
import { callBackendResult } from '../lib/backend';
import { pumpOutbox, whenPeerEdits, whenProjectArrives } from './room';
import { SNAP_MODES, type SnapMode } from '../lib/bars';

// ── The project ─────────────────────────────────────────────────────────────

/**
 * ⚠ **A summary, not the model.** A File menu needs a name, a dirty flag and
 * whether undo is available; the arrangement reads tracks and clips separately,
 * because pushing four hundred thousand clips through `invoke` to decide
 * whether to grey out a menu item is exactly the shape `prd.md` § 2.4 warns
 * about for meters.
 */
export interface ProjectStore {
  /** ⚠ `undefined` until the first read answers. Outside Tauri it stays so. */
  readonly summary?: ProjectSummary | undefined;
  /** The recent-projects list, refreshed against the disk on every read. */
  readonly recent: RecentProjects;
  /** ⛔ A crash recovery waiting to be accepted or discarded. */
  readonly recovery?: RecoveryOffer | undefined;
  /**
   * ⛔ The last thing that went wrong, in the producer's words.
   *
   * ⚠ Kept in state rather than thrown, because "this project was saved by a
   * newer Wavelyne" is a **sentence with an action attached** — open it read-only —
   * not a failure to swallow.
   */
  readonly problem?: { readonly message: string; readonly path?: string | undefined } | undefined;
}

export const useProject = create<ProjectStore>(() => ({ recent: { entries: [] } }));

// ── The mixer ───────────────────────────────────────────────────────────────

export interface MixerStore {
  readonly strips: readonly ChannelStrip[];
  /** ⚠ `false` until the first read answers. Outside Tauri it stays false. */
  readonly loaded: boolean;
  /**
   * ⛔ **Which strip is selected** — owner's requirement, TASK-045C.
   *
   * ⚠ A `trackId`, not a channel number, because it is the same selection the
   * arrangement's track headers use. Two selections would be two answers to
   * "which track am I working on".
   */
  readonly selected: string | null;
  /** ⛔ The last refusal, in the producer's words. */
  readonly problem?: string | undefined;
}

export const useMixer = create<MixerStore>(() => ({
  strips: [],
  loaded: false,
  selected: null,
}));

// ── The arrangement ─────────────────────────────────────────────────────────

/** Which gesture the pointer performs on the canvas. */
export const TOOLS = ['pointer', 'blade', 'draw'] as const;
export type Tool = (typeof TOOLS)[number];

export interface ArrangementStore {
  /** ⚠ `undefined` until the first read answers. Outside Tauri it stays so. */
  readonly view?: ArrangementView | undefined;
  /** The clips inside the window that was last fetched. */
  readonly clips: readonly ArrangementClip[];
  /** What span of ticks those clips cover, so a scroll knows when to refetch. */
  readonly window: { readonly from: number; readonly to: number };
  /** Pattern outlines, by source id. ⚠ One per pattern, not one per clip. */
  readonly outlines: Readonly<Record<string, PatternOutline>>;
  /** Waveform peaks, by source id. */
  readonly peaks: Readonly<Record<string, Peaks>>;
  /** Which clips are selected. */
  readonly selection: readonly string[];
  /** How many pixels one tick is worth. */
  readonly pixelsPerTick: number;
  /** The leftmost tick on screen. */
  readonly scrollTicks: number;
  /** How far down the track list is scrolled, in pixels. */
  readonly scrollY: number;
  /** Which grid the arrangement snaps to. */
  readonly snap: SnapMode;
  /** Which gesture the pointer performs. */
  readonly tool: Tool;
  /**
   * ⛔ The last refusal, in the producer's words.
   *
   * ⚠ Kept rather than thrown: *"118.4 minutes in, and a Wavelyne project runs to
   * 120 minutes"* is a sentence with an action attached, and folding it into
   * `undefined` leaves a drag that appears to do nothing.
   */
  readonly problem?: string | undefined;
}

/** What a project opens at — about four bars across a typical panel. */
export const DEFAULT_PIXELS_PER_TICK = 0.05;

export const useArrangement = create<ArrangementStore>(() => ({
  clips: [],
  window: { from: 0, to: 0 },
  outlines: {},
  peaks: {},
  selection: [],
  pixelsPerTick: DEFAULT_PIXELS_PER_TICK,
  scrollTicks: 0,
  scrollY: 0,
  snap: 'adaptive',
  tool: 'pointer',
}));

// ── The one landing ─────────────────────────────────────────────────────────

/**
 * ⛔ **Takes a whole-seam answer apart into the three stores that read it.**
 *
 * ⚠ It clears the mixer's and the arrangement's `problem` slots, because this
 * only ever runs on an answer that succeeded — leaving the previous refusal on
 * screen through the next successful action makes it look like a permanent
 * fault. Those two are transient: a sentence about the gesture just refused.
 *
 * ⛔ **`useProject.problem` is deliberately NOT cleared here, and that is the
 * whole point of the exception.** It is not a transient refusal — it is a
 * sentence **with an action attached**. *"That project was saved by a newer
 * Wavelyne"* is rendered with the `problem-read-only` button beside it, and that
 * button is the **only** route to `openReadOnly`. Clearing it from here meant
 * any unrelated success took the offer away: opening the Mixer panel calls
 * `refreshMixer`, which lands here, which wiped the banner and the only way to
 * open the file. ⚠ Found by the Phase Gate 4 code review, and reachable the
 * moment every mixer command started answering with a `SeamState`.
 *
 * ⚠ The project's own refusal is cleared by the thing that raised it — a
 * successful `post` in `state/project.ts` — which is the only code that knows
 * the producer has moved on from it.
 */
/**
 * ⚠ **Whether a reply really is a `SeamState`.**
 *
 * A predicate rather than a check of the two fields whose absence happened to
 * throw: `summary` is propagated unchecked otherwise, and the next field
 * `absorb` learns to read would be unguarded again.
 */
export function isSeamState(value: unknown): value is SeamState {
  if (typeof value !== 'object' || value === null) return false;
  const shape = value as Partial<SeamState>;
  //  `!= null`, not `!== undefined`: a `mixer: null` would pass the looser
  // test and then throw on `.strips` — the exact TypeError this predicate
  // exists to prevent. Rust cannot serialise null for that field today, which
  // is precisely why it would go unnoticed if it ever could.
  return (
    shape.summary != null &&
    shape.mixer != null &&
    Array.isArray(shape.mixer.strips) &&
    shape.arrangement != null &&
    // ⚠ **The serial counts.** Without it a reply that had none would compare
    // `undefined <= newest` as `false` and be absorbed every time, which is the
    // ordering guard silently doing nothing.
    typeof shape.serial === 'number'
  );
}

/**
 * ⛔ **What "this window has absorbed nothing" is.**
 *
 * ⛔ **Not zero.** The serial counts EDITS, so a session nobody has edited
 * answers with serial `0` — and a guard of `serial <= 0` drops it, which means
 * the arrangement never loads at all on a fresh project. ⚠ Found by driving
 * the shipped binary at Phase Gate 5: every window came up with six empty
 * regions and no explanation.
 */
const NOTHING_YET = -1;

/**
 * ⛔ **The newest answer this window has taken.**
 *
 * ⛔ **Because an answer arrives by two paths.** The reply to a gesture this
 * window made, and a re-read prompted by the seam counter moving in another
 * window's edit. A window that took a stale one last would draw a fader back
 * where it used to be. ⚠ Module scope: nothing renders it.
 */
let newest = NOTHING_YET;

/** ⛔ What serial this window has absorbed, so it can tell when it is behind. */
export function seamSerial(): number {
  return newest;
}

/** ⚠ Tests only. */
export function resetSeamForTest(): void {
  newest = NOTHING_YET;
}

export function absorb(state: SeamState | undefined, local = true): void {
  // ⛔⛔ **THE ROOM HEARS ABOUT A LOCAL EDIT BEFORE ANY EARLY RETURN** —
  // TASK-106.
  //
  // ⚠ **It used to be at the bottom of this function**, below three of them —
  // including the `serial <= newest` stale-answer check. So whether a producer's
  // gesture reached the room depended on a *redraw ordering* test that has
  // nothing to do with the operation: an out-of-order reply left that gesture in
  // the queue until some later, unrelated absorb, and if they stopped editing it
  // was never sent at all.
  //
  // ⚠ **`local` is false when a PEER's operation brought us here.** `Session::admit`
  // never queues anything, so the outbox is known empty on that path and the
  // pump would be one wasted IPC — on the UI thread — per inbound message.
  if (local) void pumpOutbox();
  if (state === undefined) return;
  // ⛔ **A reply of the wrong shape must not take the window down — and must
  // not be silent either.** Fourteen commands answer with a `SeamState` and this
  // reads three fields out of it. A command that answered with something else —
  // the exact bug Phase Gate 4 found four times, where `project_undo` sent a
  // bare `ProjectSummary` — threw a `TypeError` HERE, in an un-awaited promise,
  // so the press did nothing, the next state update never ran, and **nothing
  // said why**. ⚠ Bailing alone would fix only half of that: the press would
  // still do nothing and still say nothing. So the stores that would have been
  // updated are told, through the `problem` each of them already carries.
  if (!isSeamState(state)) {
    const problem = 'Wavelyne could not read the answer to that. Nothing has changed.';
    useMixer.setState({ problem });
    useArrangement.setState({ problem });
    return;
  }
  // ⛔ **An answer older than one already taken is DROPPED.** See [[newest]].
  // ⚠ After the shape check, not before: a malformed reply must still reach
  // the `problem` above, and a malformed one has no serial to compare.
  if (state.serial <= newest) return;
  newest = state.serial;
  useProject.setState({ summary: state.summary });
  useMixer.setState({ strips: state.mixer.strips, loaded: true, problem: undefined });
  useArrangement.setState({
    view: state.arrangement,
    problem: undefined,
    // ⛔⛔ **THE SNAP GRID COMES FROM THE PROJECT, NOT FROM THIS STORE'S
    // DEFAULT.**
    //
    // ▶ Wiring review, 2026-09-17. The `<select>` in `Arrangement.tsx` wrote
    // `useArrangement.snap` and **nothing else**: `ProjectSettings::snap_ticks`
    // had zero readers anywhere, so a producer's grid choice reverted to
    // *Adaptive* on every restart and differed between the main window and each
    // detached one, which each hold their own store.
    //
    // ⚠ **Read on every absorb**, which is what makes it survive a peer's
    // edit and a session rewind as well as a restart — the project is the one
    // answer and this store follows it.
    //
    // ⛔ **Read through `unknown`, not off a typed field.** `isSeamState`
    // checks the top three keys and no deeper, so an answer that satisfied it
    // with an arrangement carrying no `settings` is reachable — from a Rust
    // build older or newer than this page, or from the shape
    // `across.test.ts` deliberately feeds it. ⚠ Reading `.settings.snap`
    // directly threw a `TypeError` **inside an un-awaited promise**, which is
    // the exact Phase Gate 4 defect the note above this function records: the
    // press does nothing and nothing says why.
    snap: snapModeOf((state.arrangement as { settings?: { snap?: unknown } }).settings?.snap),
  });
}

/**
 * ⛔ **A stored snap token, as a mode this product knows.**
 *
 * ⚠ Anything unrecognised is `adaptive`: an empty string from a project
 * written before the field existed, a token from a newer version, a hand-edited
 * `.wavelyne`. ⛔ Adaptive is never *wrong* — only unasked-for — which is the
 * right failure for a grid, and a picker with nothing selected is not.
 */
function snapModeOf(token: unknown): SnapMode {
  return typeof token === 'string' && (SNAP_MODES as readonly string[]).includes(token)
    ? (token as SnapMode)
    : 'adaptive';
}

/**
 * ⛔⛔ **A PROJECT ARRIVED FROM A PEER, AND THE WHOLE WINDOW REDRAWS** —
 * TASK-106A.
 *
 * ⚠ **`local: false`**, like an inbound operation: nothing of this machine's is
 * waiting to go out, so the outbox must not be pumped for it.
 */
whenProjectArrives((state) => {
  absorb(state, false);
});

/**
 * ⛔⛔ **A PEER'S OPERATION, APPLIED** — TASK-106.
 *
 * ⚠ **Registered rather than imported the other way**, so `state/room.ts` does
 * not have to know what a `SeamState` is and the two modules stay a straight
 * line instead of a cycle.
 *
 * ⛔ **The raw string is passed straight through.** Nothing on this side reads
 * an operation: `sync_admit` hands it to `wavelyne_project::sync`, which bounds it,
 * orders it against everything already applied, and keeps the peer's own author
 * id — which is what leaves it out of this producer's `Ctrl+Z`.
 *
 * ⛔⛔ **AND `from` GOES WITH IT** — TASK-112A. ▶ It is the peer id of the data
 * channel the bytes arrived on, which `Envelope::route` guarantees for a
 * non-relayable kind. ⚠ Rust binds it to the operation's declared `AuthorId`
 * first-writer-wins and refuses any later disagreement, which is what stops a
 * peer stamping a third party's author on an operation to write inside their
 * Takeover grant. **This side does not check anything** — a check here would be
 * a second, looser opinion than the one that is enforced.
 */
whenPeerEdits(async (from, raw) => {
  const answer = await callBackendResult<Admitted>('sync_admit', { raw, from });
  // ⚠ The command itself could not be reached. Not the peer's doing.
  if (answer.error !== undefined || answer.value === undefined) return null;

  // ⛔⛔ **ONLY `refused` IS A STRIKE, AND THAT DISTINCTION IS THE WHOLE POINT
  // OF THIS SHAPE.**
  //
  // ⚠ **This used to return every error**, and three of them disconnects a
  // peer. ▶ But `ApplyError` is *this machine's own model saying no* — and
  // until TASK-106A a joiner holds a different project, so **every** operation
  // from them fails `NoSuchTarget`. The peer was dropped on their third edit,
  // silently, and the roster just lost a member. `failed` is that case and it
  // blames nobody.
  if (answer.value.failed !== null) return null;
  if (answer.value.refused !== null) return answer.value.refused;

  // ⚠ **A missing state is not a failure.** A superseded operation is ordinary
  // traffic: something newer had already written to one of its targets.
  absorb(answer.value.state ?? undefined, false);
  return null;
});
