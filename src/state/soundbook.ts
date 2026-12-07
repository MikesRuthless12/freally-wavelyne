/**
 * ⛔⛔ **THE PRODUCER'S STARS AND SAVED SOUNDS** — TASK-382, FR-102.
 *
 * ▶ § 8.13: *"all 1,648 instruments in categories, folders and chips, in
 * virtualised rows, with search and stars"*, and the roadmap's *save a sound*.
 * The book lives in Rust (`wavelyne_app::soundbook`), in Wavelyne's own data
 * folder, and every change comes back as the whole book: **Rust's answer, never
 * the page's guess** — a star the page drew before the file took it would be a
 * star that is not there after a restart.
 *
 * ⚠ **A refusal is a sentence the producer reads**, so these go through
 * `callBackendResult` (the narrow second door `lib/backend.ts` describes): a
 * full book, a newer Wavelyne's file, a name left empty.
 */

import { create } from 'zustand';

import type { Rendered } from '../bindings/Rendered';
import type { Soundbook } from '../bindings/Soundbook';
import { callBackend, callBackendResult } from '../lib/backend';

import { refreshHome, reloadWhereWeAre, useBrowser, viewOf } from './browser';
import { commitSeam } from './commit';
import { revealDeviceRack } from './layout';
import { refreshRack, refuseRack, useRack } from './plugins';
import { applyHeard, claimPreview, previewDeviceRefused } from './preview';

interface SoundbookStore {
  /** What Rust last said the book holds. */
  readonly book: Soundbook;
  /** ⛔ The last refusal, verbatim, until the next change succeeds. */
  readonly problem: string | null;
}

const EMPTY: Soundbook = { stars: [], sounds: [] };

export const useSoundbook = create<SoundbookStore>(() => ({ book: EMPTY, problem: null }));

/** ⛔ Read the book once, when the browser opens. */
export async function refreshSoundbook(): Promise<void> {
  const book = await callBackend<Soundbook>('browser_library', {});
  if (book !== undefined) useSoundbook.setState({ book });
}

/**
 * ⚠ **After any change, the two places that count it.** The home screen's
 * *Starred* and *My Sounds* numbers are Rust's (`browser_home`), and the
 * Starred place's rows are too (`browser_place`) — re-read rather than patched
 * here, so the number and the list cannot disagree.
 */
async function afterChange(book: Soundbook): Promise<void> {
  useSoundbook.setState({ book, problem: null });
  const view = viewOf(useBrowser.getState());
  await Promise.all([
    refreshHome(),
    view.kind === 'place' && view.place === 'starred' ? reloadWhereWeAre() : Promise.resolve(),
  ]);
}

/** ⛔ Star an instrument, or lift its star. */
export async function toggleStar(typeId: string): Promise<void> {
  const starred = useSoundbook.getState().book.stars.includes(typeId);
  const { value, error } = await callBackendResult<Soundbook>('browser_star', {
    typeId,
    starred: !starred,
  });
  if (value !== undefined) await afterChange(value);
  else if (error !== undefined) useSoundbook.setState({ problem: error });
}

/**
 * ⛔⛔ **SAVE THE SELECTED TRACK'S INSTRUMENT AS A SOUND** — its settings as
 * they are now, under the name and folder the producer typed. Answers whether
 * it was saved.
 */
export async function saveSound(track: string, name: string, category: string): Promise<boolean> {
  const { value, error } = await callBackendResult<Soundbook>('sound_save', {
    track,
    name,
    category,
  });
  if (value !== undefined) {
    await afterChange(value);
    return true;
  }
  if (error !== undefined) useSoundbook.setState({ problem: error });
  return false;
}

/** Forget a saved sound. ⚠ The file only — nothing on a track changes. */
export async function removeSound(sound: string): Promise<void> {
  const { value, error } = await callBackendResult<Soundbook>('sound_remove', { sound });
  if (value !== undefined) await afterChange(value);
  else if (error !== undefined) useSoundbook.setState({ problem: error });
}

/**
 * ⛔⛔ **PUT A SAVED SOUND ON A TRACK** — its instrument, with its settings,
 * as ONE undo step (`sound_add` adds the device with them rather than adding
 * it and then turning every knob).
 *
 * ⚠ A refusal lands where every rack gesture's does (`refuseRack`), which the
 * browser draws beside the list — the add was clicked here, so the reason is
 * shown here.
 */
export async function addSound(track: string, sound: string): Promise<void> {
  const at = useRack.getState().view.cards.length;
  if (!(await commitSeam('sound_add', { track, sound, at }, refuseRack))) return;
  await refreshRack(track);
  revealDeviceRack();
}

/**
 * ⛔⛔ **HEAR A SAVED SOUND** — through the selected MIDI track's own notes
 * when there is one (*"moving onto an instrument plays the track's own MIDI
 * through it"*), otherwise its instrument's own audition note, either way with
 * the sound's settings.
 */
export async function hearSound(sound: string, label: string, track: string | null): Promise<void> {
  const ticket = claimPreview();
  const answer = await callBackend<Rendered>('preview_sound', { sound, track });
  await applyHeard(ticket, label, answer, () => previewDeviceRefused('noVoice'));
}

/** ⚠ For a test that needs the book not to leak between cases. */
export function resetSoundbookForTest(): void {
  useSoundbook.setState({ book: EMPTY, problem: null });
}
