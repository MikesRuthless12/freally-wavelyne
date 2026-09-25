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
import { useRack } from '../../state/plugins';

/**
 * ⛔ **Which re-read is the newest**, so two in flight cannot land in the wrong
 * order and put the older device state back.
 */
let newest = 0;

/** Re-reads the device panel that is open, if one is. */
export async function refreshOpenDevicePanel(): Promise<void> {
  const { panelFor, view } = useRack.getState();
  const track = view.track;
  if (panelFor === undefined || track === null) return;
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
