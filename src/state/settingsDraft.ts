/**
 * ⛔⛔ **SETTINGS: NOTHING IS SAVED UNTIL APPLY OR OK** — the owner, 2026-11-17: *"there should be
 * an "OK", "Apply" and "Cancel" button for the settings just like Sourcerer, so it doesn't apply
 * any settings unless you actually mean to change them"*; *"all my apps should have the "Restore
 * Defaults" and "OK", "Apply" and "Cancel" buttons for their settings"* (Freally Sourcerer is the
 * reference: `settings_dialog.svelte.ts`).
 *
 * ▶ The draft every Settings panel writes to. A panel STAGES a change (`stageSetting`): its value is
 * what the panel shows (`draftOf`), its `commit` is the write it used to make at once, and a look
 * (the theme, the motion, the language) is `preview`ed on the page while it is chosen. Apply runs
 * every commit, in the order staged; Cancel, and every other way of closing, runs no commit and
 * puts every preview back (`revert`). Restore Defaults runs the open panel's restorer, which stages
 * its defaults like any other change.
 *
 * ⛔ The four holes the reference had (Sourcerer's session, the same morning), each held by
 * `settingsDraft.test.ts`: Apply moves the point Cancel goes back to (what is applied is no longer
 * staged, so nothing reverts it); Restore Defaults then Apply writes the defaults (they replace
 * whatever was staged under the same key); closing by any door is Cancel (`Settings.tsx`); a
 * cancel re-shows what was in effect for every preview.
 *
 * ⚠ Actions are not settings and are not staged: *Check for updates*, *Scan*, *Send report* run
 * when pressed, as they always did.
 */
import { useCallback, useEffect, useRef } from 'react';
import { create } from 'zustand';

import type { SettingsSectionId } from './layout';
import { DEFAULTS, usePreferences, type Preferences } from './preferences';

/** How a staged change is written, previewed and put back. */
export interface StageOptions {
  /** The write the panel used to make at once: run by Apply, never before. */
  readonly commit: () => unknown;
  /** Shows the change on the page while it is chosen (a look), without saving it. */
  readonly preview?: () => void;
  /** Puts the page back as what is in effect shows it: run by Cancel after a preview. */
  readonly revert?: () => void;
  /**
   * What is in effect now. A change staged back to it is no change: it leaves the draft (and
   * puts its preview back).
   */
  readonly live?: unknown;
}

interface Staged extends StageOptions {
  readonly panel: SettingsSectionId;
  readonly value: unknown;
}

interface SettingsDraftState {
  /** Every staged change, by key, in the order first staged. */
  readonly staged: ReadonlyMap<string, Staged>;
  /** Each panel's Restore Defaults: stages its defaults. A panel with none has no entry. */
  readonly restorers: ReadonlyMap<SettingsSectionId, () => void>;
  /** A panel offers its Restore Defaults while it is shown (`useRestoreDefaults`). */
  readonly register: (panel: SettingsSectionId, restore: () => void) => () => void;
}

export const useSettingsDraft = create<SettingsDraftState>((set, get) => ({
  staged: new Map(),
  restorers: new Map(),
  register: (panel, restore) => {
    set({ restorers: new Map(get().restorers).set(panel, restore) });
    return () => {
      if (get().restorers.get(panel) !== restore) return;
      const next = new Map(get().restorers);
      next.delete(panel);
      set({ restorers: next });
    };
  },
}));

/** Same, for a staged value against what is in effect: by value, records and lists included. */
function same(a: unknown, b: unknown): boolean {
  return a === b || JSON.stringify(a) === JSON.stringify(b);
}

/**
 * Stages `value` for `key` on `panel`: shown at once, previewed if it is a look, written by Apply.
 * ⚠ Staged again, the last value and its commit win, and a preview is put back once, to what was
 * in effect before the first.
 */
export function stageSetting(
  panel: SettingsSectionId,
  key: string,
  value: unknown,
  options: StageOptions,
): void {
  const staged = new Map(useSettingsDraft.getState().staged);
  const earlier = staged.get(key);
  if ('live' in options && same(value, options.live)) {
    staged.delete(key);
    useSettingsDraft.setState({ staged });
    (earlier?.revert ?? options.revert)?.();
    return;
  }
  // ⚠ The first revert is kept: it puts back what was in effect before anything was staged.
  const revert = earlier?.revert ?? options.revert;
  staged.set(key, { ...options, ...(revert === undefined ? {} : { revert }), panel, value });
  useSettingsDraft.setState({ staged });
  options.preview?.();
}

/** Takes `key` out of the draft (its preview put back): a staged change undone before Apply. */
export function unstageSetting(key: string): void {
  const staged = new Map(useSettingsDraft.getState().staged);
  const change = staged.get(key);
  if (change === undefined) return;
  staged.delete(key);
  useSettingsDraft.setState({ staged });
  change.revert?.();
}

/** The staged value of `key` (`{ value }`), or `undefined` when nothing is staged for it. */
export function draftOf(key: string): { readonly value: unknown } | undefined {
  const staged = useSettingsDraft.getState().staged.get(key);
  return staged === undefined ? undefined : { value: staged.value };
}

/** A panel's view of `key`: what is staged for it, else `live`. Re-renders as the draft moves. */
export function useDraft<T>(key: string, live: T): T {
  const staged = useSettingsDraft((state) => state.staged.get(key));
  return staged === undefined ? live : (staged.value as T);
}

/** The panels with a change staged on them, for the dot on each and the Apply that lights. */
export function dirtyPanels(): ReadonlySet<SettingsSectionId> {
  return new Set([...useSettingsDraft.getState().staged.values()].map((each) => each.panel));
}

/**
 * Writes every staged change, in the order staged. Answers the keys whose write failed, which stay
 * staged (so the panel still shows them, and Apply can be pressed again).
 */
export async function applySettings(): Promise<string[]> {
  const failed: string[] = [];
  for (const [key, change] of useSettingsDraft.getState().staged) {
    try {
      await change.commit();
      const staged = new Map(useSettingsDraft.getState().staged);
      // ⚠ Only if nothing newer was staged under it while it was being written.
      if (staged.get(key) === change) staged.delete(key);
      useSettingsDraft.setState({ staged });
    } catch {
      failed.push(key);
    }
  }
  return failed;
}

/** Throws the draft away and puts every preview back. Nothing is written. */
export function cancelSettings(): void {
  const staged = [...useSettingsDraft.getState().staged.values()];
  useSettingsDraft.setState({ staged: new Map() });
  // ⚠ Last staged first, as undo would.
  for (const change of staged.reverse()) change.revert?.();
}

/** Restore Defaults: stages `panel`'s defaults. Nothing for a panel with no settings. */
export function restoreDefaults(panel: SettingsSectionId): void {
  useSettingsDraft.getState().restorers.get(panel)?.();
}

/** Stages preference `key` at `next` for `panel`: written by Apply through the store's `update`. */
export function stagePreference<K extends keyof Preferences>(
  panel: SettingsSectionId,
  key: K,
  next: Preferences[K],
  look?: { readonly preview: () => void; readonly revert: () => void },
): void {
  stageSetting(panel, `pref.${key}`, next, {
    live: usePreferences.getState()[key],
    commit: () => {
      usePreferences.getState().update({ [key]: next });
    },
    ...(look ?? {}),
  });
}

/**
 * ⛔ A panel's view of preference `key` and its setter: what is staged, else what is in effect; a
 * change is staged, never written (Apply writes it).
 */
export function usePreferenceDraft<K extends keyof Preferences>(
  panel: SettingsSectionId,
  key: K,
): readonly [Preferences[K], (next: Preferences[K]) => void] {
  const live = usePreferences((state) => state[key]);
  const value = useDraft<Preferences[K]>(`pref.${key}`, live);
  const set = useCallback(
    (next: Preferences[K]) => {
      stagePreference(panel, key, next);
    },
    [panel, key],
  );
  return [value, set];
}

/**
 * ⛔ A panel's Restore Defaults, offered while it is shown: stages `keys`' defaults (`DEFAULTS`),
 * and whatever else `more` stages (a setting kept outside the preferences).
 */
export function useRestoreDefaults(
  panel: SettingsSectionId,
  keys: readonly (keyof Preferences)[],
  more?: () => void,
): void {
  const restore = useRef(more);
  restore.current = more;
  const list = keys.join(',');
  useEffect(
    () =>
      useSettingsDraft.getState().register(panel, () => {
        for (const key of list === '' ? [] : (list.split(',') as (keyof Preferences)[])) {
          stagePreference(panel, key, DEFAULTS[key]);
        }
        restore.current?.();
      }),
    [panel, list],
  );
}
