/**
 * ⛔⛔ **WHERE THE BROWSER IS, AND HOW IT GOT THERE.**
 *
 * ▶ Owner instruction: *"it should have a list like Plugins, Instruments, then
 * a button to Add Folder … just like Ableton's browser is set up"*, and
 * *"when you press the forward arrow it should go into the folder that's
 * selected or the last folder you were in, and when you press the back arrow it
 * should go back to the categories"*.
 *
 * ⛔ **A history, not a mode flag.** Back and forward are only meaningful over a
 * trail, and a boolean `showingCategories` cannot answer *"forward into the
 * last folder you were in"* — which is exactly what the forward arrow is for.
 */

import { create } from 'zustand';

import type { BrowseListing } from '../bindings/BrowseListing';
import type { DeviceRow } from '../bindings/DeviceRow';
import type { Home } from '../bindings/Home';
import type { Place } from '../bindings/Place';
import { callBackend } from '../lib/backend';

/** Where the browser can be. */
export type View =
  | { readonly kind: 'home' }
  | { readonly kind: 'place'; readonly place: Place }
  | { readonly kind: 'folder'; readonly path: string };

interface BrowserStore {
  /** The home screen: the places and the folders added, by name. */
  readonly home: Home;
  /** Where it is now. */
  readonly view: View;
  /** The devices in the place being shown, when one is. */
  readonly devices: readonly DeviceRow[];
  /** The folder being shown, when one is. */
  readonly listing: BrowseListing;
  /**
   * ⛔ **The trail behind and the trail ahead.**
   *
   * ⚠ Forward is not cleared by going back — that is what makes the forward
   * arrow able to return you to where you were. It *is* cleared by navigating
   * somewhere new, because a trail ahead that no longer connects to where you
   * are is a button that teleports.
   */
  readonly back: readonly View[];
  readonly forward: readonly View[];
}

const HOME: Home = { places: [], roots: [], kits: [] };
const EMPTY_LISTING: BrowseListing = { path: '', parent: null, entries: [], hasRoot: false };

export const useBrowser = create<BrowserStore>(() => ({
  home: HOME,
  view: { kind: 'home' },
  devices: [],
  listing: EMPTY_LISTING,
  back: [],
  forward: [],
}));

/** Read the home screen. ⚠ Also after adding or forgetting a folder. */
export async function refreshHome(): Promise<void> {
  const home = await callBackend<Home>('browser_home', {});
  useBrowser.setState({ home: home ?? HOME });
}

/** Load whatever a view shows, without touching the history. */
async function load(view: View): Promise<void> {
  if (view.kind === 'place') {
    const devices = await callBackend<DeviceRow[]>('browser_place', { place: view.place });
    useBrowser.setState({ devices: devices ?? [], listing: EMPTY_LISTING });
    return;
  }
  if (view.kind === 'folder') {
    const listing = await callBackend<BrowseListing>('preview_browse', { path: view.path });
    useBrowser.setState({ listing: listing ?? EMPTY_LISTING, devices: [] });
    return;
  }
  useBrowser.setState({ devices: [], listing: EMPTY_LISTING });
}

/**
 * ⛔ **Go somewhere new.** Pushes where you were onto the back trail and drops
 * the forward one.
 */
export async function go(view: View): Promise<void> {
  const { view: from } = useBrowser.getState();
  useBrowser.setState((store) => ({
    view,
    back: [...store.back, from],
    forward: [],
  }));
  await load(view);
}

/**
 * ⛔ **Back.** *"It should go back to the categories."*
 *
 * ⚠ From a folder two deep, back goes one step at a time rather than jumping
 * home — that is what a trail is, and it is what lets forward retrace it.
 */
export async function goBack(): Promise<void> {
  const { back, view } = useBrowser.getState();
  const to = back.at(-1);
  if (to === undefined) return;
  useBrowser.setState((store) => ({
    view: to,
    back: store.back.slice(0, -1),
    forward: [view, ...store.forward],
  }));
  await load(to);
}

/**
 * ⛔ **Forward.** *"It should go forward into the folder that's selected or the
 * last folder that you were in."*
 *
 * ⚠ **Two answers, in that order.** If there is a trail ahead, retrace it. If
 * there is not, but a folder is selected on the home screen, open that — which
 * is the case a producer means when they have just come back and want to return
 * without hunting for the row again.
 */
export async function goForward(): Promise<void> {
  const { forward, view, home } = useBrowser.getState();
  const ahead = forward[0];
  if (ahead !== undefined) {
    useBrowser.setState((store) => ({
      view: ahead,
      back: [...store.back, view],
      forward: store.forward.slice(1),
    }));
    await load(ahead);
    return;
  }
  // ⚠ Nothing ahead: the first folder added is the one to open. A browser with
  // no folders at all has nowhere to go forward to, and the arrow is disabled.
  const first = home.roots[0];
  if (first === undefined) return;
  await go({ kind: 'folder', path: first.path });
}

/** Whether each arrow can do anything, so the panel can grey them. */
export function canGoBack(): boolean {
  return useBrowser.getState().back.length > 0;
}

export function canGoForward(): boolean {
  const { forward, home, view } = useBrowser.getState();
  if (forward.length > 0) return true;
  return view.kind === 'home' && home.roots.length > 0;
}

/** ⛔ **Add a folder, in a native dialog.** Its name lands on the home screen. */
export async function addFolder(): Promise<void> {
  const home = await callBackend<Home>('preview_pick_root', {});
  useBrowser.setState({ home: home ?? HOME });
}

/**
 * ⛔ **Stop browsing a folder.**
 *
 * ⚠ It removes the record, not the folder — nothing on disk is touched. ⚠ If
 * the browser is *inside* that folder when it goes, it returns home rather than
 * showing a listing of somewhere it may no longer open.
 */
export async function forgetFolder(path: string): Promise<void> {
  const home = await callBackend<Home>('browser_forget', { path });
  const { view } = useBrowser.getState();
  const inside = view.kind === 'folder' && view.path.startsWith(path);
  useBrowser.setState({
    home: home ?? HOME,
    ...(inside
      ? { view: { kind: 'home' } as View, listing: EMPTY_LISTING, back: [], forward: [] }
      : {}),
  });
}

/**
 * ⛔ **Put the browser back on its home screen**, for a test.
 *
 * ⚠ **A store that outlives a test is a test that depends on its neighbours.**
 * Without this the second test in a file starts wherever the first one
 * navigated to, and a row it looks for is missing for a reason that has
 * nothing to do with what it is checking. `resetPluginsForTest` exists one
 * module over for the same reason.
 */
export function resetBrowserForTest(): void {
  useBrowser.setState({
    home: HOME,
    view: { kind: 'home' },
    devices: [],
    listing: EMPTY_LISTING,
    back: [],
    forward: [],
  });
}
