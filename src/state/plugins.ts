/**
 * ⛔ **Plugins, as the interface sees them** — TASK-070, TASK-070A, TASK-071A.
 *
 * ⛔ **Two stores, and they are separate on purpose.** The *scan* is a fact
 * about this machine — its folders, its cache, whether a walk is running — and
 * it belongs to the application. The *rack* is a fact about one track of one
 * project and changes with every edit. Putting them together would mean a scan
 * finishing re-rendered every device card, and a device dragged re-rendered the
 * folder list.
 *
 * ⛔ **The scan is POLLED while it runs, and pushed to never.** Not laziness:
 * Tauri's event API needs `core:event:allow-listen`, this product grants no
 * capabilities, and an emit therefore runs, returns `Ok` and does nothing —
 * the shape that killed the whole of FR-008's first implementation. A poll is
 * what works, and it stops the moment the scan does.
 *
 * ⚠ **Every gesture on the rack goes through the seam and comes back as a
 * `SeamState`**, exactly as the mixer's do — so adding a plugin lights the
 * unsaved dot, fills in the Undo label and reaches every other window, and none
 * of that had to be remembered at the call site.
 */

import { create } from 'zustand';

import type { DevicePanelView } from '../bindings/DevicePanelView';
import type { PresetRecall } from '../bindings/PresetRecall';
import type { RecipePreview } from '../bindings/RecipePreview';

import type { PluginsState } from '../bindings/PluginsState';
import type { ParamChanged } from '../bindings/ParamChanged';
import type { RackView } from '../bindings/RackView';
import type { SeamState } from '../bindings/SeamState';
import type { ShapeView } from '../bindings/ShapeView';
import { callBackend, callBackendResult } from '../lib/backend';
import { sendLatest } from '../lib/sendLatest';

import { commitSeam } from './commit';
import { revealDeviceRack } from './layout';
import { absorb } from './seam';

/** How often the panel asks where a running scan has got to. */
export const SCAN_POLL_MS = 250;

interface PluginsStore {
  /** What the last answer said. */
  readonly state?: PluginsState | undefined;
  /** ⚠ `false` until the first read answers. Outside Tauri it stays false. */
  readonly loaded: boolean;
  /** ⛔ The last refusal, in the producer's words — a folder that is already in the list, a plugin that would not load. */
  readonly problem?: string | undefined;
}

export const usePlugins = create<PluginsStore>(() => ({ loaded: false }));

interface RackStore {
  /** The cards for the selected track. */
  readonly view: RackView;
  /** ⛔ Whether the rack is drawn collapsed. ⚠ The producer's own toggle, seeded from the view's default. */
  readonly collapsed: boolean;
  /** ⛔ What a refused drop said, so the target can show it — § F-34. */
  readonly refusal?: string | undefined;
  /**
   * ⛔ **The plugin currently being dragged out of the Plugins tab.**
   *
   * ⚠ Its `domain` is what decides which gaps light up: § 2.4a's rule is
   * answered in Rust and carried on the rack as `drops`, so the target can say
   * *why* it will not take something before the drop rather than after it.
   */
  readonly picked?: { readonly uid: string; readonly domain: string } | undefined;
  /**
   * ⛔ **The open device's panel** — Phase 7.
   *
   * ⚠ One at a time, on purpose: a rack of twelve panels is a scroll, and the
   * thing a producer looks at the rack *for* is the order. The same argument
   * `collapsed` already makes.
   */
  readonly panel: DevicePanelView | undefined;
  /** Which device the open panel belongs to. */
  readonly panelFor: string | undefined;
  /**
   * ⛔⛔ **WHICH HOSTED PLUGINS THIS SIDE HAS ASKED TO SHOW THEIR WINDOW.**
   *
   * ▶ Wiring review, 2026-09-17: `device_close_editor` was declared,
   * registered and handled, and nothing called it — there was an
   * `openDeviceEditor` with no counterpart, so a producer could open a VST's
   * window and had no way to shut it from Wavelyne.
   *
   * ⚠ **What this side ASKED FOR, not what is on screen.** The window belongs
   * to the sandbox process; a vendor's own close button does not tell us. So the
   * flag can be stale — and the stale case costs one press: *Close* on a window
   * that is already gone is a no-op in Rust (`if let Some(sandbox)`), the flag
   * clears, and the next press opens it again. ⛔ A guess that self-corrects in
   * one press is honest; a guess that needs the producer to work out why is not.
   */
  readonly openEditors: readonly string[];
  /**
   * ⛔⛔ **THE CARDS SELECTED, ABLETON'S WAY** (the owner, 2026-11-17: *"i need to group the same
   * way as Ableton"*): a press on a card's head selects it, Ctrl adds or takes it out, Shift the
   * run; Ctrl+G groups them. In chain order. ⚠ In the store, not the rack's own state, so the
   * shortcut (`useShortcuts`) reads the same selection the heads draw.
   */
  readonly selected: readonly string[];
  /** The card a Shift-press runs from: the last pressed alone or with Ctrl. */
  readonly anchor: string | null;
}

const EMPTY_RACK: RackView = {
  track: null,
  cards: [],
  totalLatencySamples: 0,
  totalLatencyMs: 0,
  collapsed: false,
  // ⚠ A rack nobody has grouped anything on — TASK-102, and what every track
  // in every project written before it also has.
  groups: [],
  drops: [],
};

export const useRack = create<RackStore>(() => ({
  view: EMPTY_RACK,
  collapsed: false,
  panel: undefined,
  panelFor: undefined,
  openEditors: [],
  selected: [],
  anchor: null,
}));

/** How a press on a card's head selects: alone, Ctrl (add or take out), Shift (the run). */
export type SelectHow = 'only' | 'toggle' | 'range';

/** ⛔ A press on card `id`'s head, Ableton's way (see `RackStore.selected`). */
export function selectDevice(id: string, how: SelectHow): void {
  const { view, selected, anchor } = useRack.getState();
  const order = view.cards.map((card) => card.id);
  const inOrder = (ids: readonly string[]) => order.filter((each) => ids.includes(each));
  if (how === 'toggle') {
    const next = selected.includes(id) ? selected.filter((each) => each !== id) : [...selected, id];
    useRack.setState({ selected: inOrder(next), anchor: id });
    return;
  }
  const from = anchor === null ? -1 : order.indexOf(anchor);
  const to = order.indexOf(id);
  if (how === 'range' && from >= 0 && to >= 0) {
    useRack.setState({
      selected: order.slice(Math.min(from, to), Math.max(from, to) + 1),
    });
    return;
  }
  useRack.setState({ selected: [id], anchor: id });
}

/** Nothing selected. */
export function clearDeviceSelection(): void {
  useRack.setState({ selected: [], anchor: null });
}

/**
 * ⛔ Ctrl+G and the rack's Group: the selected cards made a group, named `name`. Answers whether
 * there was a group to make (two or more selected: a group of one is refused by the project).
 */
export function groupSelected(name: string): boolean {
  const { view, selected } = useRack.getState();
  if (selected.length < 2 || view.track === null) return false;
  void groupDevices(view.track, selected, name);
  clearDeviceSelection();
  return true;
}

/** ⛔ Ctrl+Shift+G: the group of the first selected card in one, taken apart. */
export function ungroupSelected(): boolean {
  const { view, selected } = useRack.getState();
  const group = view.cards.find((card) => selected.includes(card.id) && card.group !== null)?.group;
  if (group === undefined || group === null || view.track === null) return false;
  void ungroupDevices(view.track, group);
  return true;
}

/** Take an answer from the plugins seam. */
function absorbPlugins(state: PluginsState | undefined): void {
  if (state === undefined) return;
  usePlugins.setState({ state, loaded: true, problem: undefined });
}

/** Read the scan's state. */
export async function refreshPlugins(): Promise<void> {
  absorbPlugins(await callBackend<PluginsState>('plugins_state'));
}

/**
 * ⛔ **Start a scan and poll it to the end.**
 *
 * ⚠ The poll stops when `scanning` comes back `null`, and the returned function
 * stops it early — which is what an unmounting panel calls. A poller that
 * outlived its panel would be a timer per visit to the settings page.
 */
export function startScan(): () => void {
  let stopped = false;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const tick = async (): Promise<void> => {
    if (stopped) return;
    const state = await callBackend<PluginsState>('plugins_state');
    absorbPlugins(state);
    if (stopped) return;
    if (state?.scanning != null) {
      timer = setTimeout(() => void tick(), SCAN_POLL_MS);
    }
  };

  void (async () => {
    absorbPlugins(await callBackend<PluginsState>('plugins_rescan'));
    await tick();
  })();

  return () => {
    stopped = true;
    if (timer !== undefined) clearTimeout(timer);
  };
}

/**
 * ⛔ One of the user's own folders, chosen in the operating system's picker and kept by the
 * backend under a token (`plugins_pick_folder`): Settings stages the add, Apply adds it. `null` when
 * the picker was cancelled.
 */
export async function pickFolder(): Promise<{ token: number; path: string } | null> {
  const picked = await callBackend<[number, string] | null>('plugins_pick_folder');
  return picked === undefined || picked === null ? null : { token: picked[0], path: picked[1] };
}

/**
 * ⛔ The folder the picker chose under `token`, added: Settings' Apply. ⚠ A refusal (a folder
 * already listed, the limit reached) is said where the folders are, and rejects, so the add stays
 * staged and Apply says it could not be saved.
 */
export async function addPickedFolder(token: number): Promise<void> {
  const answer = await callBackendResult<PluginsState>('plugins_add_picked', { token });
  if (answer.error !== undefined) {
    usePlugins.setState({ problem: answer.error });
    throw new Error(answer.error);
  }
  absorbPlugins(answer.value);
}

/** Remove one of the user's own folders. */
export async function removeFolder(path: string): Promise<void> {
  absorbPlugins(await callBackend<PluginsState>('plugins_remove_folder', { path }));
}

/** ⛔ Switch a standard folder on or off. It is never removed. */
export async function setFolderEnabled(path: string, enabled: boolean): Promise<void> {
  absorbPlugins(await callBackend<PluginsState>('plugins_set_folder_enabled', { path, enabled }));
}

/** Let a blocked plugin be tried again. */
export async function unblock(path: string): Promise<void> {
  absorbPlugins(await callBackend<PluginsState>('plugins_unblock', { path }));
}

/**
 * Read the rack for one track. ⚠ Answers the rack it landed — `undefined` when nothing answered
 * — so a caller can act on what the backend said rather than on whatever the store holds by the
 * time it looks (the open panel's follow, `followRackAndPanel`). ⚠ A track the project no longer
 * has answers an empty rack whose `track` is `null`: `wavelyne_app::plugins::rack` never refuses.
 */
export async function refreshRack(track: string | null): Promise<RackView | undefined> {
  if (track === null) {
    useRack.setState({ view: EMPTY_RACK, refusal: undefined });
    return EMPTY_RACK;
  }
  const view = await callBackend<RackView>('device_rack', { track });
  if (view === undefined) return undefined;
  // ⛔ **The producer's own collapse choice survives a refresh.** `view.collapsed`
  // is Rust's *suggestion* — "this rack is long enough to fold" — and it is
  // recomputed on every read. Re-seeding from it meant a rack you had expanded
  // folded shut again the moment you pressed Bypass on a card inside it, and
  // after every add, move, remove and locate.
  //
  // ⚠ Which is why the suggestion is taken only when the rack is for a
  // *different* track from the one whose state this is.
  const sameTrack = useRack.getState().view.track === view.track;
  // ⚠ A selection is of this track's cards, and only of those still on it.
  const held = new Set(view.cards.map((card) => card.id));
  const selected = sameTrack ? useRack.getState().selected.filter((id) => held.has(id)) : [];
  useRack.setState({
    view,
    collapsed: sameTrack ? useRack.getState().collapsed : view.collapsed,
    refusal: undefined,
    selected,
    ...(sameTrack ? {} : { anchor: null }),
  });
  return view;
}

/**
 * ⛔ **Pick a plugin up in the Plugins tab**, so the rack's gaps can light up.
 *
 * ⚠ Passing `null` puts it down — a cancelled drag has to clear this or every
 * gap stays lit for the rest of the session.
 */
export function pickUpPlugin(
  picked: { readonly uid: string; readonly domain: string } | null,
): void {
  useRack.setState({ picked: picked ?? undefined });
}

/**
 * ⛔ **Why a gap will not take what is being dragged**, or `undefined`.
 *
 * ⚠ Read out of the rack's own `drops`, which Rust computed from § 2.4a's one
 * rule. Deciding it here would be a second implementation, and the one that was
 * wrong would be the one a producer was looking at.
 */
export function gapRefusal(view: RackView, domain: string, index: number): string | undefined {
  const rules = view.drops.find((entry) => entry.domain === domain);
  return rules?.gaps.find((gap) => gap.index === index)?.refusal ?? undefined;
}

/** Draw the rack open or collapsed. */
export function setRackCollapsed(collapsed: boolean): void {
  useRack.setState({ collapsed });
}

/**
 * ⛔⛔ **ONE ADD AT A TIME, AND THIS IS NOT A NICETY.**
 *
 * ▶ Owner report: *"if i add a plugin over and over again really fast it
 * crashes the app, it shouldn't try to load it 15 times really fast into the
 * same audio/midi track and then crash"*.
 *
 * ⛔ **Every add spawns a sandbox process.** `device_add` puts the device in the
 * project and then calls `load_device`, which starts `wavelyne-hostproc` and waits
 * for it to hand back a descriptor. Fifteen clicks in a second is fifteen
 * process spawns racing each other, on a command that runs on the **UI
 * thread** — the same shape that made ▶ freeze the app for nine seconds.
 *
 * ⚠ **Dropped, not queued.** A producer hammering the button wants *one* more
 * device, not fifteen; queueing them would honour a gesture nobody made and
 * still take a minute to drain.
 */
let adding = false;

/**
 * ⛔ **Put a scanned plugin into a track's chain.**
 *
 * ⚠ A refusal is kept rather than thrown: § 2.4a's rule produces a *sentence*,
 * and the drop target's whole job is to show it.
 */
export async function addDevice(track: string, uid: string, at: number): Promise<void> {
  if (adding) return;
  adding = true;
  try {
    await addDeviceOnce(track, uid, at);
  } finally {
    adding = false;
  }
}

/** ⚠ For a test that needs the guard not to leak between cases. */
export function resetAddGuardForTest(): void {
  adding = false;
}

async function addDeviceOnce(track: string, uid: string, at: number): Promise<void> {
  // ⛔ **Through `commitSeam`** — DRIFT, code review 2026-09-24. This took
  // `undefined` — no backend, nothing added — as a success: it cleared the
  // refusal, re-read the rack and moved the producer to it. See
  // `state/commit.ts` for the rule.
  if (!(await commitSeam('device_add', { track, uid, at }, refuseRack))) return;
  await refreshRack(track);
  // ⛔⛔ **SHOW THE PRODUCER WHERE IT WENT.**
  //
  // ▶ Owner, 2026-09-05: *"when i add a plugin, it should show the device rack,
  // not the clip rack."* A device added while the editor is on the clip face
  // lands somewhere the producer cannot see, and the only signal that anything
  // happened is a list they are not looking at.
  //
  // ⚠ **After the refresh, not before.** Revealing the rack and then filling it
  // draws one frame of the previous track's chain.
  //
  // ⚠ **Only on success.** The refusal path above returns before this — a
  // producer whose drop was refused must not be moved to a rack that did not
  // change — and so does "no backend", which added nothing either.
  revealDeviceRack();
}

/**
 * ⚠ **Where every rack gesture shows a refusal — one function, not an arrow per
 * call**, because `commitSeam` keeps its ordering per `refuse`. ⚠ Exported for
 * the browser's own rack gestures (a saved sound, a factory chain), which land
 * on the same rack and so in the same line.
 */
export function refuseRack(refusal: string | undefined): void {
  useRack.setState({ refusal });
}

/** ⛔ Take a device out — one undo step, and it comes back with its state. */
export async function removeDevice(track: string, device: string): Promise<void> {
  absorb(await callBackend<SeamState>('device_remove', { track, device }));
  await refreshRack(track);
}

/**
 * ⛔⛔ **Keys this track's plugins from another track's audio, or stops** —
 * TASK-361H, the card's *Sidechain from*.
 *
 * ▶ Freally Takelight hears the key for its *Auto Key* from the beat on its
 * side-chain input, and nothing on the page could name the beat. ⚠ **The
 * track's key, not one device's** (`InputRouting::key_from`): every plugin on
 * the track with a side-chain input hears it. ⛔ A loop is refused by the
 * backend with a sentence, shown where every refused rack gesture shows one —
 * this page does not keep a second opinion about the routing.
 */
export async function setKeyFrom(track: string, source: string | null): Promise<void> {
  if (!(await commitSeam('mixer_set_key_from', { track, source }, refuseRack))) return;
  await refreshRack(track);
}

/** Move a device to another place in the chain. */
export async function moveDevice(track: string, device: string, to: number): Promise<void> {
  // ⛔ Through `commitSeam`, for the reason `addDeviceOnce` gives.
  if (!(await commitSeam('device_move', { track, device, to }, refuseRack))) return;
  await refreshRack(track);
}

/**
 * ⛔⛔ **GROUP THESE DEVICES TOGETHER** — TASK-102.
 *
 * ▶ Owner, 2026-09-04: *"you need to be able to group them together, save the
 * groups, delete them, add an effect to a group, etc., collapse them by their
 * groups, etc., just like Ableton."*
 *
 * ⚠ **The backend moves them together**, because a group scattered through a
 * chain would switch off two devices with something else between them that is
 * still on — see `wavelyne_project::groups`.
 */
export async function groupDevices(
  track: string | null,
  devices: readonly string[],
  name: string,
): Promise<void> {
  if (track === null) return;
  absorb(await callBackend<SeamState>('device_group', { track, devices: [...devices], name }));
  await refreshRack(track);
}

/** ⛔ Take a group apart, leaving its devices where they are. */
export async function ungroupDevices(track: string | null, group: number): Promise<void> {
  if (track === null) return;
  absorb(await callBackend<SeamState>('device_ungroup', { track, group }));
  await refreshRack(track);
}

/**
 * ⛔⛔ **THE GROUP'S ONE DOT** — owner, 2026-09-04.
 *
 * ⚠ It writes the GROUP's switch and never the members', so switching a group
 * off and on again gives back the one device inside it a producer had bypassed
 * on purpose.
 */
export async function setGroupEnabled(
  track: string | null,
  group: number,
  enabled: boolean,
): Promise<void> {
  if (track === null) return;
  absorb(await callBackend<SeamState>('device_group_enabled', { track, group, enabled }));
  await refreshRack(track);
}

/** Fold a group, or unfold it — *"collapse them by their groups"*. */
export async function setGroupCollapsed(
  track: string | null,
  group: number,
  collapsed: boolean,
): Promise<void> {
  if (track === null) return;
  absorb(await callBackend<SeamState>('device_group_collapsed', { track, group, collapsed }));
  await refreshRack(track);
}

/** Rename a group. */
export async function renameGroup(
  track: string | null,
  group: number,
  name: string,
): Promise<void> {
  if (track === null) return;
  absorb(await callBackend<SeamState>('device_group_rename', { track, group, name }));
  await refreshRack(track);
}

/** ⛔ Put a device already on the track into a group. */
export async function addToGroup(
  track: string | null,
  device: string,
  group: number,
): Promise<void> {
  if (track === null) return;
  absorb(await callBackend<SeamState>('device_group_add', { track, device, group }));
  await refreshRack(track);
}

/** ⛔ Bypass a device. It stays loaded and its delay stays compensated. */
export async function setDeviceEnabled(
  track: string,
  device: string,
  enabled: boolean,
): Promise<void> {
  absorb(await callBackend<SeamState>('device_set_enabled', { track, device, enabled }));
  await refreshRack(track);
}

/** Show a hosted plugin's own window. */
export async function openDeviceEditor(track: string, device: string): Promise<void> {
  const answer = await callBackendResult<null>('device_open_editor', { track, device });
  if (answer.error !== undefined) {
    useRack.setState({ refusal: answer.error });
    return;
  }
  const open = useRack.getState().openEditors;
  if (!open.includes(device)) useRack.setState({ openEditors: [...open, device] });
}

/**
 * ⛔⛔ **CLOSE A HOSTED PLUGIN'S OWN WINDOW.**
 *
 * ▶ Wiring review, 2026-09-17. `device_close_editor` was declared, registered
 * and handled, and **nothing called it** — there was an `openDeviceEditor` with
 * no counterpart. So a producer could open a VST's window and had no way to shut
 * it from Wavelyne: the window belongs to the sandbox process, not to this one,
 * and closing the rack does not take it with it.
 *
 * ⚠ The refusal is kept the same way the open's is, because the sandbox can
 * refuse: the plugin may have crashed, or the window may already be gone.
 */
export async function closeDeviceEditor(device: string): Promise<void> {
  // ⚠ **The flag clears whatever the sandbox says.** Rust's handler is
  // `if let Some(sandbox)` — a window that is already gone is a silent no-op —
  // so a refusal here means the plugin is in trouble, not that the window is
  // still up. Either way this side has stopped asking for it.
  const open = useRack.getState().openEditors.filter((id) => id !== device);
  useRack.setState({ openEditors: open });
  const answer = await callBackendResult<null>('device_close_editor', { device });
  if (answer.error !== undefined) useRack.setState({ refusal: answer.error });
}

/**
 * ⛔ **Open one of Wavelyne's own devices' panels** — Phase 7.
 *
 * ⚠ **`null` is an answer, not a failure.** A hosted plugin opens its own
 * window and a device this build does not have is a placeholder in the rack;
 * both come back `null`, and the rack simply does not draw a panel.
 */
export async function openDevicePanel(track: string, device: string): Promise<void> {
  const answer = await callBackendResult<DevicePanelView | null>('device_panel', {
    track,
    device,
  });
  if (answer.error !== undefined) {
    useRack.setState({ refusal: answer.error });
    return;
  }
  useRack.setState({ panel: answer.value ?? undefined, panelFor: device });
}

/** Close whichever panel is open. */
export function closeDevicePanel(): void {
  useRack.setState({ panel: undefined, panelFor: undefined });
}

/**
 * ⛔ **Move one of a device's controls.**
 *
 * ⚠ **The panel is still the BACKEND's answer, never patched here.** The value
 * the DSP ends up with is clamped by `ParamSpec` and the readout is formatted by
 * it, so a panel that guessed the new state locally would be the second answer
 * gate 8 exists to prevent.
 *
 * ⛔⛔ **ONE ROUND TRIP, NOT TWO** — owner report, 2026-09-06: *"playing with
 * the knobs for an instrument did nothing and it froze my app."* This used to
 * `await` `device_set_param` and then `openDevicePanel`, so **every
 * pointermove cost two commands**, the second of which rebuilds every control
 * of the panel from the model. `device_set_param` now answers with both — see
 * `wavelyne_app::ParamChanged` — which keeps the one authority and halves the
 * traffic.
 *
 * ⚠ **`panelFor` is set from the device asked for**, not from whatever was open:
 * a knob can only be turned on the panel that is showing, and pinning it here
 * means a reply that arrives after the producer closed the panel cannot reopen
 * it.
 *
 * ⛔⛔ **AND ONE KNOB TURN AT A TIME, THROUGH `sendLatest`.** ▶ `device_set_param`
 * is `#[tauri::command(async)]` for the same freeze this note records, which
 * means every unawaited pointermove is its own task racing every other one for
 * the same lock. ⛔ A knob drag that changed direction could apply its values
 * out of order and leave the DSP on a value the hand had already passed — the
 * fader had exactly this and the knob is the same shape. ⚠ Keyed per
 * parameter, so two knobs on one panel do not wait for each other.
 */
export function setDeviceParam(
  track: string,
  device: string,
  index: number,
  value: number,
): Promise<void> {
  return sendLatest(`param:${device}:${index}`, async () => {
    const answer = await callBackend<ParamChanged>('device_set_param', {
      track,
      device,
      index,
      value,
    });
    if (answer !== undefined) landParamChanged(device, answer);
  });
}

/**
 * ⛔ **A DEVICE'S `ParamChanged`, LANDED**: the seam absorbed, then the rack's panel the
 * answer's. Every write that turns a device's controls answers this way: a knob, a drawn
 * envelope, a face's own edit or preset.
 *
 * ⚠ The panel only while that device's panel is the one on screen. A reply for a panel the
 * producer has since closed must not put it back.
 */
export function landParamChanged(device: string, answer: ParamChanged): void {
  absorb(answer.seam);
  if (useRack.getState().panelFor === device) {
    useRack.setState({ panel: answer.panel ?? undefined });
  }
  // ⛔ TASK-679C: **the card kept in step** — the answer's panel says which factory preset the
  // device wears and whether it was edited (the project's own record,
  // `wavelyne_app::factory::worn`), and what each control reads now; the rack is not read again
  // for a knob. Without this a knob turned on a CARD left its preset reading as unchanged, and
  // its picture as it was (its revision is its knobs' values), until the next rack read.
  if (answer.panel !== null) landOnCard(device, answer.panel);
}

/**
 * The rack's card for `device` given what `panel` says: the preset mark it wears and the value
 * each of its knobs reads; the same rack when nothing changed.
 *
 * ⛔ **The knobs' values too** (found by the release pass of 2026-11-17, the effect-picture probe):
 * a card's picture is asked again when its revision moves, and with its panel closed that
 * revision is its knobs' values; a knob turned on the card reached the engine, which answered
 * another curve, and the card went on drawing the old one.
 */
function landOnCard(device: string, panel: DevicePanelView): void {
  const { view } = useRack.getState();
  const at = view.cards.findIndex((card) => card.id === device);
  const card = view.cards[at];
  if (card === undefined) return;
  const worn = panel.preset;
  // ⚠ A device that wears no factory preset keeps the name its card has (an instrument's
  // variant, a hosted plugin's own program): only the factory's mark is this answer's to say.
  const name = worn?.name ?? card.presetName;
  const edited = worn?.edited === true;
  // ⚠ By id: the panel lists every control, the card a few of them.
  const now = new Map(panel.params.map((param) => [param.id, param]));
  let moved = false;
  const knobs = card.knobs.map((knob) => {
    const read = now.get(knob.param.id);
    if (read === undefined || read.value === knob.param.value) return knob;
    moved = true;
    return { ...knob, param: read };
  });
  if (!moved && name === card.presetName && edited === (card.presetEdited === true)) return;
  const { presetEdited: _was, ...rest } = card;
  const cards = [...view.cards];
  cards[at] = {
    ...rest,
    knobs: moved ? knobs : card.knobs,
    presetName: name,
    ...(edited ? { presetEdited: true } : {}),
  };
  useRack.setState({ view: { ...view, cards } });
}

/**
 * ⚠ The sentence a refused drawing last put on the rack, so the next drawing
 * that lands takes away its own refusal and never somebody else's.
 */
let drawRefusal: string | undefined;

/**
 * ⛔⛔ **DRAW ONE SIDE OF AN INSTRUMENT'S ENVELOPE BY HAND** — TASK-378, stage 2.
 *
 * ▶ `device_draw_envelope` writes the device's drawn block (`envelope` 0
 * Volume … 3 Pan, `side` 0 A, 1 B) AND turns that side's `Shape` control to
 * *Drawn*, in one undoable operation — so a drawing is one undo step, never a
 * block and a control that could be undone apart. `null` takes the drawing away
 * and puts the control back at `Init`.
 *
 * ⚠ **The same answer as a knob** (`ParamChanged`), landed the same way: the
 * seam, then the panel — and the panel only while it is that device's on
 * screen. ⚠ **Sent at a gesture's end only**, and through `sendLatest` keyed
 * per side, so keys held down and repeating land in the order they were
 * pressed rather than the order their tasks won the lock in.
 *
 * ⛔ **A refusal is the backend's sentence**, on the rack — *"that shape is out
 * of bounds"* — rather than a curve that silently snaps back.
 */
export function drawDeviceEnvelope(
  track: string,
  device: string,
  envelope: number,
  side: number,
  shape: ShapeView | null,
): Promise<void> {
  return sendLatest(`draw:${device}:${envelope}:${side}`, async () => {
    const answer = await callBackendResult<ParamChanged>('device_draw_envelope', {
      track,
      device,
      envelope,
      side,
      shape,
    });
    if (answer.error !== undefined) {
      drawRefusal = answer.error;
      useRack.setState({ refusal: answer.error });
      return;
    }
    if (answer.value === undefined) return;
    // ⚠ Its own refusal taken away first: the rack is all this touches, and `absorb` never does.
    if (drawRefusal !== undefined && useRack.getState().refusal === drawRefusal) {
      useRack.setState({ refusal: undefined });
    }
    drawRefusal = undefined;
    landParamChanged(device, answer.value);
  });
}

/**
 * ⛔ **A device's settings as a pasteable line** — TASK-084.
 *
 * ⚠ `undefined` for a hosted plugin, whose state is an opaque vendor blob that
 * no line could carry.
 */
export async function deviceRecipe(track: string, device: string): Promise<string | undefined> {
  const answer = await callBackendResult<string | null>('device_recipe', { track, device });
  if (answer.error !== undefined) {
    useRack.setState({ refusal: answer.error });
    return undefined;
  }
  return answer.value ?? undefined;
}

/**
 * ⛔ **What a pasted line would change** — § F-18's preview.
 *
 * ▶ Answers the backend's own sentence as a `string` when the line is refused,
 * because *"that recipe sets Threshold to 12, and it goes from −60 to 0"* is
 * something a producer can act on and "invalid" is not. ⚠ Nothing is written
 * either way; only [`applyDeviceRecipe`] does that.
 */
export async function previewDeviceRecipe(
  track: string,
  device: string,
  recipe: string,
): Promise<RecipePreview | string> {
  const answer = await callBackendResult<RecipePreview>('device_recipe_preview', {
    track,
    device,
    recipe,
  });
  if (answer.error !== undefined) return answer.error;
  // ⛔ **No backend is a sentence, not a preview** — found by reading,
  // 2026-09-24. This was `answer.value!`: `undefined` typed as a
  // `RecipePreview`, which the panel drew as a preview of nothing. ⚠ The panel
  // shows a string as the refusal, which is what this is.
  return answer.value ?? NO_PREVIEW;
}

/** ⚠ What a recipe preview says when there is no engine here to ask. */
const NO_PREVIEW = 'Wavelyne could not check that recipe here. Nothing has changed.';

/** ⛔ Put a pasted recipe in. **One gesture, so one undo step.** */
export async function applyDeviceRecipe(
  track: string,
  device: string,
  recipe: string,
): Promise<void> {
  // ⛔ **Through `commitSeam`** — DRIFT, code review 2026-09-24. This never
  // cleared its refusal on success, so a pasted recipe that worked sat under the
  // sentence about the one that had not — and it took "no backend" as a
  // success and re-read the panel.
  if (!(await commitSeam('device_apply_recipe', { track, device, recipe }, refuseRack))) return;
  await openDevicePanel(track, device);
}

/**
 * ⛔ **Save the whole rack as a chain preset** — TASK-084A.
 *
 * ⚠ Answers `false` when the producer cancelled the dialog, which is not an
 * error and must not be shown as one.
 */
export async function saveChainPreset(track: string, name: string): Promise<boolean> {
  const answer = await callBackendResult<boolean>('chain_preset_save', { track, name });
  if (answer.error !== undefined) {
    useRack.setState({ refusal: answer.error });
    return false;
  }
  return answer.value ?? false;
}

/**
 * ⛔ **Recall one onto a track** — TASK-084A.
 *
 * ▶ Answers the preset's own warnings — a plugin at a different version than it
 * was saved against has its state restored and says so. ⚠ `undefined` is a
 * cancelled dialog, which is a different thing from "no warnings".
 */
export async function recallChainPreset(track: string): Promise<readonly string[] | undefined> {
  const answer = await callBackendResult<PresetRecall | null>('chain_preset_load', { track });
  if (answer.error !== undefined) {
    useRack.setState({ refusal: answer.error });
    return undefined;
  }
  const recalled = answer.value ?? null;
  if (recalled === null) return undefined;
  absorb(recalled.state);
  await refreshRack(track);
  return recalled.warnings;
}

/** ⛔ FR-042's *Reload*: throw a crashed plugin away and load it again. */
export async function reloadDevice(track: string, device: string): Promise<void> {
  const answer = await callBackendResult<null>('device_reload', { track, device });
  if (answer.error !== undefined) useRack.setState({ refusal: answer.error });
}

/** ⛔ *Locate…* — point at the file and have it verified before it binds. */
export async function locateDevice(track: string, device: string): Promise<void> {
  // ⛔ Through `commitSeam`, for the reason `addDeviceOnce` gives.
  if (!(await commitSeam('device_locate', { track, device }, refuseRack))) return;
  await refreshRack(track);
}

/** ⚠ Test-only: put both stores back where they started. */
export function resetPluginsForTest(): void {
  usePlugins.setState({ state: undefined, loaded: false, problem: undefined });
  useRack.setState({
    view: EMPTY_RACK,
    collapsed: false,
    refusal: undefined,
    picked: undefined,
    selected: [],
    anchor: null,
  });
}
