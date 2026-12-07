/**
 * ⛔⛔ **THE PATTERN / SONG SWITCH** — TASK-387C, FL Studio's PAT/SONG (the
 * follow-on the owner's TASK-387B asks for, 2026-10-31).
 *
 * ▶ *"A Pattern / Song switch beside the transport. In Pattern mode, Play loops
 * the open pattern … The arrangement isn't touched. … Song mode is today's
 * transport."* The engine does the playing: `transport_listen` throws the
 * switch in Rust (`wavelyne_app::patternplay`), and Play, Stop and the space
 * bar go on doing exactly what they did — over the pattern's loop instead of the
 * song.
 *
 * # ⛔ The switch is the ENGINE's, read back — never this page's opinion
 *
 * ⚠ **Remembered for the session, in Rust**: a reloaded window, a detached one,
 * an undo or another project opened all find it where it was left, and each
 * window reads it as it opens ([[refreshListening]]). ⛔ Nothing about it is
 * committed: undo, the room and the save never see it.
 *
 * # ⛔⛔ Every window that draws it keeps up with it — R5C-2
 *
 * ▶ M3's closeout round five (2026-10-31): the switch was read, and the open
 * pattern followed, only by the transport bar's switch — and a Pattern Rack in a
 * window of its own (`PanelWindow` → `contentFor('patterns')`) mounts no
 * transport bar. It drew no playhead, another pattern opened in it looped
 * nothing new, and a press in the main window sent a pattern that window had
 * not shown for a while. ⚠ So the rack and the switch both start ONE watcher
 * per window ([[useListeningSwitch]]): it reads the switch as they open, again
 * whenever the project moves, and whenever ANY window throws it — the meter
 * snapshot's `listen` counter, which `transport_listen` moves (a Tauri event
 * would need a capability this product does not grant; see `lib/backend.ts`).
 *
 * # ⚠ Which pattern
 *
 * The rack's open one (`state/patternrack.ts`), sent with the switch and again
 * whenever the producer opens another while the switch says *Pattern*
 * ([[followOpenPattern]]) — FL's rack, where the pattern you look at is the one
 * that plays. ⛔ And the other way round as a rack opens (R6C-1): it shows the
 * pattern that loops ([[showLooping]]) — a window opening is nobody's choice.
 */

import { useEffect } from 'react';
import { create } from 'zustand';

import type { ListeningState } from '../bindings/ListeningState';
import { callBackend, callBackendResult } from '../lib/backend';
import type { MeterSnapshot } from '../lib/meterBridge';

import { SUBTICKS_PER_TICK } from './arrangement';
import { onSnapshot } from './meters';
import { isPanelAwake } from './panels';
import { markPass } from './passmark';
import { onPatternOpened, refreshPatternRack, showPattern, usePatternRack } from './patternrack';
import { useProject } from './seam';

/** What Play plays. */
export type ListenMode = 'song' | 'pattern';

interface ListeningStore {
  /** ⛔ The side the switch is on, as Rust last answered. */
  readonly mode: ListenMode;
  /** ⛔ The pattern Play loops, in pattern mode — the one the rack draws its playhead in. */
  readonly pattern: string | null;
  /** ⛔ What the switch refused, in Rust's words — a take being written, say. */
  readonly problem: string | null;
  /**
   * ⛔ **The side the newest press asked for, while a switch is out** — `null`
   * when none is (R5C-10). ⚠ What a press is measured against, so the last one
   * wins; what is DRAWN stays Rust's answer.
   */
  readonly asked: ListenMode | null;
}

export const useListening = create<ListeningStore>(() => ({
  mode: 'song',
  pattern: null,
  problem: null,
  asked: null,
}));

/** ⚠ Narrowed, never cast: anything but `pattern` is the song. */
function absorb(state: ListeningState): void {
  useListening.setState({
    mode: state.mode === 'pattern' ? 'pattern' : 'song',
    pattern: state.pattern,
  });
}

/**
 * ⚠ **How many refusals have been said** — so a read asked BEFORE a refusal,
 * answering after it, does not take it down (R5C-10).
 */
let refusals = 0;

/**
 * ⛔ **Reads the switch back from Rust** — what makes it *"remembered for the
 * session"* in every window. ⚠ No backend leaves the song, which is what Play
 * does with nothing behind it.
 *
 * ⛔ **And a refusal goes with it** — R5C-10, M3's closeout round five
 * (2026-10-31). ▶ It was cleared only by a switch that took, so *"Finish the
 * take first"* stayed up long after the take was finished. ⚠ A read says where
 * the switch is NOW; a refusal said after the read was asked stays.
 */
export async function refreshListening(): Promise<void> {
  const before = refusals;
  const state = await callBackend<ListeningState>('transport_listening');
  if (state === undefined) return;
  absorb(state);
  if (refusals === before) useListening.setState({ problem: null });
}

/**
 * ⚠ **Which press is the newest**, and the presses still to send, one after
 * another (R5C-10).
 */
let newestPress = 0;
let pressing: Promise<unknown> = Promise.resolve();

/**
 * ⛔⛔ **THROWS THE SWITCH.** Answers `true` when Rust took it.
 *
 * ⚠ *Pattern* names the rack's open pattern — read first when this window has
 * not read the rack yet, so the switch is never thrown onto nothing. ⛔ A
 * refusal is kept and shown: *"finish the take first"* is a sentence a producer
 * can act on, and a switch that silently does not move is a dead control.
 *
 * ⚠ **The playhead moved** — to the pattern's start, or back where the song
 * was — so the space bar's return point moves with it (`passmark.ts`): a `Space`
 * after the switch must not throw the playhead back to a place on the other
 * timeline.
 *
 * ⛔⛔ **THE LAST PRESS WINS** — R5C-10. ▶ A press was compared with the side
 * Rust last answered, so *Song* pressed while a *Pattern* switch was still out
 * was dropped as "already on". ⚠ Presses go one after another, in order, and a
 * press overtaken before its turn is not sent at all: only the newest moves the
 * playhead.
 */
export function listenTo(mode: ListenMode): Promise<boolean> {
  newestPress += 1;
  const press = newestPress;
  useListening.setState({ asked: mode });
  const turn = pressing.then(() => (press === newestPress ? throwSwitch(mode) : false));
  pressing = turn.catch(() => false);
  return turn.finally(() => {
    if (press === newestPress) useListening.setState({ asked: null });
  });
}

/** One press, sent — see [[listenTo]]. */
async function throwSwitch(mode: ListenMode): Promise<boolean> {
  let pattern: string | null = null;
  if (mode === 'pattern') {
    if (usePatternRack.getState().view === null) await refreshPatternRack();
    pattern = usePatternRack.getState().open;
  }
  const { value, error } = await callBackendResult<ListeningState>('transport_listen', {
    mode,
    pattern,
  });
  if (error !== undefined) {
    refusals += 1;
    useListening.setState({ problem: error });
    return false;
  }
  // ⚠ No backend at all — a browser or Playwright. Nothing moved.
  if (value === undefined) return false;
  useListening.setState({ problem: null });
  absorb(value);
  // ⚠ The pass now begins where the switch put the playhead — Rust says
  // where, because the song's place is the one it remembered, not one this
  // window ever saw.
  if (value.movedTo !== null) markPass(value.movedTo);
  return true;
}

/**
 * ⛔ **Another pattern opened while the switch says *Pattern*: play that one** —
 * FL's rack, where the pattern on screen is the pattern that loops. ⚠ Nothing in
 * song mode, nothing for the pattern already playing — and nothing from a
 * window nobody can see (R5C-2): a hidden rack's own re-read may open another
 * pattern, and it must not change what the visible one loops.
 *
 * ⛔ **"Says" is the newest press, while one is out** — R6C-4, M3's closeout
 * round six (2026-10-31). ▶ It was Rust's last answer, so a pattern opened
 * while a *Song* press was out threw the switch back to *Pattern*, and the
 * producer's last press was undone. ⚠ And while a press is out, Rust's answer
 * says nothing of which pattern the switch will end on: follow.
 */
export function followOpenPattern(open: string | null): void {
  const { mode, pattern, asked } = useListening.getState();
  if ((asked ?? mode) !== 'pattern' || open === null || !isPanelAwake()) return;
  if (asked === null && open === pattern) return;
  void listenTo('pattern');
}

/**
 * ⛔ **Where the playhead is inside the pattern, in ticks from its start**, or
 * `null` when the rack should draw none: song mode, another pattern open, the
 * transport stopped, or no engine.
 *
 * ⛔⛔ **Wrapped by the pattern's length AS THE RACK HAS IT NOW** — R5C-3, M3's
 * closeout round five (2026-10-31). ▶ It wrapped by the length the switch
 * reported when it was thrown, so a pattern made longer — Bars, an undo, a
 * metre — drew the ring back in bar one while the engine played bar two. ⚠ The
 * rack's view is read again on every move of the project; `lengthTicks` is
 * its pattern's.
 */
export function tickInPattern(
  open: string | null,
  position: number,
  rolling: boolean,
  lengthTicks: number,
): number | null {
  const { mode, pattern } = useListening.getState();
  if (mode !== 'pattern' || !rolling || open === null || open !== pattern || !(lengthTicks > 0)) {
    return null;
  }
  return (position / SUBTICKS_PER_TICK) % lengthTicks;
}

/** ⚠ How many Pattern Racks this window draws — the one the switch follows. */
let racksShown = 0;

/**
 * ⛔⛔ **A RACK THAT OPENS SHOWS THE PATTERN THAT LOOPS** — R6C-1, M3's
 * closeout round six (2026-10-31). ▶ A rack opening in a window of its own, on
 * a reload or docked back drew the pattern it last had, or the first — and
 * the follow made THAT loop, mid-play. ⚠ Opening a window is not a producer
 * choosing a pattern: the rack shows what loops, and nothing is thrown.
 */
function showLooping(): void {
  const { mode, pattern } = useListening.getState();
  if (mode !== 'pattern' || pattern === null || racksShown === 0) return;
  if (usePatternRack.getState().open !== pattern) showPattern(pattern);
}

/** ⚠ The `listen` counter this window last read the switch for. */
let seenSwitch: number | null = null;

/** ⚠ Whether the transport was writing a take, on the snapshot before. */
let capturing = false;

/**
 * ⛔ **What one snapshot says about the switch.**
 *
 * - **Another window threw it** (the `listen` counter moved): read it again.
 *   ⛔ And when that took it from *Song* to *Pattern*, the rack THIS window
 *   draws loops the pattern it shows (R5C-2): the press came from a window
 *   whose idea of the open pattern may be long out of date.
 * - **The take is over** (the transport stopped writing one): a refusal it
 *   caused goes (R5C-10).
 *
 * ⛔ **A window's first reading is no switch thrown** — R6C-1, M3's closeout
 * round six (2026-10-31). ▶ Its "before" was the store's default *Song*, so a
 * rack opening in a window of its own while a pattern looped made its own open
 * pattern loop instead. ⚠ The counter is only noted; the rack shows what loops
 * ([[showLooping]]).
 */
function heardSnapshot(snapshot: MeterSnapshot): void {
  const now = snapshot.transport.state === 'recording' || snapshot.transport.state === 'countingIn';
  if (capturing && !now && useListening.getState().problem !== null) {
    useListening.setState({ problem: null });
  }
  capturing = now;

  const { listen } = snapshot.signals;
  if (listen === seenSwitch) return;
  const first = seenSwitch === null;
  seenSwitch = listen;
  const was = useListening.getState().mode;
  void refreshListening().then(() => {
    if (!first && was === 'song' && racksShown > 0) {
      followOpenPattern(usePatternRack.getState().open);
    }
  });
}

/** ⚠ How many components keep the watcher going, and how to stop it. */
let watchers = 0;
let unwatch: (() => void) | undefined;

/**
 * ⛔⛔ **KEEPS THIS WINDOW'S SWITCH WHERE RUST HAS IT** — R5C-2. Read as it
 * opens; again on every move of the project (a removed pattern, another
 * project: Rust plays its first) and whenever any window throws the switch;
 * and a pattern the producer opens followed while it says *Pattern*.
 *
 * ⚠ **Reference-counted: one watcher per window**, however many of the rack and
 * the switch are mounted in it — two would send every follow twice.
 *
 * ⛔ `rack`: a Pattern Rack opening — the rack the switch follows here, and,
 * once the switch is read, shown on the pattern that loops (R6C-1).
 */
export function watchListening(rack = false): () => void {
  watchers += 1;
  if (rack) racksShown += 1;
  void refreshListening().then(() => {
    if (rack) showLooping();
  });
  if (watchers === 1) {
    const stops = [
      onSnapshot(heardSnapshot),
      // ⛔ R6C-1: the patterns the producer opens — never a read's fallback.
      onPatternOpened(followOpenPattern),
      useProject.subscribe((state, before) => {
        if (state.summary !== before.summary) void refreshListening();
      }),
    ];
    unwatch = () => {
      for (const stop of stops) stop();
    };
  }
  let released = false;
  return () => {
    if (released) return;
    released = true;
    if (rack) racksShown -= 1;
    watchers -= 1;
    if (watchers > 0) return;
    unwatch?.();
    unwatch = undefined;
    seenSwitch = null;
  };
}

/**
 * ⛔ **The switch, kept up with for as long as this component is mounted** —
 * the transport bar's switch and the Pattern Rack, in whichever window each is
 * (R5C-2). ⚠ `rack`: this is the rack the switch follows here, shown on the
 * pattern that loops as it opens (R6C-1).
 */
export function useListeningSwitch(rack = false): void {
  useEffect(() => watchListening(rack), [rack]);
}

/** ⚠ Tests only. */
export function resetListeningForTest(): void {
  newestPress += 1;
  pressing = Promise.resolve();
  refusals = 0;
  seenSwitch = null;
  capturing = false;
  useListening.setState({ mode: 'song', pattern: null, problem: null, asked: null });
}
