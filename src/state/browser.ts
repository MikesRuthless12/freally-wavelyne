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
import { callBackend } from '../lib/backend';

import { indexFolder } from './preview';
import { useMixer } from './seam';
import {
  atCategories,
  canGoBack as navCanGoBack,
  canGoForward as navCanGoForward,
  current,
  forward as navForward,
  goBack as navBack,
  initialHistory,
  navigate,
  type Destination,
  type History,
} from '../components/explorer/navigation';

/**
 * Where the browser can be.
 *
 * ⚠ **An alias, kept so the rest of the app did not have to be renamed in the
 * same change that fixed the history.** `Destination` is the real type and it
 * lives in `components/explorer/navigation.ts` — see the note on the store.
 */
export type View = Destination;

interface BrowserStore {
  /** The home screen: the places and the folders added, by name. */
  readonly home: Home;
  /** The devices in the place being shown, when one is. */
  readonly devices: readonly DeviceRow[];
  /** The folder being shown, when one is. */
  readonly listing: BrowseListing;
  /**
   * ⛔⛔ **THE HISTORY IS A CURSOR OVER LOCATIONS — EXP-01's MODULE, WIRED UP.**
   *
   * ▶ This store used to keep `back: View[]` and `forward: View[]`, and that
   * shape is **the defect `navigation.ts` was written to replace**: a `pop`
   * -shaped Back that passes four of § 2's six rules. ⛔ It failed rule 2 in
   * particular — going back and then somewhere *new* left the old branch
   * reachable through Forward, so the right arrow could send a producer to a
   * folder they had never opened on the branch they were actually on.
   *
   * ⚠ **`navigation.ts` and `LocationBar.tsx` shipped green and unreferenced**
   * — their only importers were their own tests — while this two-array stack ran
   * the real browser. Wired up 2026-09-02. **A test is not a caller.**
   */
  readonly history: History;
}

const HOME: Home = { places: [], roots: [], kits: [] };
const EMPTY_LISTING: BrowseListing = { path: '', parent: null, entries: [], hasRoot: false };

export const useBrowser = create<BrowserStore>(() => ({
  home: HOME,
  devices: [],
  listing: EMPTY_LISTING,
  history: initialHistory(),
}));

/**
 * Where it is now.
 *
 * ⚠ **Derived from the cursor, never stored beside it.** § 2's closing rule: the
 * current destination is the single source of truth for what the pane draws, and
 * a `view` field kept alongside `history` is the second value that can disagree.
 */
export const viewOf = (store: { readonly history: History }): View => current(store.history);

/**
 * ⛔ **Whether a row is one of the 1,648** — the rows a star and PACK apply to
 * (TASK-382). ⚠ A factory instrument's id is `factory.<instrument>` and nothing
 * else's is.
 */
export const isFactory = (typeId: string): boolean => typeId.startsWith('factory.');

/** Read the home screen. ⚠ Also after adding or forgetting a folder. */
export async function refreshHome(): Promise<void> {
  const home = await callBackend<Home>('browser_home', {});
  useBrowser.setState({ home: home ?? HOME });
}

/**
 * ⛔⛔ **WHICH LANE IS SELECTED, AS ITS KIND** — or `null` for none.
 *
 * ▶ Owner, 2026-09-04: *"it just depends on which lane is selected"*. The
 * backend filters the hosted plugins by this; see `chain::fits_track_kind`,
 * which is the same function the device rack refuses a drop with.
 *
 * ⚠ **Read at call time, not subscribed to.** A store read inside a fetch is
 * not a re-render dependency — the reload on selection change is the browser
 * component's job, and doing it here as well would fetch twice.
 */
export const laneOf = (store: {
  readonly strips: readonly { readonly trackId: string | null; readonly kind: string }[];
  readonly selected: string | null;
}): string | null => {
  if (store.selected === null) return null;
  return store.strips.find((strip) => strip.trackId === store.selected)?.kind ?? null;
};

/**
 * ⛔ **The selected lane's kind**, read at call time.
 *
 * ⚠ **A store read inside a fetch is not a re-render dependency** — reloading
 * when the selection changes is the browser component's job, and doing it here
 * as well would fetch twice.
 */
export function laneOfSelection(): string | null {
  return laneOf(useMixer.getState());
}

/**
 * ⛔ **Which load is the current one** — the ticket `preview.ts` claims for the
 * same reason.
 *
 * ▶ Found by reading, 2026-09-24. `load` took whichever reply arrived LAST, so a
 * slow listing of a folder the producer had already clicked away from — a
 * network drive, a folder of four thousand one-shots — painted over the one they
 * were in, under a location bar that still named the right folder. ⚠ Module
 * scope: nothing renders it.
 */
let loading = 0;

/** Load whatever a view shows, without touching the history. */
async function load(view: View): Promise<void> {
  // ⛔ **Claimed before any await, by every branch** — Categories included, or a
  // listing still in flight when Back was pressed draws a folder under it.
  const ticket = ++loading;
  if (view.kind === 'place') {
    const devices = await callBackend<DeviceRow[]>('browser_place', {
      place: view.place,
      lane: laneOfSelection(),
    });
    if (ticket !== loading) return;
    useBrowser.setState({ devices: devices ?? [], listing: EMPTY_LISTING });
    return;
  }
  if (view.kind === 'folder') {
    const listing = await callBackend<BrowseListing>('preview_browse', { path: view.path });
    if (ticket !== loading) return;
    useBrowser.setState({ listing: listing ?? EMPTY_LISTING, devices: [] });
    return;
  }
  useBrowser.setState({ devices: [], listing: EMPTY_LISTING });
}

/**
 * ⛔ **Whether `path` is `root` or somewhere under it.**
 *
 * ▶ A bare `startsWith` said `D:\Samples 2` was inside `D:\Samples`, so
 * forgetting one folder purged the trail into its sibling. ⚠ **Both
 * separators**: Windows hands back `\`, everything else `/`, and a root that
 * already ends in one — a drive, `D:\` — needs no second.
 */
function isWithin(path: string, root: string): boolean {
  if (path === root) return true;
  if (!path.startsWith(root)) return false;
  if (root.endsWith('\\') || root.endsWith('/')) return true;
  const next = path.charAt(root.length);
  return next === '\\' || next === '/';
}

/**
 * ⛔ **Go somewhere new.**
 *
 * ⚠ **Rule 3 is `navigate`'s, not this function's.** Arriving where you already
 * are returns the same history by value, so the reload below is skipped too —
 * clicking one folder twice must not re-read it off disk.
 */
export async function go(view: View): Promise<void> {
  const before = useBrowser.getState().history;
  const history = navigate(before, view);
  if (history === before) return;
  useBrowser.setState({ history });
  await load(view);
}

/**
 * ⛔ **Back.** *"It should go back to the categories."*
 *
 * ⚠ From a folder two deep, back goes one step at a time rather than jumping
 * home — that is what a trail is, and it is what lets forward retrace it.
 */
export async function goBack(): Promise<void> {
  const history = navBack(useBrowser.getState().history);
  useBrowser.setState({ history });
  await load(current(history));
}

/**
 * ⛔ **Forward.** *"It should go forward into the folder that's selected or the
 * last folder that you were in."*
 *
 * ⚠ **Two answers, in that order.** If there is a trail ahead, retrace it. If
 * there is not, but a folder has been added, open the first — the case a
 * producer means when they have just come back and want to return without
 * hunting for the row again.
 */
export async function goForward(): Promise<void> {
  const { history, home } = useBrowser.getState();
  if (navCanGoForward(history)) {
    const next = navForward(history);
    useBrowser.setState({ history: next });
    await load(current(next));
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
  return navCanGoBack(useBrowser.getState().history);
}

export function canGoForward(): boolean {
  const { history, home } = useBrowser.getState();
  if (navCanGoForward(history)) return true;
  // ⚠ The one addition to the cursor's own answer, and it is § 2's "or the last
  // folder you were in": at Categories with folders added, Forward opens the
  // first rather than sitting dead.
  return atCategories(history) && home.roots.length > 0;
}

/**
 * ⛔ **Add a folder, in a native dialog.** Its name lands on the home screen.
 *
 * ⛔⛔ **AND ITS WAVEFORMS ARE READ, WHICH IS THE ONLY CALLER `indexFolder` HAS.**
 *
 * ▶ TASK-092 built an indexing pass, a determinate bar and a peak cache, and
 * **nothing ever started one** — `indexFolder` was exported and imported by
 * nothing, not even a test, so every waveform was read the first time a producer
 * happened to click that file, which is the moment they are least willing to
 * wait. Found on 2026-09-05, a day after the task was ticked.
 *
 * ⚠ **Adding a folder is the right moment and the only one.** It is deliberate,
 * it happens once, and the producer has just told the application they intend to
 * use what is in there. ⛔ Not on every browse: walking a sample library again
 * every time somebody opens a subfolder is work nobody asked for.
 *
 * ⚠ **Not awaited.** Indexing four hundred one-shots is seconds; the folder
 * must appear on the home screen now, with the bar moving beside it.
 */
export async function addFolder(): Promise<void> {
  const before = new Set(useBrowser.getState().home.roots.map((root) => root.path));
  const home = await callBackend<Home>('preview_pick_root', {});
  useBrowser.setState({ home: home ?? HOME });

  // ⚠ **Whichever one is new**, by difference rather than by position — the
  // backend owns the order and a cancelled dialog adds nothing at all.
  const added = (home?.roots ?? []).find((root) => !before.has(root.path));
  if (added !== undefined) void indexFolder(added.path);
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
  const { history } = useBrowser.getState();
  // ⛔ At a separator, never a bare prefix — see [[isWithin]].
  const inside = (d: Destination): boolean => d.kind === 'folder' && isWithin(d.path, path);
  const wasInside = inside(current(history));

  // ⛔⛔ **EVERY ENTRY INTO THAT FOLDER GOES, NOT JUST THE CURRENT ONE.**
  //
  // ▶ The two-array version this replaces cleared the trails only when the
  // browser was *inside* the folder as it was removed. A folder three steps
  // back stayed in the trail, so Back walked into a location the producer had
  // just said to forget — and it would try to list a drive that may be gone.
  //
  // ⚠ **Filtering entries means the cursor must be re-found, not kept.** It is
  // an index into the array, so dropping anything before it shifts what it
  // points at — the same arithmetic `navigate`'s bound gets wrong when it is
  // got wrong.
  const kept = history.entries.filter((d) => !inside(d));
  const entries = kept.length > 0 ? kept : [{ kind: 'categories' } as Destination];
  const before = history.entries.slice(0, history.cursor + 1).filter((d) => !inside(d)).length;
  const cursor = Math.min(Math.max(before - 1, 0), entries.length - 1);

  useBrowser.setState({
    home: home ?? HOME,
    history: { entries, cursor },
    ...(wasInside ? { listing: EMPTY_LISTING } : {}),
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
  loading = 0;
  useBrowser.setState({
    home: HOME,
    devices: [],
    listing: EMPTY_LISTING,
    history: initialHistory(),
  });
}

/**
 * ⛔ **Re-read where the browser already is.**
 *
 * ⚠ **Not `go`**, which would push a history entry: selecting a different lane
 * is not navigation, and a producer clicking through tracks must not have to
 * press Back once per click to get out of the browser.
 */
export async function reloadWhereWeAre(): Promise<void> {
  await load(viewOf(useBrowser.getState()));
}
