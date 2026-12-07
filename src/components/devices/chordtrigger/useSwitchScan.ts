/**
 * ⛔⛔ **THE SCAN, RUNNING** — TASK-448: `scan.ts`'s steps driven by the switches and the clock.
 *
 * - **The clock**: in one-switch mode the highlight moves on every dwell, and starts its dwell
 *   again after a select.
 * - **A key switch** is heard by the face it scans (`onKeyDown` / `onKeyUp` on its play area):
 *   ⚠ the keys are the page's, so the face must hold the focus — choosing a scan mode puts it
 *   there. A held key's repeats are swallowed.
 * - **A MIDI switch** (a note or a controller) is asked for every [[POLL_MS]] while the scan
 *   listens to one (`scan_switches`, the port's own atomics), whatever has the focus.
 * - **Learn**: a click-to-arm toggle with no time limit — the next key (but Tab and Escape) or MIDI
 *   switch pressed becomes the switch; Escape gives up (FR-043).
 */

import { useCallback, useEffect, useRef, useState, type KeyboardEvent } from 'react';

import type { SwitchReading } from '../../../bindings/SwitchReading';
import { callBackend } from '../../../lib/backend';

import {
  advance,
  choose,
  litAt,
  sameSwitch,
  SCAN_START,
  switchesOf,
  useScan,
  type Lit,
  type ScanGroup,
  type ScanItem,
  type ScanPlace,
  type Switch,
  type SwitchRole,
} from './scan';

/** How often the MIDI switches are asked for, while the scan listens to one. */
export const POLL_MS = 40;

export interface SwitchScan {
  /** What is lit now, or `null` while the scan is off. */
  readonly lit: Lit | null;
  /** The play area's keys: `true` when the key was a switch, and taken. */
  readonly onKeyDown: (event: KeyboardEvent) => boolean;
  readonly onKeyUp: (event: KeyboardEvent) => boolean;
  /** Which switch is being learned, if one is. */
  readonly learning: SwitchRole | null;
  readonly learn: (role: SwitchRole | null) => void;
  /** ⚠ The face's own keys, heard first (the capture phase) while a switch is learned. */
  readonly onLearnKeyDown: (event: KeyboardEvent) => void;
  readonly onLearnKeyUp: (event: KeyboardEvent) => void;
  /** Back to the first group, anything held let go — for a mode just chosen. */
  readonly reset: () => void;
}

export function useSwitchScan(groups: readonly ScanGroup[]): SwitchScan {
  const mode = useScan((store) => store.mode);
  const dwell = useScan((store) => store.dwell);
  const single = useScan((store) => store.single);
  const next = useScan((store) => store.next);
  const select = useScan((store) => store.select);
  const [place, setPlace] = useState<ScanPlace>(SCAN_START);
  const [learning, setLearning] = useState<SwitchRole | null>(null);
  const [restart, setRestart] = useState(0);
  const groupsNow = useRef(groups);
  const placeNow = useRef(place);
  const learningNow = useRef(learning);
  const pressed = useRef<ScanItem | null>(null);
  const swallow = useRef<string | null>(null);

  useEffect(() => {
    groupsNow.current = groups;
  });
  useEffect(() => {
    learningNow.current = learning;
  }, [learning]);

  const move = useCallback((to: ScanPlace) => {
    placeNow.current = to;
    setPlace(to);
  }, []);

  const letGo = useCallback(() => {
    const item = pressed.current;
    pressed.current = null;
    item?.activate(false);
  }, []);

  /** ⛔ A switch went down or up, as the role it plays. */
  const press = useCallback(
    (role: SwitchRole, down: boolean) => {
      if (role === 'next') {
        if (down) move(advance(groupsNow.current, placeNow.current));
        return;
      }
      if (!down) {
        letGo();
        return;
      }
      letGo();
      const chosen = choose(groupsNow.current, placeNow.current);
      move(chosen.place);
      setRestart((count) => count + 1);
      if (chosen.item !== null) {
        pressed.current = chosen.item;
        chosen.item.activate(true);
      }
    },
    [letGo, move],
  );

  // ⛔ One switch: the highlight moves on by itself, every dwell.
  useEffect(() => {
    if (mode !== 'one') return undefined;
    const timer = window.setInterval(() => {
      move(advance(groupsNow.current, placeNow.current));
    }, dwell * 1000);
    return () => {
      window.clearInterval(timer);
    };
  }, [mode, dwell, restart, move]);

  // ⚠ Anything held is let go when the face goes.
  useEffect(() => letGo, [letGo]);

  const learned = useCallback((role: SwitchRole, held: Switch) => {
    useScan.getState().set({ [role]: held });
    setLearning(null);
  }, []);

  const modeSwitches = switchesOf({ mode, single, next, select });
  // ⛔ The MIDI switches, asked for while the scan listens to one (or learns).
  const listened = modeSwitches.filter(({ held }) => held.kind !== 'key');
  const asking = learning !== null || (mode !== 'off' && listened.length > 0);
  const askedKey = JSON.stringify(listened);
  useEffect(() => {
    if (!asking) return undefined;
    const roles = JSON.parse(askedKey) as { role: SwitchRole; held: Switch }[];
    const switches = roles.flatMap(({ held }) =>
      held.kind === 'key' ? [] : [{ kind: held.kind, number: held.number }],
    );
    let alive = true;
    let busy = false;
    let seen: SwitchReading | null = null;
    const timer = window.setInterval(() => {
      if (busy) return;
      busy = true;
      void callBackend<SwitchReading>('scan_switches', { switches }).then((now) => {
        busy = false;
        if (!alive || now === undefined) return;
        const before = seen;
        seen = now;
        if (before === null) return;
        const role = learningNow.current;
        if (role !== null) {
          if (now.count !== before.count && now.last !== null) {
            learned(role, { kind: now.last.kind, number: now.last.number });
          }
          return;
        }
        roles.forEach(({ role: plays }, at) => {
          const was = before.switches[at];
          const is = now.switches[at];
          if (was === undefined || is === undefined) return;
          if (is.presses > was.presses) {
            press(plays, true);
            if (!is.down) press(plays, false);
          } else if (was.down && !is.down) {
            press(plays, false);
          }
        });
      });
    }, POLL_MS);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [asking, askedKey, learned, press]);

  const roleOf = (code: string): SwitchRole | null =>
    modeSwitches.find(({ held }) => sameSwitch(held, { kind: 'key', code }))?.role ?? null;

  const onKey = (event: KeyboardEvent, down: boolean): boolean => {
    if (mode === 'off' || learning !== null) return false;
    const role = roleOf(event.code);
    if (role === null) return false;
    event.preventDefault();
    event.stopPropagation();
    if (!event.repeat) press(role, down);
    return true;
  };

  return {
    lit: mode === 'off' ? null : litAt(groups, place),
    onKeyDown: (event) => onKey(event, true),
    onKeyUp: (event) => onKey(event, false),
    learning,
    learn: setLearning,
    onLearnKeyDown: (event) => {
      const role = learning;
      if (role === null || event.key === 'Tab') return;
      event.preventDefault();
      event.stopPropagation();
      if (event.key === 'Escape') {
        setLearning(null);
        return;
      }
      swallow.current = event.code;
      learned(role, { kind: 'key', code: event.code });
    },
    onLearnKeyUp: (event) => {
      if (swallow.current !== event.code) return;
      swallow.current = null;
      event.preventDefault();
      event.stopPropagation();
    },
    reset: () => {
      letGo();
      move(SCAN_START);
    },
  };
}
