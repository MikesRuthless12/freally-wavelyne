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
 *
 * ⛔⛔ **IT SHIPPED WITH NOTHING CALLING IT, AND THAT IS INSTANCE SEVEN.**
 * EXP-01 landed this module and EXP-02 landed `LocationBar`, both green, both
 * ticked — and the only importers either had were their own tests. The product
 * meanwhile ran `state/browser.ts`, whose Back was **the two-array `pop` shape
 * the header above warns about**, so the shipped browser had exactly the defect
 * this module was written to replace while this module sat beside it passing.
 * ⚠ **A test is not a caller.** Wired up 2026-09-02; do not let it come loose
 * again — `grep` for the importers before ticking a box that says "built".
 */

import type { Place } from '../../bindings/Place';

/**
 * ⚠ Fifty is what Freally MIDI Master ships, and the bound exists because the
 * list only ever grows: a producer clicking between two folders for an hour
 * would otherwise carry every visit.
 */
export const HISTORY_LIMIT = 50;

/**
 * One of three places the pane can be.
 *
 * ⛔⛔ **`Place` COMES FROM THE BINDINGS, AND THAT IS THE WHOLE POINT.** This
 * module first declared its own `DeviceCategoryId` —
 * `'audio-effects' | 'instruments' | 'midi-effects' | 'plug-ins'` — written from
 * § 1 of the spec, while the product had been shipping `Place`
 * (`'audioEffects' | 'instruments' | 'midiEffects' | 'plugins' | 'drumPacks'`)
 * generated from Rust all along. **Two vocabularies for one idea, differing in
 * spelling AND in count**, and neither one knew about the other.
 *
 * ⚠ **The generated type wins, always.** `Place::ALL` in
 * `crates/wavelyne-app/src/preview.rs` is the roster's own answer to *"what places
 * are there"*; anything hand-written here is a copy that can only drift from
 * it, and the copy was already wrong — it had four entries against the
 * product's five, so a history built on it could not represent Drum Packs at
 * all. ▶ Same rule the synth crate follows: author once, adapt the wrapper.
 *
 * ⚠ **A folder is keyed by PATH, not by an invented `rootId`.** The backend
 * opens folders by path (`preview_browse`), so an id would only have to be
 * mapped back into one — a second identity for a folder that already has one.
 */
export type Destination =
  | { kind: 'categories' }
  | { kind: 'folder'; path: string }
  | {
      kind: 'place';
      place: Place;
      /**
       * ⛔⛔ **A FOLDER INSIDE A PLACE** — TASK-382, § 8.13's *"categories,
       * folders and chips"*: a family inside an instrument shelf (*Keys* inside
       * *Factory Expansion 2*), a producer's own folder inside *My Sounds*.
       *
       * ⚠ **A destination, not a filter**, which is this module's first rule:
       * opening one changes what the pane is ABOUT and Back returns to the
       * shelf. The family chips beside the list stay what they are — a
       * narrowing of wherever you are, several at once.
       *
       * ⚠ Absent at a place's root. Optional rather than `null`, so every
       * destination written before folders existed is still one.
       */
      folder?: string;
    };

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
  if (a.kind === 'folder' && b.kind === 'folder') return a.path === b.path;
  // ⚠ The folder too: *Keys* and *Pads* inside one shelf are two places to be.
  if (a.kind === 'place' && b.kind === 'place') {
    return a.place === b.place && (a.folder ?? null) === (b.folder ?? null);
  }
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

/**
 * ⛔ **A place's folders, each with how many it holds** — TASK-382: a shelf's
 * families, *My Sounds*' own folders. One per distinct name (an empty one is
 * no folder), sorted by the producer's own language.
 *
 * ⚠ Counted on whatever the caller hands in — the place's whole roster, never
 * what the chips leave — so a folder's number says what is in it.
 */
export function foldersOf(names: readonly string[], language: string): [string, number][] {
  const counted = new Map<string, number>();
  for (const name of names) {
    if (name === '') continue;
    counted.set(name, (counted.get(name) ?? 0) + 1);
  }
  return [...counted.entries()].sort(([a], [b]) =>
    a.localeCompare(b, language, { sensitivity: 'base' }),
  );
}
