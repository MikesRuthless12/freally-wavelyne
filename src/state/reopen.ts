/**
 * ⛔⛔ **THE PANEL WINDOWS OPEN AT QUIT COME BACK AT LAUNCH** — TASK-408A.
 *
 * ▶ Owner, 2026-11-04, asked *"Should open windows reopen at launch?"* (since
 * 0.10.0 every launch opened with them all hidden): **reopened as left**. Each
 * of the Mixer, the File Explorer, the Editor and the Room — every panel whose
 * home is a window of its own (`POPPABLE_IDS`) — that was open when Wavelyne
 * quit comes back where it was; one that was hidden stays hidden.
 *
 * Two halves, both in the application window alone:
 *
 * 1. **The record**, `Preferences.openWindows`, written as the windows open and
 *    hide — from Rust's own answer (`usePanels.away`, the panel mask), so a
 *    window's own ✕ and Alt+F4, which no page hears, are recorded too. ⛔ Never
 *    only at a clean quit: a crash keeps the last state. ⛔ Never what the
 *    walkthrough does: hiding a borrowed panel's window for the tour
 *    (`usePanels.lent`) is not the producer closing it, so a crash mid-tour
 *    reopens it as the producer had it.
 * 2. **The reopen**, once per launch, after the agreement (§ F-27: nothing works
 *    before *Agree*): each panel recorded open that still lives in a window is
 *    asked of Rust (`panels_reopen`), which opens them once the main window is
 *    up — never under the splash, though this page boots in the hidden main
 *    window while it plays — each where it was left, or beside the main window
 *    if that place is on no screen any more (`wavelyne_app::window::panel_place`).
 *
 * ⚠ **Silent**: a layout restored at start-up moves no hand (`togglePanel`'s
 * note), so nothing here plays a sound. ⚠ **Data-driven** over `POPPABLE_IDS`:
 * a panel added to that list is recorded and reopened with nothing here to
 * change. ⚠ The arrangement and the prompter detach as a session gesture and
 * are never recorded: they are not in it.
 */

import { callBackend } from '../lib/backend';

import { eulaAccepted } from './eula';
import { livesInWindow } from './layout';
import { usePanels } from './panels';
import { POPPABLE_IDS, usePreferences, type DetachableId, type PoppableId } from './preferences';

/** Rust's answer: which regions' windows are showing (`usePanels.away`). */
type Away = Readonly<Record<DetachableId, boolean>>;

/**
 * ⛔ **The panels whose windows reopen at this launch**, in `POPPABLE_IDS`'
 * order: recorded open, still living in a window of their own (not docked in
 * since — `livesInWindow`), and not showing already.
 */
export function windowsToReopen(): PoppableId[] {
  const { openWindows } = usePreferences.getState();
  const { away } = usePanels.getState();
  return POPPABLE_IDS.filter((id) => openWindows[id] && livesInWindow(id) && !away[id]);
}

/**
 * ⛔ **Records the panel windows whose showing changed** between two of Rust's
 * answers. ⚠ Only the windows that moved, so a window still on its way open at
 * launch is never written closed by another's arriving first; and never a
 * panel the walkthrough has borrowed — see the module header.
 */
export function recordOpenWindows(before: Away, after: Away): void {
  const { lent } = usePanels.getState();
  const { openWindows, update } = usePreferences.getState();
  const moved = POPPABLE_IDS.filter(
    (id) => before[id] !== after[id] && lent[id] === undefined && openWindows[id] !== after[id],
  );
  if (moved.length === 0) return;
  const next: Record<PoppableId, boolean> = { ...openWindows };
  for (const id of moved) next[id] = after[id];
  update({ openWindows: next });
}

/** ⚠ Whether this launch has asked Rust yet: once, however often it is started. */
let asked = false;

/** Asks Rust to reopen them — once per launch, and without a sound. */
function reopenOnce(): void {
  if (asked) return;
  asked = true;
  const regions = windowsToReopen();
  if (regions.length > 0) void callBackend('panels_reopen', { regions });
}

/**
 * ⛔⛔ **STARTS BOTH HALVES** — from `main.tsx`, in the application window only,
 * after the preferences are read and the window is connected to the others.
 * Returns the stop.
 *
 * ⚠ Before the agreement nothing reopens: the reopen waits for *Agree* (a
 * materially changed agreement asks again on a later launch, behind which a
 * reopened mixer would work while nothing else may).
 */
export function rememberOpenWindows(): () => void {
  const stopRecording = usePanels.subscribe((state, previous) => {
    if (state.away !== previous.away) recordOpenWindows(previous.away, state.away);
  });
  let stopWaiting = (): void => undefined;
  if (eulaAccepted()) {
    reopenOnce();
  } else {
    stopWaiting = usePreferences.subscribe(() => {
      if (!eulaAccepted()) return;
      stopWaiting();
      reopenOnce();
    });
  }
  return () => {
    stopRecording();
    stopWaiting();
  };
}

/** ⚠ Tests only. */
export function resetReopenForTest(): void {
  asked = false;
}
