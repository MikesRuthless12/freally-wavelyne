/**
 * ⛔⛔ **EVERY OTHER TRACK, AS SOMETHING A ROUTE CAN COME FROM** — the mixer's
 * *Notes from* (TASK-088C) and a rack card's *Sidechain from* (TASK-361H), one
 * list for both. M2's `/simplify`, 2026-10-30.
 *
 * ⚠ **This track is excluded**, because a track taking its own notes or its
 * own key is a cycle the engine refuses with a sentence that says nothing about
 * what the producer just did. ⛔ The master is excluded too — it has no
 * `trackId` and nothing to route.
 *
 * ⛔⛔ **Flat strings through `useShallow`, never the strips.** ▶ The strips are
 * replaced on every gain, pan or mute (`seam.ts`'s `shareStrips` keeps a new
 * array whenever any strip changed), so a component that selected them
 * re-rendered on every fader frame anywhere in the session — the rack re-drew
 * every card and knob, a peer's drag included. ⚠ `useShallow` compares the ids
 * and names one by one, so only a track added, removed or renamed re-renders:
 * the shape `room/Takeover.tsx` found first. ⚠ Flat, because an array of new
 * objects is never shallow-equal to the last one.
 */

import { useMemo } from 'react';
import { useShallow } from 'zustand/react/shallow';

import { useMixer } from '../../state/seam';

/** A track a route can come from. */
export interface TrackSource {
  readonly trackId: string;
  readonly name: string;
}

/**
 * ⚠ **The flat pairs back as tracks** — `[id, name, id, name, …]`, the shape a
 * `useShallow` selector hands over (see the module note), and the stage's
 * track picker reads its MIDI tracks the same way (`stage/follow.ts`).
 */
export function sourcesOf(flat: readonly string[]): TrackSource[] {
  const sources: TrackSource[] = [];
  for (let at = 0; at < flat.length; at += 2) {
    sources.push({ trackId: flat[at] ?? '', name: flat[at + 1] ?? '' });
  }
  return sources;
}

/** Every track but `exclude` and the master, by id and name, in the mixer's order. */
export function useOtherTracks(exclude: string | null): readonly TrackSource[] {
  const flat = useMixer(
    useShallow((state) =>
      state.strips.flatMap((strip) =>
        strip.trackId === null || strip.trackId === exclude ? [] : [strip.trackId, strip.name],
      ),
    ),
  );
  return useMemo(() => sourcesOf(flat), [flat]);
}
