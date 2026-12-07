/**
 * ⛔⛔ **WHERE THE SONG IS, AS THE STAGE DRAWS IT: A TICK, ON THE SONG'S OWN CLOCK** — Phase M3,
 * TASK-372 (PRD FR-092: *"the stage's note at a tick equals the track's"*).
 *
 * The stage's layers — the keys, the hands, the pads, the kit, a guitar — each time the song's
 * notes in milliseconds, `tick × msPerTick(arrangement.bpm)`, and are posed at a moment on that
 * same clock. Handscore's stage asked its clock for that moment at the tempo AT THE PLAYHEAD
 * (`VisualClock.ms`), which was the song's own only while a song had one tempo.
 *
 * ⛔ **So the moment is the transport's tick, put on the song's clock** ([`songMsAt`]). The
 * engine plays the tempo map; the clock reports the tick it reached; and a note lands on its
 * tick whatever the map does between, because the stage never converts a tick through a tempo
 * the engine did not use. ⚠ The cost, and it is the motions' alone: they keep the song's opening
 * tempo (the bridge's `arrangement.bpm`), so a section at half the tempo lifts and strikes at
 * half the speed — as a player playing slower would.
 *
 * ⛔ **And the loop is the clock's** (`VisualClock`): the transport's own wrap, at the brace
 * wherever it starts, straight on before it and after it. The song the stage is given carries
 * none (`follow.ts`' `stageSongOf`), so no layer wraps it a second time from 0 — Handscore's
 * loops began at 0, and the kit's `inLoop` and the hands' timelines read one that way. ⚠ What
 * that leaves out: the hands setting off, before a brace's end, for the note it goes round to.
 * They meet it as the sound does, at the wrap.
 *
 * ⛔ Nothing here waits for a loop: a song plays wherever the playhead is, looped or not, and a
 * paused moment shows its keys down (Handscore's owner instruction 57).
 */

import { msPerTick, type VisualClock } from '../score/state/transport';
import type { StageSong } from './input';

/** The tick the stage draws at `now` — the transport's, wrapped as it wraps — or `null`, no clock. */
export function stageTick(clock: VisualClock | null, now: number): number | null {
  return clock ? clock.tick(now) : null;
}

/** ⛔ `tick` on the song's own clock, ms: the one scale its notes are timed at (`songIndex`). */
export function msAt(song: StageSong, tick: number): number {
  return tick * msPerTick(song.arrangement.bpm);
}

/** Where `song` is at `now`, ms on its own clock — or `null` with no song or no clock. */
export function songMsAt(
  song: StageSong | null,
  clock: VisualClock | null,
  now: number,
): number | null {
  if (!song) return null;
  const tick = stageTick(clock, now);
  return tick === null ? null : msAt(song, tick);
}
