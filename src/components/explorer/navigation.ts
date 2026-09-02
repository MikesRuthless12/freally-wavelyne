/**
 * Where the browser is, and how it got there — EXP-01.
 *
 * ⛔⛔ **THE HISTORY IS A CURSOR INTO A LIST, NOT A STACK OF ONE.**
 * `docs/build-explorer-prompts.md` § 0: *"it needs to work like an 'Undo/Redo'
 * feature except you are going back and forth from the 'Categories' to the
 * actual 'Explorer'."* Every rule below falls out of that one sentence, and the
 * shape that fails is always the same — a `pop`-shaped Back, which passes four
 * of the six rules and makes Forward impossible.
 *
 * ⚠ **A location is not a filter.** Filtering narrows what is on screen and
 * leaves you where you are; navigating changes where you are and is undoable
 * with an arrow. Anything that changes what the pane is *about* belongs here.
 *
 * ⛔ **This module has no UI and no React.** It is the state EXP-02's location
 * bar and EXP-03's Categories screen are both drawn from, and § 2's closing rule
 * is that the current destination is the *single* source of truth for what the
 * pane draws — a second "active root" beside it is two values that can disagree.
 */

/**
 * ⚠ Fifty is what Freally MIDI Master ships, and the bound exists because the
 * list only ever grows: a producer clicking between two folders for an hour
 * would otherwise carry every visit.
 */
export const HISTORY_LIMIT = 50;

/**
 * The four categories of § 1, in the alphabetical order they are shown in.
 *
 * ⚠ **These are producer-facing names, not the registry's.** `audio-effects`
 * covers `Category::CoreEffect` *and* `Category::Signature` — "signature" is a
 * claim this project makes about a device, not a place anyone looks for a
 * compressor — and `midi-effects` is `Category::NoteEffect`, because that is
 * what every DAW calls them.
 */
export type DeviceCategoryId = 'audio-effects' | 'instruments' | 'midi-effects' | 'plug-ins';

/** One of three places the pane can be. */
export type Destination =
  | { kind: 'categories' }
  | { kind: 'folder'; rootId: string }
  | { kind: 'category'; category: DeviceCategoryId };

export interface History {
  readonly entries: readonly Destination[];
  readonly cursor: number;
}

/**
 * ⚠ **By value, not by identity.** A destination rebuilt from a click handler is
 * a new object every render, and rule 3 is about *where you are*, not which
 * object said so.
 */
export const sameDestination = (a: Destination, b: Destination): boolean => {
  if (a.kind !== b.kind) return false;
  if (a.kind === 'folder' && b.kind === 'folder') return a.rootId === b.rootId;
  if (a.kind === 'category' && b.kind === 'category') return a.category === b.category;
  return true;
};

export const initialHistory = (): History => ({
  entries: [{ kind: 'categories' }],
  cursor: 0,
});

/**
 * ⛔ **Falls back to home rather than to `undefined`.** `noUncheckedIndexedAccess`
 * is on, and it is right to be: the cursor and the array are two values that
 * must agree, and the bound in `navigate` is exactly where they could stop
 * agreeing. ⚠ Home is the honest answer to "where am I?" when the history has
 * been corrupted — `undefined` is how a missing value becomes a crash three
 * components away, which `preferences.ts` already says at length.
 */
export const current = (h: History): Destination => h.entries[h.cursor] ?? { kind: 'categories' };

export const atCategories = (h: History): boolean => current(h).kind === 'categories';

/** Rule 4 — always answerable, so the arrow can be disabled rather than removed. */
export const canGoBack = (h: History): boolean => h.cursor > 0;

export const canGoForward = (h: History): boolean => h.cursor < h.entries.length - 1;

/**
 * Go somewhere.
 *
 * ⛔ **Rule 3 first**: arriving where you already are is not a visit. Clicking
 * the same folder twice must not make Back need two presses — that is "the
 * button did nothing", arriving one press later.
 *
 * ⛔ **Rule 2**: a new destination truncates everything after the cursor. Go
 * back to Categories, open a *different* folder, and the one you came from is no
 * longer "forward" — forward has to mean the branch you are actually on, or the
 * right arrow sends the producer somewhere they have never been.
 */
export const navigate = (h: History, to: Destination): History => {
  if (sameDestination(current(h), to)) return h;

  const kept = h.entries.slice(0, h.cursor + 1);
  const entries = [...kept, to];

  // ⛔ **Rule 5, and the cursor moves with the window.** Dropping the oldest
  // without adjusting the cursor walks it off the end and Back stops working —
  // the bound is why `cursor` is stored rather than derived from the length.
  const overflow = Math.max(0, entries.length - HISTORY_LIMIT);
  return {
    entries: overflow > 0 ? entries.slice(overflow) : entries,
    cursor: entries.length - 1 - overflow,
  };
};

/**
 * ⛔ **Rule 1 — the cursor moves and the entries do not.** This is the whole
 * difference from a stack: the forward entries stay exactly where they are so
 * Forward can return to them. *"The right arrow takes you back forward to where
 * you were last."*
 */
export const goBack = (h: History): History =>
  canGoBack(h) ? { entries: h.entries, cursor: h.cursor - 1 } : h;

export const forward = (h: History): History =>
  canGoForward(h) ? { entries: h.entries, cursor: h.cursor + 1 } : h;
