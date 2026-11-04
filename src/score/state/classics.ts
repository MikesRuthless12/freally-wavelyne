/**
 * ⛔⛔ **THE CLASSICS AND THE PASSAGES, OPENED** — Phase M5, TASK-408 (Handscore's PRD FR-037):
 * Handscore's 62 public-domain songs and its passages, **opened as lesson material or as a
 * project**.
 *
 * - **As a lesson**: the lessons are entered (the producer's project parked, TASK-400's answer)
 *   and the song is put on the lesson's stage — `classic_load` / `fixture_load` with the lessons
 *   open — and played, as Handscore's picker played it.
 * - **As a project**: the lessons are left first (the producer's project back), and the song is
 *   loaded with no lesson open, which the bridge opens as a project of its own.
 *
 * ⛔ **No Re-Dream** (owner, 2026-11-04): no generator is in Wavelyne; `@classics.redream` is
 * dropped. ⛔ **Only a classic's chords may be dragged out** — the bridge's rule (`drag.classic`),
 * said on the shelf.
 *
 * ⚠ The commands and their arguments are exactly Handscore's (`{ id }`): which of the two a load
 * is, is whether a lesson is open when it is asked. ⛔⛔ **The ANSWER is Wavelyne's, not
 * Handscore's** (`SongOpened`, `open_song`): `{ loaded, match, tracks, asLesson }`, the song on
 * stage its `loaded`. ▶ Taken for Handscore's bare `Told`, the whole answer went to
 * `useSong.setLoaded`, which threw on its `.arrangement` — and nothing after the load ran (the
 * closeout's release-window probe, 425.5b).
 */

import { showPanel } from '../../state/layout';
import { play } from '../../state/transport';
import type { SongOpened } from '../lib/bridge-types';
import { invoke } from '../lib/ipc';
import { projectSwapped, said, useLessons } from './lessons';
import { useSong } from './song';

/** What a card opens: one of the classics, or one of the passages. */
export type Shelf = 'classic' | 'passage';

/** How it opens. */
export type OpenAs = 'lesson' | 'project';

const LOAD: Record<Shelf, string> = { classic: 'classic_load', passage: 'fixture_load' };

/**
 * ⛔ Opens `id` from `shelf` as a lesson or as a project; `false` when it could not (the refusal is
 * the lessons' `problem`, shown in the panel).
 */
export async function openFromShelf(shelf: Shelf, id: string, as: OpenAs): Promise<boolean> {
  const lessons = useLessons.getState();
  if (as === 'lesson' && !lessons.open) {
    await lessons.enter();
    if (!useLessons.getState().open) return false;
  }
  if (as === 'project' && lessons.open) {
    await lessons.exit();
    // ⛔ The lessons could not be left (said by `exit`): loaded now, the song would go INTO the
    // lesson still open — lesson material, not a project (425.2).
    if (useLessons.getState().open) return false;
  }
  const command = LOAD[shelf];
  let opened: SongOpened;
  try {
    opened = await invoke<SongOpened>(command, { id });
  } catch (error) {
    said(error, command);
    return false;
  }
  // ⚠ The stage's reading of the track it follows, or none: no track made, or nothing the stage
  // reads on it (`arrangement: null`, as `arrangement_get` says nothing on stage).
  const told = opened.loaded;
  const song = told?.arrangement ? { ...told, arrangement: told.arrangement } : null;
  useSong.getState().setLoaded(song);
  useLessons.setState({ problem: null });
  // The arrangement holds the song now: every view reads it again.
  await projectSwapped();
  if (as === 'lesson') {
    showPanel('stage');
    // ⛔ Wavelyne's own transport plays it (TASK-366: the bridge has no second clock).
    await play().catch(() => {});
  }
  return true;
}
