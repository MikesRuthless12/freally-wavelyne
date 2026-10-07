/**
 * ⛔ **Detachable panels** — TASK-063A, FR-008.
 *
 * *"Multi-window — editors, mixer and room detachable to a second display."*
 * A P1 requirement since before Phase 1, which had no task until the owner
 * asked for it on 2026-08-26.
 *
 * ⛔ **DETACHMENT IS A SESSION GESTURE, NOT A STORED PREFERENCE.** The owner's
 * rule overrides FR-008's *"layout persists per machine"*: on restart every
 * panel comes back INSIDE the application. A detached window restored onto a
 * display that is no longer connected is off-screen and unreachable, and
 * restarting is the universal fix a producer reaches for — so a layout that
 * survives restart is a layout that survives the fix.
 *
 * ⛔ **CLOSING A DETACHED WINDOW HIDES IT; IT IS NEVER DESTROYED**, so geometry,
 * scroll position and every store in that webview survive. The panel button
 * brings it back exactly where it was.
 *
 * ⚠ **Which region a window IS lives in `main.tsx`, not here.** It is read
 * from the URL once at startup and handed to the two things that need it; a
 * copy in this store was written and never read, which is state three modules
 * subscribe to for nothing.
 *
 * ⛔ **A HIDDEN WINDOW IS NOT AN IDLE ONE, AND THAT IS THE TRAP.** The webview
 * keeps running: a hidden mixer would go on polling `meter://` at frame rate on
 * the machine whose audio thread must not be starved. See [[isPanelAwake]] —
 * every poller in a detached window asks it, and a correctness bug here is
 * invisible until somebody blames their interface for the xruns.
 */

import { create } from 'zustand';

import { callBackend } from '../lib/backend';
import { playMove } from '../lib/interfaceSounds';
import { DETACHABLE_IDS, PANEL_IDS, type DetachableId, type PanelId } from './preferences';

interface PanelState {
  /**
   * ⛔ Whether this window is visible.
   *
   * ⚠ The main window is always awake. A detached one is awake while shown, and
   * everything that costs anything asks before doing it.
   */
  readonly awake: boolean;
  /**
   * ⛔ **Which regions are out in a window of their own.**
   *
   * ⛔ **Rust is the only answer to this, and every window is told.** A front
   * end that tracked it would have one copy per webview, and they would come
   * apart the first time a producer pressed a detached window's own close
   * button — which no page ever hears about. See `broadcast_panels` in
   * `main.rs`.
   *
   * ⚠ It is what stops the same region being drawn twice: `useShownPanels`
   * hides a region that is elsewhere, so a detached mixer is not also a mixer
   * inside the application window.
   */
  readonly away: Readonly<Record<DetachableId, boolean>>;
  /**
   * ⛔⛔ **REGIONS THE PRODUCER ASKED FOR ANYWAY, THOUGH THE WINDOW IS NARROW**
   * — TASK-116.
   *
   * ⚠ **Session state, deliberately not a preference.** ▶ Insisting is an answer
   * to *this window at this size right now*; persisting it would restore a
   * cramped layout on a machine where there was room, which is the opposite of
   * what `product-vision.md`'s collapse order is for.
   */
  readonly insisted: Readonly<Record<PanelId, boolean>>;
}

/** Nothing is detached until a producer detaches something. */
function noneAway(): Record<DetachableId, boolean> {
  return Object.fromEntries(DETACHABLE_IDS.map((id) => [id, false])) as Record<
    DetachableId,
    boolean
  >;
}

/** ⚠ Nothing is insisted on until a producer presses a collapsed region's button. */
function noneInsisted(): Record<PanelId, boolean> {
  return Object.fromEntries(PANEL_IDS.map((id) => [id, false])) as Record<PanelId, boolean>;
}

export const usePanels = create<PanelState>(() => ({
  awake: true,
  away: noneAway(),
  insisted: noneInsisted(),
}));

/**
 * ⛔⛔ **SHOW A REGION THE WINDOW SAYS IS TOO NARROW FOR.**
 *
 * ▶ **This exists because collapsing used to mean *unreachable*.** `layout.ts`
 * force-hides the room below 1180 CSS px and its titlebar button was
 * **disabled**. ⚠ A 1280-*physical*-pixel laptop at the 150 % scaling Windows
 * ships with is about **853 CSS px** — a number `layout.ts` computes itself — so
 * on an ordinary machine there was **no way to open a room at all**, which makes
 * § F-07's sixty-second target unreachable rather than merely slow.
 *
 * ⛔ **The collapse ORDER is unchanged and still documented** — peers →
 * explorer → mixer → editor, `product-vision.md` § Layout system. What changed
 * is that the automatic hiding is now a **default a producer can overrule**,
 * not a lock. ▶ Cramped and usable beats correct and unreachable.
 */
export function insistOnPanel(id: PanelId): void {
  usePanels.setState((state) => ({ insisted: { ...state.insisted, [id]: true } }));
}

/**
 * ⛔ **Which region this window is**, from its own Tauri label.
 *
 * ⛔ **The window ASKS; it is not told.** Every webview runs the same bundle,
 * and what decides which one it draws is the label Tauri gave it — which the
 * page cannot choose, so a window cannot claim to be a region it is not.
 *
 * ⛔ **A URL query was tried first, and it does not work in the BUILT
 * application.** `WebviewUrl::App` resolves against the bundle as a path, so
 * `index.html?panel=mixer` is not a file and the window loaded `about:blank` —
 * while working perfectly under `vite dev`. ⚠ Found by driving the shipped
 * binary at Phase Gate 5, which is the only thing that could have seen it.
 *
 * ⚠ `undefined` with no backend, which is right: `vite dev` and Playwright
 * have one window and no way to open another.
 */
export async function panelRegion(): Promise<DetachableId | undefined> {
  const answer = await callBackend<string | null>('panel_region');
  // ⚠ **Checked against `DETACHABLE_IDS`, not `PANEL_IDS`.** The arrangement can
  // be a window of its own and is not a togglable panel — a check against the
  // shorter list would make its own window fail to recognise itself and draw the
  // application frame instead.
  return answer !== undefined &&
    answer !== null &&
    (DETACHABLE_IDS as readonly string[]).includes(answer)
    ? (answer as DetachableId)
    : undefined;
}

/**
 * ⛔ **Whether this window should be doing frame-rate work.**
 *
 * ⛔ **The whole point of the task's hardest note.** A hidden webview keeps
 * running; a hidden mixer polling the meter bank sixty times a second drains
 * the bank for a window nobody can see, on the machine whose audio thread must
 * not be starved.
 */
export function isPanelAwake(): boolean {
  return usePanels.getState().awake;
}

/**
 * Starts watching this window's visibility.
 *
 * ⚠ `document.visibilityState` rather than a Tauri event: a hidden window's
 * webview reports itself hidden, and it is one listener rather than a
 * subscription per window that has to be torn down.
 */
export function watchPanelVisibility(): () => void {
  const read = (): void => {
    usePanels.setState({ awake: document.visibilityState !== 'hidden' });
  };
  read();
  document.addEventListener('visibilitychange', read);
  return () => {
    document.removeEventListener('visibilitychange', read);
  };
}

/**
 * ⛔ Opens one region in its own window, or shows the one it already has.
 *
 * ⛔ **Popping it out is a move with a sound** — the timing table's
 * `panel.popOut`. ⚠ Only when it is not already out: the same call RAISES a
 * region that is (`togglePanel`, `showPanel`, `setCentreView`), and a window
 * brought to the front has not moved anywhere.
 */
export async function detachPanel(region: DetachableId): Promise<void> {
  if (!usePanels.getState().away[region]) playMove('panel.popOut');
  await callBackend('panel_detach', { region });
}

/**
 * ⛔ Hides a detached panel. ⚠ It is never destroyed — see the module header.
 *
 * ⛔ **Popping it back in is a move with a sound** — `panel.popIn`, asked for by
 * the detached window whose button was pressed; the engine is one, whichever
 * window names the sound.
 */
export async function attachPanel(region: DetachableId): Promise<void> {
  playMove('panel.popIn');
  await callBackend('panel_attach', { region });
}

/**
 * ⛔ **Which regions are out, from the meter snapshot's panel mask.**
 *
 * ⛔ **A bit per region, in `DETACHABLE_IDS` order**, on a channel every window
 * already reads. ⚠ An event would need `core:event:allow-listen` — this
 * product's first capability grant — see `state/across.ts`.
 */
export function awayFromMask(mask: number): Record<DetachableId, boolean> {
  const away = noneAway();
  // ⚠ **`DETACHABLE_IDS`, in the same order as `window.rs`'s `DETACHABLE`** —
  // the backend sets bit `n` for the nth entry of that list, so reading it with
  // a shorter or differently-ordered list lights the wrong region.
  DETACHABLE_IDS.forEach((id, at) => {
    away[id] = (mask & (1 << at)) !== 0;
  });
  return away;
}

/**
 * ⛔ **Takes a panel mask, if it says something new.**
 *
 * ⚠ Compared rather than written every frame: `usePanels` is subscribed by
 * three modules and setting an identical object sixty times a second would
 * re-render all of them for nothing.
 */
export function takePanelMask(mask: number): void {
  const away = awayFromMask(mask);
  const held = usePanels.getState().away;
  if (DETACHABLE_IDS.every((id) => held[id] === away[id])) return;
  usePanels.setState({ away });
}

/** ⚠ Tests only. */
export function resetPanelsForTest(): void {
  usePanels.setState({ awake: true, away: noneAway(), insisted: noneInsisted() });
}
