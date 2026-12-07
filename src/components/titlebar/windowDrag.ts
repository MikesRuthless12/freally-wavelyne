/**
 * ⛔ **Moving a borderless window by its own bar** — the main titlebar and a
 * detached panel's both, so the two cannot disagree about which presses start
 * a drag. See `Titlebar` for why the controls inside a bar are excluded.
 */

import { callBackend } from '../../lib/backend';
import { isInteractive } from '../../lib/dragRegion';

/**
 * Starts the OS move loop from a `mousedown` on a bar, unless it landed on a
 * control.
 *
 * ⚠ `maximiseOnDouble` is the main titlebar's: a double-click maximises, and it
 * has to be checked **before** the drag starts — once `window_start_drag` hands
 * the window to the OS, no second `mousedown` ever reaches us. `detail` is the
 * click count and it is already there on the first event of the pair.
 */
export function startWindowDrag(
  event: React.MouseEvent<HTMLElement>,
  { maximiseOnDouble = false }: { readonly maximiseOnDouble?: boolean } = {},
): void {
  // ⛔ Left button only. Starting the OS move loop on a right-click swallows
  // the system menu that Windows and most Linux window managers put there.
  if (event.button !== 0) return;
  if (isInteractive(event.target)) return;

  if (maximiseOnDouble && event.detail === 2) {
    event.preventDefault();
    void callBackend('window_toggle_maximize');
    return;
  }
  void callBackend('window_start_drag');
}
