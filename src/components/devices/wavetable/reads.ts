/**
 * ⛔ **What the face asks the app for, and asks again when it moves** (TASK-674): an oscillator's
 * table (`wavetable_table`) and the synth's shapes (`wavetable_curves`). ⚠ Only the newest answer
 * lands; each follows the project through the open panel (`whenOpenPanelFollows`).
 */

import { useCallback, useEffect, useRef, useState } from 'react';

import type { CurvesView } from '../../../bindings/CurvesView';
import type { TableView } from '../../../bindings/TableView';
import { callBackend } from '../../../lib/backend';
import { whenOpenPanelFollows } from '../openPanel';

/** How many frames the stack draws at most, and the points each. */
const STACK_FRAMES = 48;
const STACK_POINTS = 128;

/**
 * ⛔ **An oscillator's table, read again whenever what it is drawn from moves** — its *Table*
 * selector, its file, an undo (`whenOpenPanelFollows`). ⚠ Only the newest answer lands.
 */
export function useTable(
  track: string,
  device: string,
  oscillator: number,
  revision: string,
): TableView | null {
  const [view, setView] = useState<TableView | null>(null);
  const ticket = useRef(0);
  const read = useCallback(async () => {
    ticket.current += 1;
    const asked = ticket.current;
    const answer = await callBackend<TableView>('wavetable_table', {
      track,
      device,
      oscillator,
      frames: STACK_FRAMES,
      points: STACK_POINTS,
    });
    if (asked === ticket.current && answer !== undefined) setView(answer);
  }, [track, device, oscillator]);
  useEffect(() => {
    void read();
    return whenOpenPanelFollows(read);
  }, [read, revision]);
  return view;
}

/** ⛔ The synth's shapes, read again when `revision` (its controls and patch) moves. */
export function useCurves(track: string, device: string, revision: string): CurvesView | null {
  const [curves, setCurves] = useState<CurvesView | null>(null);
  const ticket = useRef(0);
  const read = useCallback(async () => {
    ticket.current += 1;
    const asked = ticket.current;
    const answer = await callBackend<CurvesView>('wavetable_curves', { track, device });
    if (asked === ticket.current && answer !== undefined) setCurves(answer);
  }, [track, device]);
  useEffect(() => {
    // ⚠ A drag moves many controls a second; the shapes follow at most every 80 ms.
    const timer = setTimeout(() => void read(), 80);
    return () => clearTimeout(timer);
  }, [read, revision]);
  useEffect(() => whenOpenPanelFollows(read), [read]);
  return curves;
}
