/**
 * ⛔⛔ **THE SHEETS' DATA, FOLLOWING THE PROJECT** — Phase M4, TASK-391 (PRD § 8.11).
 *
 * The page's copy of what `sheets_get` answers (`crates/wavelyne-app/src/score/sheets.rs`): the
 * song's maps, and **every MIDI track that holds a note, in the arrangement's order, each its
 * sheet** — no cap but each track's own bound (owner, 2026-11-02). The project holds the truth;
 * this is asked again whenever `transport_get` names another arrangement (the session's serial,
 * which moves with every edit), exactly as `score/state/song.ts` follows `arrangement_get`.
 *
 * - ⛔ **One `sheets_get` out, and at most one owed** (`lib/coalesced.ts`): a burst of edits is one
 *   question in flight and one after it, never a burst of questions, and an older answer never
 *   lands over a newer one.
 * - ⛔ **Nothing sent twice**: the page names what it holds (`known`, `songKnown`), and a track
 *   that did not change comes back by name alone — its sheet kept here, never planned again there.
 * - ⛔ **Nothing read twice** (M4's `/simplify`, EFF#1): the page sends back the answer's `stamp`
 *   (`stampKnown`); a project unchanged since names every track the page holds by name alone, no
 *   note of it read — a fader's drag moves the arrangement's id on every frame and changes no sheet.
 * - ⛔ **Two slots** (EFF#2, ALT#6): the Sheets panel's — every MIDI track ([`useSheetsData`]) — and
 *   the stage's music desk's, which asks for its own track alone ([`useDeskSheets`]: its words, the
 *   song's maps). The stage never has the bridge plan every track in the song to read two fields.
 * - ⛔ **One clock feed, shared** (`score/state/clockFeed.ts`): the stage and either slot feeding
 *   the transport into the one clock take a share of one feed, never one each.
 * - ⚠ A refusal — no Rust behind a browser render — leaves the data as it was: nothing truer is
 *   known.
 *
 * ⚠ **No VexFlow here**: the tray can list its tracks before the engraver loads (`open.ts`).
 */

import { create, type StoreApi, type UseBoundStore } from 'zustand';

import { coalesced } from '../lib/coalesced';
import type { SheetsAnswer, SongMaps, StageTooMany, TrackSheet } from '../score/lib/bridge-types';
import { invoke } from '../score/lib/ipc';
import { shareScoreClock } from '../score/state/clockFeed';
import { useScoreTransport } from '../score/state/transport';

/** One track as the page holds it. */
export interface SheetTrack {
  trackId: string;
  /** Names what `sheet` was made from. */
  revision: string;
  /** Its sheet; `null` past the bound (`tooMany`). */
  sheet: TrackSheet | null;
  /** Past the stage's bound (R1-5): nothing was planned, and the page says why. */
  tooMany: StageTooMany | null;
}

export interface SheetsData {
  /** The song's maps and their revision; `null` before the first answer. */
  song: { revision: string; maps: SongMaps } | null;
  /** ⛔ Every MIDI track that holds a note (of those asked for), in the arrangement's order. */
  tracks: SheetTrack[];
  /** ⛔ The project as the last answer found it (`SheetsAnswer.stamp`), sent back as `stampKnown`. */
  stamp?: string;
}

const EMPTY: SheetsData = { song: null, tracks: [] };

/** ⛔ The Sheets panel's data: every MIDI track that holds a note. */
export const useSheetsData = create<SheetsData>(() => EMPTY);

/** ⛔ The stage's music desk's: the followed track's sheet alone, and the song's maps. */
export const useDeskSheets = create<SheetsData>(() => EMPTY);

/**
 * ⚠ The most revisions the page names at once: the bridge's own bound on `known` (`sheets.rs`'
 * `MAX_ASKED`). Past it the rest are simply sent again — slower, never wrong.
 */
const MOST_KNOWN = 1024;

/**
 * ⛔ What `answer` makes of `held`: each track the new one, or — named only — the one kept (the
 * bridge names a track the page holds when its revision is the page's, and every one it holds when
 * the project is as `stampKnown` found it).
 */
export function absorb(held: SheetsData, answer: SheetsAnswer): SheetsData {
  const kept = new Map(held.tracks.map((track) => [track.trackId, track]));
  const tracks: SheetTrack[] = [];
  for (const entry of answer.tracks) {
    if (entry.revision === null) continue;
    const before = kept.get(entry.trackId);
    if (entry.sheet === null && entry.tooMany === undefined) {
      // Named only: the page holds it — unless it does not, and then it is asked again.
      if (before && before.revision === entry.revision) tracks.push(before);
      continue;
    }
    tracks.push({
      trackId: entry.trackId,
      revision: entry.revision,
      sheet: entry.sheet,
      tooMany: entry.tooMany ?? null,
    });
  }
  const song = answer.song.maps
    ? { revision: answer.song.revision, maps: answer.song.maps }
    : held.song?.revision === answer.song.revision
      ? held.song
      : null;
  return { song, tracks, stamp: answer.stamp };
}

/** The question for what the page holds now. */
export function questionOf(held: SheetsData): Record<string, unknown> {
  const known: Record<string, string> = {};
  for (const track of held.tracks.slice(0, MOST_KNOWN)) known[track.trackId] = track.revision;
  return {
    known,
    ...(held.song ? { songKnown: held.song.revision } : {}),
    ...(held.stamp === undefined ? {} : { stampKnown: held.stamp }),
  };
}

/** A slot's data, the tracks it asks for, its one question, and its watchers. */
interface Slot {
  readonly store: UseBoundStore<StoreApi<SheetsData>>;
  /** Every MIDI track (`undefined`), or these alone. ⚠ A new array when the scope moves. */
  trackIds: readonly string[] | undefined;
  readonly reading: ReturnType<typeof coalesced>;
  watchers: number;
  stop: (() => void) | null;
}

/** ⛔ A slot of `store`: one `sheets_get` out, one owed, asking for the slot's own tracks. */
function slotOf(store: UseBoundStore<StoreApi<SheetsData>>): Slot {
  const slot: Slot = {
    store,
    trackIds: undefined,
    watchers: 0,
    stop: null,
    reading: coalesced(async () => {
      const scope = slot.trackIds;
      const scoped = (question: Record<string, unknown>) =>
        scope === undefined ? question : { ...question, trackIds: scope };
      const ask = (question: Record<string, unknown>) =>
        invoke<SheetsAnswer>('sheets_get', scoped(question)).catch(() => null);
      const reply = await ask(questionOf(store.getState()));
      // ⚠ Nothing truer is known — or the desk follows another track since it asked.
      if (reply === null || scope !== slot.trackIds) return;
      const next = absorb(store.getState(), reply);
      store.setState(next, true);
      // ⚠ Named only and not held (dropped meanwhile): asked once more, whole.
      const missing =
        next.song === null ||
        reply.tracks.some(
          (t) => t.revision !== null && !next.tracks.some((h) => h.trackId === t.trackId),
        );
      if (missing) {
        const whole = await ask({});
        if (whole && scope === slot.trackIds) store.setState(absorb(EMPTY, whole), true);
      }
    }),
  };
  return slot;
}

const panel = slotOf(useSheetsData);
const desk = slotOf(useDeskSheets);

/** ⛔ **Asks `sheets_get` for the panel's tracks and takes the answer** — one out, one owed. */
export function refreshSheets(): Promise<void> {
  return panel.reading.run();
}

/**
 * ⛔ **Keeps `slot` in step with the project for as long as it is watched** — counted: the first
 * watcher starts the feeds (a share of the one clock feed, and a `sheets_get` whenever
 * `transport_get` names another arrangement), the last stops them; each start asks once, the
 * project having perhaps changed while nothing watched.
 */
function watch(slot: Slot): () => void {
  slot.watchers += 1;
  if (slot.watchers === 1) {
    const giveClock = shareScoreClock();
    const stopFollow = useScoreTransport.subscribe((state, before) => {
      if (state.state?.arrangementId !== before.state?.arrangementId) void slot.reading.run();
    });
    slot.stop = () => {
      giveClock();
      stopFollow();
    };
  }
  void slot.reading.run();
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    slot.watchers -= 1;
    if (slot.watchers === 0) {
      slot.stop?.();
      slot.stop = null;
    }
  };
}

/** ⛔⛔ **The Sheets panel's data, kept in step for as long as the panel shows.** */
export const watchSheets = (): (() => void) => watch(panel);

/**
 * ⛔⛔ **The stage's desk's data — `trackId`'s sheet and the song's maps — kept in step for as long
 * as the stage follows it.** Another track is asked for under its own id (an answer for the one
 * before is dropped); the maps held stay the song's meanwhile.
 */
export function watchDeskSheet(trackId: string): () => void {
  if (desk.trackIds?.[0] !== trackId) desk.trackIds = [trackId];
  return watch(desk);
}

/** ⚠ For the tests, which share one module between cases. */
export function resetSheetsForTest(): void {
  for (const slot of [panel, desk]) {
    slot.reading.reset();
    slot.store.setState(EMPTY, true);
  }
  desk.trackIds = undefined;
}
