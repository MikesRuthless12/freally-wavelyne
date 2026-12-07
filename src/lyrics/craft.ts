/**
 * ⛔⛔ **THE LYRIC LANE'S CHECKS, AS THE PAGE HOLDS THEM** — TASK-395, FR-109
 * (Freally Handscore's FR-091, FR-128, FR-130).
 *
 * `lyrics_craft` (the score bridge, `crates/wavelyne-app/src/score/lyrics.rs`)
 * reads the selected track's sheet and answers each line's fit to the track's
 * notes, where its syllables go, its stresses, its rhyme and its section's
 * scheme, and the flow grid and pocket. ⛔ **Every finding is Rust's**: the page
 * lays them out and never places a syllable, stresses a word or rhymes one
 * itself — the one dictionary of sounds (CMUdict) lives there.
 *
 * ⚠ **Asked whenever the words on screen are read again** — one subscription
 * to `useLyrics`' view ([`watchCraft`]), taken by the lane and by a floating or
 * detached prompter, so an edited note or line is re-checked by the same round
 * trip that redraws it, and the two never ask twice. ⚠ One question out at a
 * time and at most one owed (`coalesced`, M4's `/simplify`): a burst of reads
 * is two analyses, never one each; an answer for a track no longer wanted is
 * dropped.
 *
 * ⛔ **The lane's view toggles live here too** — Stress, Rhymes and Flow — the
 * session's, not the project's; the Spelling switch is this machine's
 * (`words.ts`).
 */

import { create } from 'zustand';

import type { LyricCraft } from '../bindings/LyricCraft';
import type { RappedTake } from '../bindings/RappedTake';
import { callBackendResult } from '../lib/backend';
import { coalesced } from '../lib/coalesced';
import { invoke } from '../score/lib/ipc';
import { useLyrics } from '../state/lyrics';

/** What the lane shows of the checks. */
export interface CraftView {
  /** The stressed syllables marked. */
  stress: boolean;
  /** Line ends coloured by rhyme, each line's scheme letter and its section's scheme. */
  rhymes: boolean;
  /** The flow grid open. */
  flow: boolean;
}

interface CraftState extends CraftView {
  /** The checks for the track the lane shows, or `null`. */
  craft: LyricCraft | null;
  /** ⛔ *Rap it*'s last answer: a take timed against the placed syllables, or `null`. */
  rapped: RappedTake | null;
  /** A take is being timed. */
  rapping: boolean;
  /** Why the last take could not be timed, in the seam's words. */
  rapProblem: string | null;
}

/** ⚠ Stress and rhymes shown from the start, as Handscore's lane showed them; the grid on asking. */
const SHOWN: CraftView = { stress: true, rhymes: true, flow: false };

const NO_RAP = { rapped: null, rapping: false, rapProblem: null };

export const useLyricCraft = create<CraftState>(() => ({ craft: null, ...SHOWN, ...NO_RAP }));

/**
 * ⛔⛔ **RAP IT** — the flow grid's (Freally Handscore's FR-161, read in a DAW): the selected take
 * on the lyric sheet's track — a recorded vocal, its onsets heard by the shared extractor, or a
 * flow tapped on one key — timed syllable by syllable against the sheet's stored syllables
 * (`lyrics_rap`, `src-tauri/src/main.rs`): how many were heard, the pocket, and each one early or
 * late in its cell. ⛔ An analysis: nothing is written, nothing generated, and no input is opened.
 */
export async function rapIt(track: string, clip: string): Promise<void> {
  useLyricCraft.setState({ rapping: true, rapProblem: null });
  const answer = await callBackendResult<RappedTake>('lyrics_rap', { track, clip });
  useLyricCraft.setState({
    rapping: false,
    rapped: answer.value ?? null,
    rapProblem: answer.error ?? null,
  });
}

/** The track whose checks are wanted now, so an answer for another never lands. */
let wanted: string | null = null;

const crafting = coalesced(async () => {
  const track = wanted;
  if (track === null) {
    useLyricCraft.setState({ craft: null, ...NO_RAP });
    return;
  }
  // ⚠ A take timed for another track's words is not these words'.
  if (useLyricCraft.getState().craft?.track !== track) useLyricCraft.setState(NO_RAP);
  try {
    const craft = await invoke<LyricCraft>('lyrics_craft', { track });
    if (wanted === track) useLyricCraft.setState({ craft });
  } catch {
    // ⚠ Nothing answered (a browser render), or a track gone since: no checks
    // drawn — never stale ones under another track's words.
    if (wanted === track) useLyricCraft.setState({ craft: null });
  }
});

/** ⛔ **Asks for `track`'s checks** — `null` clears them, as the lane clears its words. */
function refreshCraft(track: string | null): Promise<void> {
  wanted = track;
  return crafting.run();
}

let watchers = 0;
let stopFollow: (() => void) | null = null;

/**
 * ⛔⛔ **KEEPS THE CHECKS ON THE WORDS ON SCREEN** — the lane's, or a floating
 * or detached prompter's. Counted: the first watcher subscribes to `useLyrics`'
 * view and asks once for the words it holds, every new view asks again (a track
 * picked, a clip or a note moved, a line typed), and the last watcher stops it.
 */
export function watchCraft(): () => void {
  watchers += 1;
  if (watchers === 1) {
    stopFollow = useLyrics.subscribe((state, before) => {
      if (state.view !== before.view) void refreshCraft(state.view?.track ?? null);
    });
    void refreshCraft(useLyrics.getState().view?.track ?? null);
  }
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    watchers -= 1;
    if (watchers === 0) {
      stopFollow?.();
      stopFollow = null;
    }
  };
}

/** Flips one of the lane's view toggles. */
export function toggleCraftView(which: keyof CraftView): void {
  useLyricCraft.setState((state) => ({ [which]: !state[which] }));
}

/** Closes the flow grid. */
export function closeFlow(): void {
  useLyricCraft.setState({ flow: false });
}

/** ⚠ Tests only. */
export function resetLyricCraftForTest(): void {
  wanted = null;
  crafting.reset();
  useLyricCraft.setState({ craft: null, ...SHOWN, ...NO_RAP });
}
