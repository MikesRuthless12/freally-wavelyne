/**
 * The song on stage, as Handscore's page holds it (Handscore's TASK-043) —
 * ⛔ **the project's MIDI tracks as its parts**, answered by the bridge's
 * `arrangement_get` (`crates/wavelyne-app/src/score/stage.rs` writes the
 * mapping down). The project holds the truth; this is the page's copy,
 * refreshed when `transport_get` names a new arrangement — the project's
 * serial, which moves with every change and never with a read.
 *
 * ⚠ **Phase M2's part of Handscore's store, unstarted until M3's stage reads
 * it** (`score/mount.ts`). Its transport calls (play, stop, pause, seek, rate,
 * scrub) are Wavelyne's own commands now, not the bridge's; its passages, its
 * hand plans and its words come with the stage and the sheets (M3, M4), each
 * with its view.
 */

import { create } from 'zustand';

import { coalesced } from '../../lib/coalesced';
import type { Loaded, NothingLoaded } from '../lib/bridge-types';
import { invoke } from '../lib/ipc';
import { useScoreTransport } from './transport';

interface SongState {
  /** The song on stage, or `null`: no MIDI track holds a note the stage could play. */
  loaded: Loaded | null;
  /** A song on stage — the same arrangement again changes nothing. */
  setLoaded: (loaded: Loaded | null) => void;
}

export const useSong = create<SongState>((set) => ({
  loaded: null,
  setLoaded: (loaded) =>
    set((state) =>
      loaded && state.loaded?.arrangement.id === loaded.arrangement.id ? state : { loaded },
    ),
}));

/**
 * ⛔ **One `arrangement_get` out, and at most one owed** — M2's `/simplify`,
 * 2026-10-30. ▶ Every new arrangement id asked at once: a burst of edits was a
 * burst of whole songs across the seam, and an older answer could land over a
 * newer one. ⚠ A refusal — no Rust behind a browser render — leaves the song as
 * it was: nothing truer is known.
 */
const reading = coalesced(async () => {
  const reply = await invoke<Loaded | NothingLoaded>('arrangement_get').catch(() => null);
  if (reply === null) return;
  useSong.getState().setLoaded(reply.arrangement === null ? null : reply);
});

/** ⛔ **Asks `arrangement_get` and takes the answer** — see [`reading`]. */
export function refreshSong(): Promise<void> {
  return reading.run();
}

/** ⚠ For the tests, which share one module between cases. */
export function resetSongForTest(): void {
  reading.reset();
  useSong.setState({ loaded: null });
}

/**
 * ⛔ **Keeps the song in step with the project** until the returned function
 * is called: asked once now, and again whenever `transport_get` names another
 * arrangement.
 */
export function followSong(): () => void {
  void refreshSong();
  return useScoreTransport.subscribe((state, before) => {
    if (state.state?.arrangementId !== before.state?.arrangementId) void refreshSong();
  });
}
