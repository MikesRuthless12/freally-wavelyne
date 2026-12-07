/**
 * ⛔⛔ **THE OPEN DEVICE PANEL FOLLOWS THE PROJECT** — CRA9.
 *
 * ▶ A device's panel is read once, when it is opened, and again only after a
 * knob on it moves. An undo, a redo, a peer's edit or a pasted recipe changed
 * the device and left the panel drawing it as it was — so a producer undid a
 * filter sweep and watched the cutoff knob stay where the sweep had left it,
 * and the next nudge of that knob started from a value the device no longer
 * had.
 *
 * ⚠ **Every path that changes the project without going through the panel's
 * own knobs must call this** — `absorb` in `state/seam.ts` is the one place all
 * of them pass through. It is a no-op when no panel is open.
 *
 * ⚠ **Here rather than in `state/plugins.ts`** only because that file has
 * another owner in this pass; it reads and writes that module's store and
 * nothing else, and it belongs beside `openDevicePanel` when that is next
 * touched.
 */

import type { DevicePanelView } from '../../bindings/DevicePanelView';
import { callBackendResult } from '../../lib/backend';
import { closeDevicePanel, refreshRack, useRack } from '../../state/plugins';
import { useMixer } from '../../state/seam';

/**
 * ⛔ **Which re-read is the newest**, so two in flight cannot land in the wrong
 * order and put the older device state back.
 */
let newest = 0;

/**
 * ⛔ **What is drawn under the open panel and reads the project itself** — the
 * drum machine's face, a sampler's slots. ⚠ Module scope: nothing renders it.
 */
const followers = new Set<() => Promise<void>>();

/**
 * ⛔⛔ **REGISTERS SOMETHING UNDER THE OPEN PANEL THAT FOLLOWS IT** — R5-1, M3's
 * closeout (2026-10-31).
 *
 * ▶ The drum machine's face and a sampler's slots read their own state (the
 * pads block, the files) when they opened and after their own gestures, and
 * after nothing else — the CRA9 bug this file fixed for the panel, again one
 * level down. Worse there: every pad gesture writes the WHOLE block, so an
 * undo of a pad edit followed by any knob wrote the undone edit straight back,
 * and a collaborator's edit was written over the same way. ⚠ Registered by
 * the component while it is mounted, and so run exactly when the panel it
 * sits under is re-read. Returns the unregister.
 */
export function whenOpenPanelFollows(follow: () => Promise<void>): () => void {
  followers.add(follow);
  return () => {
    followers.delete(follow);
  };
}

/**
 * ⛔⛔ **THE RACK FOLLOWS THE PROJECT, AND THE OPEN PANEL FOLLOWS THE RACK** — the M12–M14
 * release-window probe (2026-11-14): `device_panel` refused 34 times in one run, *"that track is
 * not in this project"*.
 *
 * ▶ A track taken away while its device's panel was open — by a peer, an undo of its add, a redo
 * of its remove, an open of another project, the probe's own `mixer_remove_track` — moved the
 * project under the window, and the follow re-read the open panel AT ONCE: for a track the project
 * no longer had. The refusal closed the panel, but only after the call had failed, and every
 * failed call is a failure. An undo of a device's add was the same shape a level down: the panel
 * asked about a device that was gone, and stayed open over nothing.
 *
 * ⛔ **So the rack is read first** — `device_rack` answers for any track, a gone one with an empty
 * rack (`track: null`), and never refuses — and the panel, with every face under it
 * ([[whenOpenPanelFollows]]), is asked about only when its device is on the rack that came back.
 * Otherwise the panel closes without a word to the backend, and its faces unmount with it: their
 * reads stop and the live face leaves the window's watch (`state/faces.ts`).
 *
 * ⚠ The rack read is the one `state/windows.ts`'s snapshot path always made beside the panel's;
 * the other doors (an undo, a redo, a peer's operation, an open) now make it too, which they did
 * not — so a card for a device an undo took back no longer waits for the next snapshot, holding an
 * id every press on it would have had refused. ⚠ The rack read is the SELECTION's, as the rack's
 * own is: a panel belongs to the selected track's rack, and changing track closes it
 * (`DeviceRack`).
 *
 * ⚠ What is left: a device taken away between the rack's answer and the panel's — two edits a
 * round trip apart. The panel's own read closes on that refusal, as before. ⚠ Never rejects.
 */
export async function followRackAndPanel(): Promise<void> {
  const view = await refreshRack(useMixer.getState().selected);
  // ⚠ Nothing answered (no engine, or the read failed): nothing is known, so nothing is asked.
  if (view === undefined) return;
  const { panelFor } = useRack.getState();
  if (panelFor === undefined) return;
  if (view.track === null || !view.cards.some((card) => card.id === panelFor)) {
    closeDevicePanel();
    return;
  }
  await refreshOpenDevicePanel();
}

/**
 * Re-reads the device panel that is open, if one is — and whatever under it
 * follows it ([[whenOpenPanelFollows]]). ⚠ Never rejects.
 *
 * ⚠ For a door that knows its device is still there — a face's own edit
 * (`LowEndFaces`). A door that moved the project under the window goes through
 * [[followRackAndPanel]], which asks the rack first.
 */
export async function refreshOpenDevicePanel(): Promise<void> {
  const { panelFor, view } = useRack.getState();
  const track = view.track;
  if (panelFor === undefined || track === null) return;
  await Promise.allSettled([readPanel(track, panelFor), ...[...followers].map((f) => f())]);
}

/** The open panel's own re-read. */
async function readPanel(track: string, panelFor: string): Promise<void> {
  newest += 1;
  const ticket = newest;
  const answer = await callBackendResult<DevicePanelView | null>('device_panel', {
    track,
    device: panelFor,
  });
  // ⚠ Only the newest read, and only onto the panel it asked about — a reply
  // that lands after the producer closed it, or opened another, changes nothing.
  if (ticket !== newest || useRack.getState().panelFor !== panelFor) return;
  if (answer.error !== undefined) {
    // ⛔ **The device is gone** — an undo took back the insert, or a peer
    // removed it. A panel for a device the project no longer has is a set of
    // controls that can only fail, so it closes.
    useRack.setState({ panel: undefined, panelFor: undefined });
    return;
  }
  useRack.setState({ panel: answer.value ?? undefined });
}
