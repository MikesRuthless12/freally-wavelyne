/**
 * ⛔⛔ **A LESSON ASKS FOR THE LYRIC LANE** — Phase M5, TASK-402 (owner, 2026-11-04: the making
 * steps open Wavelyne's own tools — *"the lyric lane and the flow grid → the Lyric Lane and its
 * flow grid"*).
 *
 * The lane's show/hide is the arrangement's own toggle (`Arrangement.tsx`' `showLyrics`, TASK-118:
 * off by default, a producer's mode). ⚠ **A request, never a second copy of that switch**: a
 * making step that writes words or raps a flow asks for the lane, and the arrangement shows it —
 * the producer's toggle still hides it again. A counter, so the same step opened twice asks twice.
 * The flow grid is the lane's own view toggle (`lyrics/craft.ts`' `flow`), set beside it.
 *
 * ⛔⛔ **AND THE ASK CROSSES WINDOWS** — 425.2 (F2R6). ▶ It was this window's store alone, and the
 * arrangement can be a window of its own while the Lessons panel never is — so with the
 * arrangement popped out, a making step's ask never reached the lane. ⚠ **It rides the channel
 * the producer's attention rides** (`state/across.ts`, `lib/meterBridge.ts`' `Signals`): the ask
 * is kept in Rust beside the attention (`lyric_lane_ask`, which moves the attention counter), and
 * every window drawing an arrangement reads the attention back when that counter moves
 * ([`followLyricLaneAsks`]) and takes an ask it has not taken. ⚠ Never a Tauri event: this
 * product grants no capability, and the event version of the attention did nothing in the built
 * application.
 */

import { create } from 'zustand';

import { callBackend } from '../lib/backend';
import { useLyricCraft } from '../lyrics/craft';
import { onSnapshot } from './meters';

interface LyricLaneAsk {
  /** How many times the lane has been asked for: each new number shows it. */
  readonly asked: number;
}

export const useLyricLaneAsk = create<LyricLaneAsk>(() => ({ asked: 0 }));

/**
 * ⛔ **The ask as Rust keeps it for every window** — the attention's `lyricLane`: how many asks
 * there have been, and whether the newest wanted the flow grid.
 */
export interface SharedLyricLaneAsk {
  readonly asked: number;
  readonly flow: boolean;
}

/**
 * ⚠ The newest shared ask this window has taken — its own included, once Rust has counted it;
 * `null` before any is known. Module scope: one per window, nothing renders it.
 */
let sharedSeen: number | null = null;

/** The lane shown in this window — and, with `flow`, its flow grid. */
function showHere(flow: boolean): void {
  useLyricLaneAsk.setState((state) => ({ asked: state.asked + 1 }));
  if (flow && !useLyricCraft.getState().flow) useLyricCraft.setState({ flow: true });
}

/** Rust's count, taken as seen: an ask at or under it is one this window already has. */
function noteShared(asked: number): void {
  sharedSeen = sharedSeen === null ? asked : Math.max(sharedSeen, asked);
}

/**
 * Shows the Lyric Lane — and, with `flow`, its flow grid — here and in every other window.
 * ⚠ Here at once, whatever Rust answers: with nothing behind the page the lane still shows.
 */
export function askForLyricLane(flow = false): void {
  showHere(flow);
  void callBackend<number>('lyric_lane_ask', { flow }).then((asked) => {
    if (typeof asked === 'number') noteShared(asked);
  });
}

/** The shared ask out of an attention read, or `null` where it carries none (an older Rust). */
function sharedAskOf(attention: unknown): SharedLyricLaneAsk | null {
  if (typeof attention !== 'object' || attention === null) return null;
  const ask = (attention as { lyricLane?: unknown }).lyricLane;
  if (typeof ask !== 'object' || ask === null) return null;
  const { asked, flow } = ask as { asked?: unknown; flow?: unknown };
  return typeof asked === 'number' ? { asked, flow: flow === true } : null;
}

/**
 * ⛔⛔ **TAKES ANOTHER WINDOW'S ASK** for as long as the returned function is not called — the
 * arrangement's, wherever it is drawn.
 *
 * ⚠ **One read per move of the attention counter**, never per frame. ⛔ **The first read is no
 * ask**: an ask made before this window followed is an old one (a lane the producer may have hidden
 * since), so it is only noted — and so is this window's own, which comes back from Rust once
 * counted.
 */
export function followLyricLaneAsks(): () => void {
  let counter: number | null = null;
  let first = true;
  let following = true;
  const stop = onSnapshot(({ signals }) => {
    if (signals.attention === counter) return;
    counter = signals.attention;
    void callBackend<unknown>('attention').then((attention) => {
      const shared = sharedAskOf(attention);
      if (!following || shared === null) return;
      const fresh = !first && sharedSeen !== null && shared.asked > sharedSeen;
      first = false;
      noteShared(shared.asked);
      if (fresh) showHere(shared.flow);
    });
  });
  return () => {
    following = false;
    stop();
  };
}

/** ⚠ For the tests, which share one module between cases. */
export function resetLyricLaneAskForTest(): void {
  useLyricLaneAsk.setState({ asked: 0 });
  sharedSeen = null;
}
