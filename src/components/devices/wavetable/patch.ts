/**
 * ⛔⛔ **WAVELYNE WAVETABLE'S OWN DATA, AS THE FACE READS AND CHANGES IT** — TASK-674: the
 * matrix, the racks, the patterns, the clips, the tuning, the layers, the samples' zones
 * (`wavetable_patch`), every change one undo step (`wavetable_edit`), and what the face chooses
 * from (`wavetable_catalogue`, read once a session).
 *
 * ⛔ **It follows the project** (an undo, a peer's edit): read again whenever the open panel is
 * (`whenOpenPanelFollows`). ⚠ Only the newest answer lands, and an edit's answer drops any read
 * asked before it.
 */

import { useCallback, useEffect, useRef, useState } from 'react';

import type { PatchEdit } from '../../../bindings/PatchEdit';
import type { PatchView } from '../../../bindings/PatchView';
import type { WavetableCatalogue } from '../../../bindings/WavetableCatalogue';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { refreshOpenDevicePanel, whenOpenPanelFollows } from '../openPanel';

/** The catalogue, asked once a session. */
let catalogue: Promise<WavetableCatalogue | undefined> | null = null;

/** ⚠ For tests: forget the catalogue. */
export function resetCatalogue(): void {
  catalogue = null;
}

/** ⛔ What the face chooses from. */
export function useCatalogue(): WavetableCatalogue | null {
  const [held, setHeld] = useState<WavetableCatalogue | null>(null);
  useEffect(() => {
    let current = true;
    catalogue ??= callBackend<WavetableCatalogue>('wavetable_catalogue');
    void catalogue.then((answer) => {
      if (answer === undefined) catalogue = null;
      if (current && answer !== undefined) setHeld(answer);
    });
    return () => {
      current = false;
    };
  }, []);
  return held;
}

export interface Patch {
  /** The patch, as last answered — `null` before the first answer. */
  readonly patch: PatchView | null;
  /** ⛔ The backend's sentence for the last refused change, or `null`. */
  readonly refusal: string | null;
  /** ⛔ One change, one undo step. */
  readonly edit: (edit: PatchEdit) => Promise<void>;
  /** A command that answers the patch as it now stands (a dialog's pick). */
  readonly ask: (command: string) => Promise<void>;
  /** Says a sentence where a refusal is, or clears it. */
  readonly say: (text: string | null) => void;
}

/** ⛔⛔ **The patch on `device`, followed and changed.** */
export function usePatch(track: string, device: string): Patch {
  const [patch, setPatch] = useState<PatchView | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  const ticket = useRef(0);
  const read = useCallback(async () => {
    ticket.current += 1;
    const asked = ticket.current;
    const answer = await callBackend<PatchView>('wavetable_patch', { track, device });
    if (asked === ticket.current && answer !== undefined) setPatch(answer);
  }, [track, device]);
  useEffect(() => {
    void read();
    return whenOpenPanelFollows(read);
  }, [read]);
  const answered = useCallback(
    async (command: string, args: Record<string, unknown>) => {
      ticket.current += 1;
      const asked = ticket.current;
      const { value, error } = await callBackendResult<PatchView>(command, {
        track,
        device,
        ...args,
      });
      setRefusal(error ?? null);
      if (asked === ticket.current && value !== undefined) setPatch(value);
      // ⚠ The panel's own answer (its recipe's note, its latency) follows the patch.
      if (value !== undefined) void refreshOpenDevicePanel();
    },
    [track, device],
  );
  const edit = useCallback(
    (change: PatchEdit) => answered('wavetable_edit', { edit: change }),
    [answered],
  );
  const ask = useCallback((command: string) => answered(command, {}), [answered]);
  return { patch, refusal, edit, ask, say: setRefusal };
}
