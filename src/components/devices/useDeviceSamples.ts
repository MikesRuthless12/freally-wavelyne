/**
 * ⛔⛔ **A device's sample slots, as the backend answers them** — TASK-380D,
 * for a sampler's face (`SampleSlots`) and the drum machine's pads
 * (`DrumMachineFace`): one reader, so the two cannot drift.
 *
 * ⛔ **They follow the project** — R5-1, M3's closeout (2026-10-31). ▶ Read
 * when the panel opened and after their own gestures, and after nothing else,
 * an undo of *Add samples…* left the file drawn on its slot. ⚠ Read again
 * whenever the panel they sit under is (`whenOpenPanelFollows`).
 *
 * ⛔ **And the newest question wins** — S5-3. ▶ Two reads out at once — a
 * device changed under the face, a follow beside a gesture's answer — landed
 * in whichever order they answered, so the device left behind could be drawn
 * last. ⚠ Every read takes a ticket; only the newest read's answer is drawn.
 *
 * ⛔⛔ **…but a read never overtakes a gesture already out** — F2P-4, M3's
 * closeout round two (2026-10-31). ▶ Reads and gestures shared the ticket, so
 * the project moving while *Add samples…*'s dialog was open took a newer one
 * and the pick's answer — the files it had just put on — was dropped, drawn
 * missing until the project moved again. ⚠ A gesture's answer is drawn unless
 * a newer gesture was sent (or the device changed); it drops any read asked
 * before it landed, and a read asked while it was out is asked again after.
 */
import { useCallback, useEffect, useRef, useState } from 'react';

import type { DeviceSampleSlot } from '../../bindings/DeviceSampleSlot';
import { callBackend } from '../../lib/backend';
import { whenOpenPanelFollows } from './openPanel';

/** A gesture's answer: the slots as they now stand, or why not. */
export type SlotsAnswer = Promise<{
  readonly value?: DeviceSampleSlot[];
  readonly error?: string;
}>;

export interface DeviceSamples {
  /** The slots, as last answered. */
  readonly slots: readonly DeviceSampleSlot[];
  /** ⛔ The backend's sentence when the last gesture was refused. */
  readonly refusal: string | undefined;
  /** ⛔ A gesture sent (`ask` sends it): its answer drawn, if still the newest. */
  readonly answered: (ask: () => SlotsAnswer) => Promise<void>;
}

/** ⛔ `device`'s slots on `track`, read, followed and answered. */
export function useDeviceSamples(track: string, device: string): DeviceSamples {
  const [slots, setSlots] = useState<readonly DeviceSampleSlot[]>([]);
  const [refusal, setRefusal] = useState<string | undefined>(undefined);
  /** ⚠ The newest read, for the slots. */
  const asked = useRef(0);
  /** ⚠ The newest gesture, for the slots and the refusal: a read says nothing about one. */
  const said = useRef(0);
  /** ⚠ How many gestures are out, and whether a read was asked while one was. */
  const out = useRef(0);
  const behind = useRef(false);

  const read = useCallback(async (): Promise<void> => {
    asked.current += 1;
    const ticket = asked.current;
    if (out.current > 0) behind.current = true;
    const found = await callBackend<DeviceSampleSlot[]>('device_samples', { track, device });
    if (ticket === asked.current) setSlots(found ?? []);
  }, [track, device]);
  /** ⚠ The read for the device shown NOW — a gesture's answer for another is dropped. */
  const reader = useRef(read);

  useEffect(() => {
    reader.current = read;
    void read();
    return whenOpenPanelFollows(read);
  }, [read]);

  const answered = useCallback(async (ask: () => SlotsAnswer): Promise<void> => {
    said.current += 1;
    const spoken = said.current;
    const from = reader.current;
    out.current += 1;
    let answer: Awaited<SlotsAnswer>;
    try {
      answer = await ask();
    } finally {
      out.current -= 1;
    }
    if (spoken === said.current && from === reader.current) {
      if (answer.value !== undefined) {
        // ⚠ Any read asked before this landed is older than it.
        asked.current += 1;
        setSlots(answer.value);
      }
      setRefusal(answer.error);
    }
    // ⛔ **The read owed is asked by whichever gesture lands LAST** — F3P-6,
    // round three. ▶ An overtaken gesture returned before this: two out across
    // a project move, the newer answering first (dropping the read asked
    // meanwhile, as older than its answer), and the older — the last in —
    // never asked it again, so the move stayed undrawn. ⚠ For the device shown
    // NOW (`reader`), whichever one the gesture was for.
    if (behind.current && out.current === 0) {
      behind.current = false;
      void reader.current();
    }
  }, []);

  return { slots, refusal, answered };
}
