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
import { shallow } from 'zustand/shallow';

import type { ArrangementClip } from '../bindings/ArrangementClip';
import type { ArrangementView } from '../bindings/ArrangementView';
import type { ChannelStrip } from '../bindings/ChannelStrip';
import type { CompanionReport } from '../bindings/CompanionReport';
import type { PatternOutline } from '../bindings/PatternOutline';
import type { Peaks } from '../bindings/Peaks';
import type { ProjectSummary } from '../bindings/ProjectSummary';
import type { RecentProjects } from '../bindings/RecentProjects';
import type { RecoveryOffer } from '../bindings/RecoveryOffer';
import type { SeamState } from '../bindings/SeamState';
import { pumpOutbox } from './room';
import { SNAP_MODES, type SnapMode } from '../lib/bars';
import { coalesced } from '../lib/coalesced';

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
  /**
   * ⛔ **What the last companion export kept back or wrote anyway** — 425.2 (CR10), for the line
   * beside the export bar. ⚠ `null` once dismissed, and from the next press on.
   */
  readonly companion: CompanionReport | null;
}

export const useProject = create<ProjectStore>(() => ({
  recent: { entries: [] },
  companion: null,
}));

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

/**
 * Which gesture the pointer performs on the canvas.
 *
 * ⛔ `paint`, `erase`, `mute` and `slip` joined at TASK-437O/437Q (FL Studio's
 * playlist tools, by function): paint the picker's entry, take clips away, mute
 * them, slide a clip's content. ⚠ Appended, so the first three keep their order. ⛔ `audition`
 * joined at TASK-437S: FL's playback tool, a pressed clip heard alone.
 */
export const TOOLS = [
  'pointer',
  'blade',
  'draw',
  'paint',
  'erase',
  'mute',
  'slip',
  'audition',
] as const;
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

/**
 * ⛔⛔ **WHICH CLIPS THE NEWEST ANSWER WAS ABOUT** — TASK-368A. See
 * `ArrangementView.clipRevision`.
 *
 * ⚠ Module scope, beside [[newest]], and NOT read off the store's view: Session
 * Rewind puts a replay's view in the store without absorbing it, and the clips
 * this window holds are the live project's whatever that view says. ⚠
 * `undefined` until an answer carrying one is absorbed, and after one that
 * carried none — see the foot of [[absorb]].
 */
let clipRevision: string | undefined;

/** ⛔ The clip revision this window has absorbed — see [[clipRevision]]. */
export function seamClipRevision(): string | undefined {
  return clipRevision;
}

/** ⚠ Tests only. */
export function resetSeamForTest(): void {
  newest = NOTHING_YET;
  clipRevision = undefined;
  // ⚠ And the follow, or one a test left pending swallows the next test's.
  followAll.reset();
}

/**
 * ⛔ **Takes a whole-seam answer apart into the three stores that read it.**
 *
 * ⛔⛔ **IT CLEARS NO REFUSAL** — code review, 2026-09-24. It used to clear the
 * mixer's and the arrangement's `problem` on every newer answer, which made the
 * rule for those two *"anything newer landed"* — a peer's edit, another
 * window's, the answer to a press sent BEFORE the refused one. None of those is
 * this producer's gesture succeeding, and each wiped the sentence about the one
 * that failed. ▶ A refusal is now cleared by `commitSeam` alone, when a gesture
 * on the same surface sent after it lands — see `state/commit.ts`.
 *
 * ⛔ **`useProject.problem` was never cleared here either, and that was the
 * first exception.** It is not a transient refusal — it is a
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
  // ⛔⛔ **A PEER MOVED THE PROJECT UNDER THIS WINDOW — the open editors and
  // device panel follow** — IT1/CRA1/CRA9, 2026-09-24. ⚠ Only for `local:
  // false`: this window's own gestures re-read what they changed themselves,
  // and a device panel read per fader move is the freeze of 2026-09-06. Undo,
  // redo and the arrangement's edits say so explicitly — see
  // [[projectMovedUnder]].
  //
  // ⚠ The clip window is fetched at the foot of this function — when the
  // answer's clip revision moved, and never for the serial alone.
  if (!local) projectMovedUnder();
  useProject.setState({
    summary: state.summary,
    // ⛔⛔ **THE CRASH OFFER RIDES THE SUMMARY** — CRPA1, RC review of
    // 2026-09-24. ▶ It was read only when the File menu MOUNTED, so a project
    // opened afterwards — from the menu, a recent row, a double-click — never
    // showed its journal's work, and the next Save deleted the journal. ⚠ Every
    // door that replaces the project answers with a summary, so whichever one
    // was taken, the offer arrives with it; an answered one arrives as absent.
    recovery: state.summary.recovery ?? undefined,
  });
  useMixer.setState({
    strips: shareStrips(useMixer.getState().strips, state.mixer.strips),
    loaded: true,
  });
  useArrangement.setState({
    view: state.arrangement,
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
  // ⛔⛔ **THE CLIPS UNDER THIS ANSWER MOVED, SO THE WINDOW IS FETCHED** —
  // TASK-368A, M1's reviews of 2026-10-28.
  //
  // ▶ The answer carries the tracks and not the clips, and `state/windows.ts`
  // re-reads only when the snapshot's serial is AHEAD of this window — so a
  // command that answered within a frame left its own clips drawn as they
  // were, and every door had to remember to fetch them. Eleven did by M1; the
  // audio editor, the piano roll and a landed take did not. ⛔ Asked HERE, of
  // every answer this window takes, so a door that forgets cannot exist.
  //
  // ⚠ **The revision, never the serial.** A fader move moves the serial on
  // every frame and the revision not at all, and a clip read per fader frame
  // is the cost the window exists to avoid. ⚠ Last, so the read sees the
  // tracks this answer brought.
  //
  // ⚠ **An answer with no revision says nothing either way** — a build older
  // than the field. It is left to the door that sent it (`arrangement.ts`'s
  // `projectChanged` reads the clips when there is no revision to trust), and
  // the one held from before is let go: what it vouched for may not be what
  // this answer stands on.
  const revision = state.arrangement.clipRevision;
  if (revision === undefined) {
    clipRevision = undefined;
  } else if (revision !== clipRevision) {
    clipRevision = revision;
    for (const follow of clipFollowers) follow();
  }
}

/**
 * ⛔ **What fetches the clips when the clip revision moves** — the arrangement's
 * clip window. ⚠ Module scope: nothing renders it.
 */
const clipFollowers = new Set<() => void>();

/**
 * ⛔⛔ **REGISTERS WHAT FETCHES THE CLIPS WHEN AN ANSWER'S REVISION MOVES** —
 * TASK-368A.
 *
 * ⚠ **Registered, the way [[whenProjectMovesUnder]] is**, because the clip
 * window lives in `state/arrangement.ts`, which imports this module: importing
 * it back would be the cycle this module's header exists to avoid. Returns the
 * unregister.
 */
export function whenClipsMove(follow: () => void): () => void {
  clipFollowers.add(follow);
  return () => {
    clipFollowers.delete(follow);
  };
}

/**
 * ⛔ **What re-reads itself when the project moves under this window** — the
 * open editors, the open device panel. ⚠ Module scope: nothing renders it.
 */
const followers = new Set<() => Promise<void>>();

/**
 * ⛔⛔ **REGISTERS SOMETHING THAT FOLLOWS THE PROJECT** — IT1, 2026-09-24.
 *
 * ▶ `refreshOpenEditors` and `refreshOpenDevicePanel` must run on every path
 * that changes the project without going through their own doors — and they
 * cannot be imported here: both reach this module back through `commit.ts`, a
 * cycle. ⚠ **Registered, the way `whenPeerEdits` is**, by `state/windows.ts`,
 * which every window runs. Returns the unregister.
 */
export function whenProjectMovesUnder(follow: () => Promise<void>): () => void {
  followers.add(follow);
  return () => {
    followers.delete(follow);
  };
}

/** ⚠ Never rejects: `allSettled` folds every follower's failure into a value. */
const followAll = coalesced(async () => {
  await Promise.allSettled([...followers].map((follow) => follow()));
});

/**
 * ⛔ **The project changed by a path this window's editors did not take** — a
 * peer, an undo or redo, an open, an arrangement edit. ⚠ Called by [[absorb]]
 * for a peer's answer and by `arrangement.ts`'s `projectChanged` for this
 * window's own. ⚠ The clip window is not this: [[absorb]] fetches it whenever
 * an answer's clip revision moves, whoever's answer it is.
 *
 * ⚠ **Coalesced**: one round of re-reads in flight at a time, and at most one
 * more owed after it — a burst of peer operations must not become a burst of
 * editor reads.
 */
export function projectMovedUnder(): void {
  void followAll.run();
}

/**
 * ⚠ **The strips an answer did not change keep the objects already held.**
 *
 * Every answer is a whole rack rebuilt in Rust, so every strip arrives as a new
 * object — and a `ChannelStrip` selecting its own strip out of the array would
 * re-render on every fader move anywhere in the session. ⚠ **What lands is the
 * same data either way**: an object is reused only when it has the same fields
 * as the fresh one and every one is `Object.is` to it, and the held array is
 * kept only when every strip in it was.
 */
function shareStrips(
  held: readonly ChannelStrip[],
  fresh: readonly ChannelStrip[],
): readonly ChannelStrip[] {
  let changed = held.length !== fresh.length;
  const shared = fresh.map((strip, at) => {
    const before = held[at];
    // ⚠ `shallow` is enough: a `ChannelStrip` is flat, every field a primitive
    // or `null`.
    if (before !== undefined && shallow(before, strip)) return before;
    changed = true;
    return strip;
  });
  return changed ? shared : held;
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
