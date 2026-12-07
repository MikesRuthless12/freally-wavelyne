/**
 * ⛔⛔ **WHICH MENU IS OPEN — ONE ANSWER, SHARED BY THE WHOLE BAR.**
 *
 * ▶ Owner, 2026-09-17: *"when i click to open up a menu at the top left of the
 * app, i can just move the mouse to the left or right to the next menu and it
 * opens it up and the next one and the next one until i click off the menus or
 * click the menu's name at the top"*.
 *
 * ⛔ **That is impossible with per-menu state, which is what `Menu` had.** Each
 * one held its own `useState`, so a menu had no way to know another was open —
 * and "open on hover **only if one already is**" is a question about the bar,
 * not about any one menu. Hovering could not answer it, so hovering did nothing.
 *
 * ⚠ **One `id` or `null`, rather than a flag per menu.** Two menus open at once
 * is not a state this bar has: the id IS the mutual exclusion, so it cannot be
 * got wrong by a menu that forgets to close its neighbour.
 *
 * ⚠ **A store rather than a context**, matching every other piece of shared
 * state in this product — and because the menu bar is rendered inside the
 * titlebar, which a detached panel window does not have. A provider would have
 * to be threaded to a tree that does not always exist.
 */

import { create } from 'zustand';

interface OpenMenuStore {
  /** The open menu's `id`, or `null` when the bar is closed. */
  readonly id: string | null;
}

export const useOpenMenu = create<OpenMenuStore>(() => ({ id: null }));

/**
 * ⛔ **Opens `id`, closing whatever was open.**
 *
 * ⚠ Not a toggle — see {@link toggleMenu}. Hovering must never CLOSE the menu
 * the pointer has just arrived at, which is what a toggle would do when the
 * pointer crossed the trigger of the menu that is already open.
 */
export function openMenu(id: string): void {
  useOpenMenu.setState({ id });
}

/**
 * ⛔ **The press on a trigger: opens it, or closes it if it is already open.**
 *
 * ▶ *"or click the menu's name at the top"* — pressing the open menu's own title
 * is one of the two ways the owner asked to dismiss the bar.
 */
export function toggleMenu(id: string): void {
  useOpenMenu.setState((state) => ({ id: state.id === id ? null : id }));
}

/** ⛔ Closes the bar. The other dismissal: a press anywhere off the menus. */
export function closeMenus(): void {
  useOpenMenu.setState({ id: null });
}

/**
 * ⚠ **Hover only switches while the bar is already open.**
 *
 * ⛔ This is the whole difference between a menu bar and a bar that ambushes
 * you. With nothing open, crossing the titlebar on the way to the transport
 * would drop a menu over the arrangement; once one IS open, the producer has
 * said they are reading menus and moving along the row is how they read the
 * next.
 */
export function hoverMenu(id: string): void {
  if (useOpenMenu.getState().id !== null) openMenu(id);
}

/** ⚠ Test seam — the same shape every other store here carries. */
export function resetMenusForTest(): void {
  useOpenMenu.setState({ id: null });
}
