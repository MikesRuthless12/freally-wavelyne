/**
 * ⛔⛔ **SWITCH SCANNING, ONE SWITCH OR TWO** — TASK-448 (Freally Playmaker's plan, its FR-042 and
 * FR-043: *"Single-switch and two-switch scan modes (auto-scan with adjustable dwell 0.5–5 s;
 * step-scan with Next/Select), driving any control"*; *"No control requires holding,
 * double-clicking, dragging at speed, or acting within a time limit"*).
 *
 * ▶ Wavelyne Chord Trigger's face is laid out as groups of targets (its chords, its control keys,
 * the library's slots, its notes and its actions). The scan steps through the **groups**; a select
 * goes into one and steps through its **targets**, the last stop of each group being *back to the
 * groups* — row-and-column scanning, so a long group never costs a full lap of everything.
 *
 * - **One switch** (auto-scan): the highlight moves on by itself every dwell (0.5–5 s, 1.5 s
 *   until changed); the switch selects what is lit, and the dwell starts again from there.
 * - **Two switches** (step-scan): one moves the highlight on, one selects — no time limit at all.
 * - ⛔ **A select is a press**: the target's own down on the switch's down and its up on the
 *   switch's up, so a chord sounds while the switch is held — and with Latch on, a tap holds it.
 * - A switch is a key on the computer keyboard (Space, Enter, or any learned), or a MIDI note or
 *   controller (`wavelyne_app::scanswitch`).
 *
 * ⚠ The settings are the player's, not the project's: they last the session, in this store, for
 * every Chord Trigger on screen.
 */

import { create } from 'zustand';

/** How the scan runs. */
export type ScanMode = 'off' | 'one' | 'two';

/** ⛔ A switch: a key by its `code` (where it is, whatever it prints), or a MIDI note or controller. */
export type Switch =
  | { readonly kind: 'key'; readonly code: string }
  | { readonly kind: 'note' | 'cc'; readonly number: number };

/** Which of the scan's switches. */
export type SwitchRole = 'single' | 'next' | 'select';

/** The dwell's range and its first value, in seconds (FR-042). */
export const DWELL_MIN_S = 0.5;
export const DWELL_MAX_S = 5;
const DWELL_DEFAULT_S = 1.5;

export interface ScanSettings {
  readonly mode: ScanMode;
  /** How long the auto-scan rests on each target, in seconds. */
  readonly dwell: number;
  /** One-switch mode's switch. */
  readonly single: Switch;
  /** Two-switch mode's: the one that moves on … */
  readonly next: Switch;
  /** … and the one that selects. */
  readonly select: Switch;
  /** ⛔ FR-040's Accessibility size: the targets larger and the type 125 %. */
  readonly large: boolean;
}

export const SCAN_DEFAULTS: ScanSettings = {
  mode: 'off',
  dwell: DWELL_DEFAULT_S,
  single: { kind: 'key', code: 'Space' },
  next: { kind: 'key', code: 'Space' },
  select: { kind: 'key', code: 'Enter' },
  large: false,
};

interface ScanStore extends ScanSettings {
  readonly set: (change: Partial<ScanSettings>) => void;
}

/** ⛔ The scan's settings, for the session. */
export const useScan = create<ScanStore>((set) => ({
  ...SCAN_DEFAULTS,
  set: (change) => {
    set((held) => ({
      ...change,
      dwell: Math.min(DWELL_MAX_S, Math.max(DWELL_MIN_S, change.dwell ?? held.dwell)),
    }));
  },
}));

/** ⛔ One target the scan can light: its name, whether it can be chosen, and what choosing does. */
export interface ScanItem {
  readonly id: string;
  readonly label: string;
  readonly disabled?: boolean;
  /** Its press (`true`) and its release (`false`). */
  readonly activate: (down: boolean) => void;
}

/** ⛔ A group of targets, named. */
export interface ScanGroup {
  readonly id: string;
  readonly label: string;
  readonly items: readonly ScanItem[];
}

/**
 * Where the scan is: on a group, or on one of its targets — `item === items.length` being the
 * group's last stop, *back to the groups*.
 */
export interface ScanPlace {
  readonly level: 'groups' | 'items';
  readonly group: number;
  readonly item: number;
}

export const SCAN_START: ScanPlace = { level: 'groups', group: 0, item: 0 };

const usable = (group: ScanGroup | undefined): boolean =>
  group?.items.some((item) => item.disabled !== true) === true;

/** The first usable group at or after `from`, wrapping, or `null` when none is. */
function groupFrom(groups: readonly ScanGroup[], from: number): number | null {
  for (let step = 0; step < groups.length; step += 1) {
    const at = (((from + step) % groups.length) + groups.length) % groups.length;
    if (usable(groups[at])) return at;
  }
  return null;
}

/** ⚠ A place made good against the groups as they are now (a target may have gone or been disabled). */
export function settle(groups: readonly ScanGroup[], place: ScanPlace): ScanPlace {
  const group = groups[place.group];
  if (group === undefined || !usable(group)) {
    return { level: 'groups', group: groupFrom(groups, place.group) ?? 0, item: 0 };
  }
  if (place.level === 'groups') return place;
  const at = Math.min(place.item, group.items.length);
  if (at < group.items.length && group.items[at]?.disabled === true) {
    return { ...place, item: group.items.length };
  }
  return { ...place, item: at };
}

/** ⛔ **The highlight moved on** — the next usable group, or the group's next target (or *back*). */
export function advance(groups: readonly ScanGroup[], from: ScanPlace): ScanPlace {
  const place = settle(groups, from);
  if (place.level === 'groups') {
    const next = groupFrom(groups, place.group + 1);
    return next === null ? place : { level: 'groups', group: next, item: 0 };
  }
  const items = groups[place.group]?.items ?? [];
  const stops = items.length + 1;
  for (let step = 1; step <= stops; step += 1) {
    const at = (place.item + step) % stops;
    if (at === items.length || items[at]?.disabled !== true) return { ...place, item: at };
  }
  return place;
}

/**
 * ⛔ **A select**: into a group (its first usable target), back out of one, or a target chosen —
 * answered with the place after it and the target to press, if any.
 */
export function choose(
  groups: readonly ScanGroup[],
  from: ScanPlace,
): { place: ScanPlace; item: ScanItem | null } {
  const place = settle(groups, from);
  const items = groups[place.group]?.items ?? [];
  if (place.level === 'groups') {
    if (!usable(groups[place.group])) return { place, item: null };
    const first = items.findIndex((item) => item.disabled !== true);
    return { place: { level: 'items', group: place.group, item: first }, item: null };
  }
  if (place.item >= items.length) {
    return { place: { level: 'groups', group: place.group, item: 0 }, item: null };
  }
  const item = items[place.item];
  return { place, item: item === undefined || item.disabled === true ? null : item };
}

/** ⛔ What is lit: a group, a target, or a group's *back* stop. */
export interface Lit {
  readonly kind: 'group' | 'item' | 'back';
  readonly id: string;
  readonly label: string;
}

/**
 * ⚠ `lit` as the `data-scan` of the element `id` names: a target (`item`) is ringed only when it
 * is lit itself, a group only when it is lit as a group (`on`) or as its *back* stop (`back`).
 */
export function scanMark(
  lit: Lit | null,
  id: string,
  level: 'item' | 'group',
): 'on' | 'back' | undefined {
  if (lit === null || lit.id !== id) return undefined;
  if (level === 'item') return lit.kind === 'item' ? 'on' : undefined;
  if (lit.kind === 'item') return undefined;
  return lit.kind === 'back' ? 'back' : 'on';
}

export function litAt(groups: readonly ScanGroup[], from: ScanPlace): Lit | null {
  const place = settle(groups, from);
  const group = groups[place.group];
  if (group === undefined || !usable(group)) return null;
  if (place.level === 'groups') return { kind: 'group', id: group.id, label: group.label };
  const item = group.items[place.item];
  if (item === undefined) return { kind: 'back', id: group.id, label: group.label };
  return { kind: 'item', id: item.id, label: item.label };
}

/** Whether two switches are the same one. */
export function sameSwitch(a: Switch, b: Switch): boolean {
  if (a.kind === 'key' || b.kind === 'key') {
    return a.kind === 'key' && b.kind === 'key' && a.code === b.code;
  }
  return a.kind === b.kind && a.number === b.number;
}

/** The switches the mode listens to, each with what it does. */
export function switchesOf(
  settings: Pick<ScanSettings, 'mode' | 'single' | 'next' | 'select'>,
): readonly { role: SwitchRole; held: Switch }[] {
  if (settings.mode === 'one') return [{ role: 'single', held: settings.single }];
  if (settings.mode === 'two') {
    return [
      { role: 'next', held: settings.next },
      { role: 'select', held: settings.select },
    ];
  }
  return [];
}

/** ⛔ A key switch's legend, from its `code`: `KeyA` → `A`, `Digit1` → `1`, `Space` as it is. */
export function keyLegend(code: string): string {
  const letter = /^Key([A-Z])$/.exec(code);
  if (letter !== null) return letter[1] ?? code;
  const digit = /^(?:Digit|Numpad)(\d)$/.exec(code);
  if (digit !== null) return digit[1] ?? code;
  return code;
}
