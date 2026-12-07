/**
 * The Lyric Lane's store — TASK-118, FR-025, § F-14.
 *
 * ⛔⛔ **THERE IS NO TICK IN HERE, AND THAT IS THE WHOLE DESIGN.** § F-14:
 * *"Never let the prompter lag the transport. It is driven by the same tick
 * source as the playhead, never by a timer."* This store holds the **words**;
 * where the playhead is arrives sixty times a second on the meter snapshot
 * (`state/meters.ts`), which is a binary read over a custom URI scheme rather
 * than JSON over IPC. A position that came through this store would be a
 * position that queued behind every other `invoke` under exactly the load that
 * makes somebody watch the prompter.
 *
 * ⛔ **Its own command rather than a field of `ArrangementView`.** The
 * arrangement view is rebuilt on every seam answer, so hanging a lyric sheet off
 * it would serialise a whole set of words per fader move — the defect
 * `ArrangementTrack`'s own comment records for take-lane counting. The lane
 * re-reads when the selected track or the clip list changes and never otherwise.
 */

import { create } from 'zustand';

import type { LyricEdit } from '../bindings/LyricEdit';
import type { LyricView } from '../bindings/LyricView';
import { callBackend } from '../lib/backend';

import { commitSeam } from './commit';

/** What the lane draws. */
interface LyricStore {
  /** The words for the selected track, or `null` before the first read. */
  view: LyricView | null;
  /**
   * Whatever the model refused, in its own words.
   *
   * ⚠ `| undefined` as well as `?`, because `tsconfig.json` sets
   * `exactOptionalPropertyTypes` — without it, clearing the slot with
   * `{ problem: undefined }` is a type error rather than a clear.
   */
  problem?: string | undefined;
}

/**
 * ⚠ The house shape — `create<T>(() => …)` with no `set`, mutated by the module
 * functions below. See `state/seam.ts`.
 */
export const useLyrics = create<LyricStore>(() => ({ view: null }));

/**
 * Reads the words for one track back from the model.
 *
 * ⚠ `null` clears the lane rather than leaving the last track's verse under a
 * different vocal — a prompter showing somebody else's words is worse than one
 * showing none.
 */
export async function refreshLyrics(track: string | null): Promise<void> {
  if (track === null) {
    useLyrics.setState({ view: null });
    return;
  }
  const view = await callBackend<LyricView>('lyrics_view', { track });
  useLyrics.setState({ view: view ?? null });
}

/**
 * Posts one lyric edit and lands the whole answer.
 *
 * ⛔ **Through `absorb`, like every other editing command.** A lyric change
 * lights Undo, marks the project unsaved and reaches the room in the same round
 * trip — the defect Phase Gate 4 found fourteen times was a command that
 * answered with only its own half.
 *
 * ⚠ It re-reads the lane afterwards, because `SeamState` deliberately does not
 * carry the sheet — see the module note.
 */
export async function editLyrics(track: string, edit: LyricEdit): Promise<boolean> {
  // ⛔⛔ **THE REFUSAL IS CLEARED ON SUCCESS, AND IT WAS NOT.**
  //
  // ▶ Every sibling store does this and this one did not, so a refused lyric
  // edit stayed on screen through every later edit that worked — a sentence
  // about something that is no longer true, sitting under a lane that has since
  // changed. ⚠ `mixer` and `arrangement` escape the same omission only because
  // `seam.ts` happens to clear those two specific stores; nothing clears this one
  // but `commitSeam`, which hands `refuse` an `undefined` on success.
  const landed = await commitSeam('lyrics_edit', { track, edit }, refuseLyrics);
  if (!landed) return false;
  await refreshLyrics(track);
  return true;
}

/**
 * ⛔ **Takes a `.txt` or `.lrc` in through the operating system's own picker.**
 *
 * ⛔ **No path is passed.** A page can hand a command any string; it cannot pick
 * a file for somebody. See `lyrics_import` in `src-tauri/src/main.rs`.
 *
 * ⚠ `fromTick`/`toTick` are the section untimed text spreads across — § F-14:
 * *"Untimed text distributes across the section and is then dragged into
 * place."* A `.lrc` carries its own timings and ignores them.
 */
export async function importLyrics(
  track: string,
  fromTick: number,
  toTick: number,
): Promise<boolean> {
  // ⛔ **Through `commitSeam`** — DRIFT, code review 2026-09-24. This never
  // cleared `problem` when an import worked, so the sentence about a `.lrc` it
  // could not read sat under the words it just had. ⚠ `null` is the producer
  // cancelling the dialog, which is not a failure and must not draw one —
  // `commitSeam` answers `false` for it and clears nothing.
  const landed = await commitSeam('lyrics_import', { track, fromTick, toTick }, refuseLyrics);
  if (!landed) return false;
  await refreshLyrics(track);
  return true;
}

/**
 * ⚠ **Where every lyric gesture shows a refusal — one function, not an arrow per
 * call**, because `commitSeam` keeps its ordering per `refuse`.
 */
function refuseLyrics(problem: string | undefined): void {
  useLyrics.setState({ problem });
}

/** Clears whatever was refused last. */
export function dismissLyricProblem(): void {
  useLyrics.setState({ problem: undefined });
}

/** ⚠ Tests only — lets a case start from "nothing has been read". */
export function resetLyricsForTest(): void {
  useLyrics.setState({ view: null, problem: undefined });
}
