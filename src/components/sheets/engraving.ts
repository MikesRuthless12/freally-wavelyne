/**
 * ⛔⛔ **THE PANEL'S SHEETS, ENGRAVED ONCE AND KEPT** — Phase M4, TASK-393/394, TASK-397.
 *
 * Each sheet is engraved once (`sheetView`: its pages recorded, painted when wanted) and kept by
 * what it was made from (`SheetEntry.revision`, the language and the theme): the desk's small first
 * page and the reader's full-width pages are the same engraving (`SheetView.pinned`), never
 * engraved twice. A new revision is a new engraving; the old one is let go ([`keepOnly`]).
 *
 * # ⛔ Off every frame-critical path
 *
 * - **Behind the engraver's door** (`sheets/open.ts`' `loadSheets`): VexFlow loads the first time
 *   a sheet is wanted, never at cold start (`src/sheets/lazy.test.ts`).
 * - **The desk's sheets wait for an idle moment, one at a time, and never while the song plays**
 *   ([`engraveWhenIdle`], `lib/idle.ts`): an engraving is long work (TASK-397: four 16-bar sheets
 *   in ~100 ms, 200 bars in ~300 ms), and a song playing has a playhead, a stage and meters to
 *   draw every frame. ⚠ So a desk opened mid-song shows its sheets' names until the song stops.
 * - ⛔ **And a step at a time** (M4's `/simplify`, EFF#6): its setting out, its measuring, then
 *   each page, each step at an idle moment of its own (`sheetViewSteps`) — a whole song's score is
 *   never one long task that holds the page, however many tracks it sets.
 * - ⛔ **Measured once for its music** (EFF#5): the engraving is told its entry's revision
 *   (`SheetInput.musicKey`), so a new theme or language engraves it again without measuring it.
 * - **The reader's sheet is engraved at once** ([`engrave`]): the producer asked for it — one under
 *   way at idle moments is finished there and then.
 * - Never in a frame callback, and never on the audio thread: the score command answered the data
 *   on its own thread (`sheets_get`), and nothing here touches the engine.
 */

import { create } from 'zustand';

import { whenStill } from '../../lib/idle';
import type { SongMaps } from '../../score/lib/bridge-types';
import { scoreClock } from '../../score/state/transport';
import { loadSheets, type SheetsModule } from '../../sheets/open';
import type { SheetView } from '../../sheets/highlight';
import type { SheetWords } from '../../sheets/track';
import type { SheetEntry } from './entries';
import { soundingLines, taggedNotes, type SoundingLine, type TaggedNote } from './sounding';

/** A sheet engraved: its view (its pages, lit on demand) and its notes as the highlight reads them. */
export interface Engraving {
  readonly view: SheetView;
  readonly lines: readonly SoundingLine[];
  /** ⛔⛔ Its notes by the tag the engine plays them under (step 4: the reader follows these). */
  readonly tagged: ReadonlyMap<number, TaggedNote>;
}

/** The desk's small first page, in CSS pixels across. */
export const THUMB_CSS = 150;

/** The most engravings kept at once: the current ones are kept anyway ([`keepOnly`]). */
const MOST_KEPT = 64;

/** Engraved, by key. */
const made = new Map<string, Engraving>();
/** On their way, by key. */
const making = new Map<string, Promise<Engraving>>();
/** Why a key could not be engraved, by key. */
const failed = new Map<string, string>();
/**
 * ⛔ Under way a step at a time, by key — from the moment it is asked, while the engraver's door
 * still loads included: to finish it now (the reader asked), or to let it go.
 *
 * ⚠ The reader's hurry is the engraving's own (398.2 T3): it was a key set that only a stepped
 * engraving cleared, so the reader asking twice for one engraved at once left the key there for
 * good, and the next time that sheet waited for the desk it was engraved whole in one task.
 */
const stepping = new Map<string, { finish: () => void; drop: () => void }>();

/** ⚠ Bumped as each engraving lands or fails: what the panel redraws on. */
export const useEngravings = create<{ landed: number }>(() => ({ landed: 0 }));
const landed = () => useEngravings.setState((state) => ({ landed: state.landed + 1 }));

/** What engraving `entry` needs that the panel knows: the maps, the words, the width. */
export interface EngraveAsk {
  readonly entry: SheetEntry;
  readonly maps: SongMaps;
  readonly words: (sheets: SheetsModule) => SheetWords;
  /** Also what the key says: the language and the theme the page is drawn in. */
  readonly key: string;
}

/** The key `entry` is kept by in `language` and `theme`. */
export const keyOf = (entry: SheetEntry, language: string, theme: string): string =>
  `${entry.revision}|${language}|${theme}`;

/** The device pixels the desk's first page is painted at. */
const thumbWidth = () => Math.round(THUMB_CSS * (window.devicePixelRatio || 1));

/**
 * ⛔ `entry`'s engraving, a step at a time: its input for the engraver — the full score, a track's
 * sheet, or a lead sheet — measured once for its music (`musicKey`: its revision).
 */
function* buildSteps(sheets: SheetsModule, ask: EngraveAsk): Generator<void, Engraving> {
  const { entry, maps } = ask;
  const words = ask.words(sheets);
  const look = sheets.paperLook(getComputedStyle(document.documentElement));
  const [first] = entry.tracks;
  if (first === undefined) throw new Error('a sheet with no track to set');
  const input = {
    ...(entry.kind === 'score'
      ? sheets.scoreInput(entry.tracks, maps, words, look)
      : entry.kind === 'lead'
        ? sheets.leadInput(first, entry.chords, maps, words, look)
        : sheets.trackInput(first, maps, words, look)),
    musicKey: entry.revision,
  };
  // ⛔ The notes lit under the ids the sheet engraved them by (a full score's, each track's own).
  return {
    view: yield* sheets.sheetViewSteps(input, thumbWidth(), look),
    lines: soundingLines(entry.tracks, input.noteOffsets),
    tagged: taggedNotes(entry.tracks, input.noteOffsets),
  };
}

/** Every step of `steps`, at once. */
function finished<T>(steps: Generator<void, T>): T {
  for (;;) {
    const step = steps.next();
    if (step.done) return step.value;
  }
}

/** `key`'s engraving, if it is made. */
export function engravedNow(key: string): Engraving | undefined {
  return made.get(key);
}

/** Why `key` could not be engraved, if it could not. */
export function engraveFailed(key: string): string | undefined {
  return failed.get(key);
}

/** ⛔ `next`, on its way to being `key`'s engraving: kept when it lands, said when it fails. */
function track(key: string, next: Promise<Engraving>): Promise<Engraving> {
  making.set(key, next);
  next.then(
    (engraving) => {
      if (making.get(key) !== next) return;
      making.delete(key);
      made.set(key, engraving);
      trim();
      landed();
    },
    (error: unknown) => {
      if (making.get(key) !== next) return;
      making.delete(key);
      failed.set(key, error instanceof Error ? error.message : String(error));
      console.error('a sheet could not be engraved', error);
      landed();
    },
  );
  return next;
}

/** ⛔ **Engraves `ask` now** (the reader's sheet), or hands back the one made or on its way. */
export function engrave(ask: EngraveAsk): Promise<Engraving> {
  const done = made.get(ask.key);
  if (done !== undefined) return Promise.resolve(done);
  const pending = making.get(ask.key);
  if (pending !== undefined) {
    // ⛔ Under way at idle moments: finished now — or as soon as its steps begin. ⚠ One engraved
    // at once is already being finished: nothing to hurry.
    stepping.get(ask.key)?.finish();
    return pending;
  }
  failed.delete(ask.key);
  const next: Promise<Engraving> = loadSheets().then((sheets) => {
    // ⛔ Let go while the engraver's door loaded ([`keepOnly`]): never engraved.
    if (making.get(ask.key) !== next) throw new Error('let go');
    return finished(buildSteps(sheets, ask));
  });
  return track(ask.key, next);
}

/**
 * ⛔ `ask` engraved a step at a time (EFF#6), each step at an idle moment while the song is still;
 * [`engrave`] finishes it at once, [`keepOnly`] lets it go.
 */
function engraveInSteps(ask: EngraveAsk): Promise<Engraving> {
  const { key } = ask;
  failed.delete(key);
  // ⛔ Until its steps begin (the engraver's door still loading), a hurry is remembered and a let
  // go is a flag: one let go is never engraved, nor lands.
  let hurried = false;
  let dropped = false;
  let begun: { finish: () => void; drop: () => void } | null = null;
  const under = {
    finish: () => {
      if (begun === null) hurried = true;
      else begun.finish();
    },
    drop: () => {
      dropped = true;
      forget();
      begun?.drop();
    },
  };
  /** Off the list of those under way: landed, failed or let go. */
  const forget = () => {
    if (stepping.get(key) === under) stepping.delete(key);
  };
  stepping.set(key, under);
  const next = loadSheets().then(
    (sheets) =>
      new Promise<Engraving>((resolve, reject) => {
        if (dropped) {
          reject(new Error('let go'));
          return;
        }
        const steps = buildSteps(sheets, ask);
        let cancel = () => {};
        /** One step; whether the engraving is over (landed or failed). */
        const step = (): boolean => {
          try {
            const result = steps.next();
            if (!result.done) return false;
            resolve(result.value);
          } catch (error) {
            reject(error instanceof Error ? error : new Error(String(error)));
          }
          forget();
          cancel();
          return true;
        };
        const later = () => {
          cancel = whenStill(
            () => {
              if (!step()) later();
            },
            () => scoreClock.running,
          );
        };
        begun = {
          finish: () => {
            while (!step());
          },
          drop: () => {
            cancel();
            reject(new Error('let go'));
          },
        };
        if (hurried) begun.finish();
        else later();
      }),
  );
  // ⚠ A door that failed to load ends it too.
  next.then(forget, forget);
  return track(key, next);
}

/** The oldest engravings let go past [`MOST_KEPT`]. */
function trim(): void {
  for (const key of made.keys()) {
    if (made.size <= MOST_KEPT) return;
    made.delete(key);
  }
}

/** ⛔ Every engraving but `keys`' let go: a sheet whose track changed is engraved again. */
export function keepOnly(keys: ReadonlySet<string>): void {
  for (const key of [...made.keys()]) if (!keys.has(key)) made.delete(key);
  for (const key of [...failed.keys()]) if (!keys.has(key)) failed.delete(key);
  // ⚠ One under way and no longer wanted — its steps begun, or the engraver's door still loading
  // (398.2 T3) — let go: never engraved, never landed (`making` forgets it, so `track` keeps none).
  for (const key of [...making.keys()]) {
    if (keys.has(key)) continue;
    making.delete(key);
    stepping.get(key)?.drop();
  }
  for (let i = waiting.length - 1; i >= 0; i--)
    if (!keys.has(waiting[i]!.key)) waiting.splice(i, 1);
}

/** The desk's sheets waiting for an idle moment, in the tray's order. */
const waiting: EngraveAsk[] = [];
let scheduled = false;

/** One waiting sheet engraved, a step at each idle moment while the song is still. */
function pump(): void {
  if (scheduled || waiting.length === 0) return;
  scheduled = true;
  whenStill(
    () => {
      scheduled = false;
      const next = waiting.shift();
      if (next === undefined) return;
      void engraveInSteps(next)
        .catch(() => undefined)
        .finally(pump);
    },
    () => scoreClock.running,
  );
}

/**
 * ⛔ **The desk's sheets, engraved when the page is idle and the song still**, one at a time, in
 * the order given; one made, on its way or failed is not asked again.
 */
export function engraveWhenIdle(asks: readonly EngraveAsk[]): void {
  for (const ask of asks) {
    if (made.has(ask.key) || making.has(ask.key) || failed.has(ask.key)) continue;
    if (waiting.some((held) => held.key === ask.key)) continue;
    waiting.push(ask);
  }
  pump();
}

/** ⚠ For the tests, which share one module between cases. */
export function resetEngravingsForTest(): void {
  for (const under of [...stepping.values()]) under.drop();
  stepping.clear();
  made.clear();
  making.clear();
  failed.clear();
  waiting.length = 0;
  scheduled = false;
  useEngravings.setState({ landed: 0 });
}
