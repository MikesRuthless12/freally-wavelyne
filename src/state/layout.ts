/**
 * The panel system: which regions exist, which are showing, and how big they
 * are.
 *
 * ⛔ **The button IS the state** (§ F-34). There is no separate menu item that
 * can disagree with it, and `aria-pressed` reflects the region's real
 * visibility rather than a copy of it kept beside the button. Everything reads
 * `usePreferences`, which is the one place the answer lives and the one place
 * it is persisted from.
 *
 * ⚠ Region visibility and size are **per machine**. Per-project layout arrives
 * with the project model in Phase 3, and `product-vision.md` § Layout system
 * already says which wins when they disagree: the machine, because a layout
 * from somebody else's 4K display must not decide what this one opens at.
 */

import { useMemo } from 'react';
import { create } from 'zustand';

import type { GlyphName } from '../components/glyphs/geometry';
import type { ShortcutId } from '../lib/shortcuts';
import { playMove } from '../lib/interfaceSounds';

import {
  attachPanel,
  detachPanel,
  hidePanelWindow,
  insistOnPanel,
  returnPanel,
  showPanelWindow,
  usePanels,
} from './panels';

import {
  DETACHABLE_IDS,
  PANEL_IDS,
  SPLIT_MAX,
  isDetachable,
  isPoppable,
  splitMin,
  usePreferences,
  type DetachableId,
  type PanelId,
  type PoppableId,
  type SplitId,
} from './preferences';

export type { DetachableId, PanelId, SplitId };
export { DETACHABLE_IDS, PANEL_IDS };

/** Every region of the frame: the panels, the arrangement and the prompter. */
export type RegionId = DetachableId | PanelId;

/** Everything the titlebar needs to draw one region's button. */
export interface PanelDescriptor {
  readonly id: PanelId;
  /** Which of the twelve § F-34 glyphs this region wears. */
  readonly glyph: GlyphName;
  /** The i18n key for the region's name. */
  readonly labelKey: string;
  /**
   * The i18n key for **what the region is for**, one sentence.
   *
   * ⛔ It says what the panel *does*, not what state it is in. That is the
   * difference between a status bar worth reading and a status bar that echoes
   * the label already on screen — and it is what makes these sentences still
   * true in Phase 5, when the panels have something in them.
   */
  readonly hintKey: string;
  /** The action in the shortcut registry that toggles it. */
  readonly shortcut: ShortcutId;
}

/**
 * The nine panels, in the order they appear in the titlebar.
 *
 * ⚠ The order matches `Mod+1…9`, so the row a user sees and the numbers they
 * press are the same sequence.
 *
 * ⚠ Seven of the twelve glyphs are not here, and that is not an oversight:
 * § F-34 specifies a set of twelve and TASK-017A ships all twelve. Arrangement,
 * Piano roll, Drum grid, Devices, Lyrics, Automation and Timelapse belong to
 * surfaces that arrive in later phases — drawing them now costs nothing and
 * drawing them later, in a hurry, beside eleven that already exist, is how the
 * set stops looking like a set.
 */
export const PANELS: readonly PanelDescriptor[] = [
  {
    id: 'explorer',
    glyph: 'fileExplorer',
    labelKey: 'panels.explorer',
    hintKey: 'panels.explorerHint',
    shortcut: 'panel.explorer',
  },
  // ⛔⛔ **THE PATTERN RACK** — OWNER-B3. ⚠ Second in the row, beside the
  // explorer: the two are where a producer goes to FETCH something, and the
  // editor and the mixer are where they work on it. ⛔ A toggle like the rest
  // again since TASK-398B (owner, 2026-10-31: *"the pattern rack docks above
  // the arrangement just like FL Studio's"*): it shows and hides the rack over
  // the timeline, where from 2026-09-16 it swapped the centre between them.
  {
    id: 'patterns',
    glyph: 'patterns',
    labelKey: 'panels.patterns',
    hintKey: 'panels.patternsHint',
    shortcut: 'panel.patterns',
  },
  {
    id: 'editor',
    glyph: 'pianoRoll',
    labelKey: 'panels.editor',
    hintKey: 'panels.editorHint',
    shortcut: 'panel.editor',
  },
  {
    id: 'mixer',
    glyph: 'mixer',
    labelKey: 'panels.mixer',
    hintKey: 'panels.mixerHint',
    shortcut: 'panel.mixer',
  },
  {
    id: 'room',
    glyph: 'room',
    labelKey: 'panels.room',
    hintKey: 'panels.roomHint',
    shortcut: 'panel.room',
  },
  // ⛔⛔ **THE STAGE** — Phase M3, TASK-372. Last in the row, as it is last in
  // `PANEL_IDS` (`Mod+6`): the newest region, and the one that opens hidden.
  {
    id: 'stage',
    glyph: 'stage',
    labelKey: 'panels.stage',
    hintKey: 'panels.stageHint',
    shortcut: 'panel.stage',
  },
  // ⛔⛔ **THE SHEETS** — Phase M4, TASK-390's answer (owner, 2026-11-02): a
  // panel of its own like the Stage, hidden by default — `Mod+7`, last in the
  // row as it is last in `PANEL_IDS`.
  {
    id: 'sheets',
    glyph: 'sheets',
    labelKey: 'panels.sheets',
    hintKey: 'panels.sheetsHint',
    shortcut: 'panel.sheets',
  },
  // ⛔⛔ **THE LESSONS** — Phase M5, TASK-401 (TASK-400's answer, owner
  // 2026-11-04: *"A Lessons panel of its own, like the Stage and Sheets: a
  // titlebar key, View ▸ Lessons, a `Mod+` number, hidden by default"*) —
  // `Mod+8`, last in the row as it is last in `PANEL_IDS`.
  {
    id: 'lessons',
    glyph: 'lessons',
    labelKey: 'panels.lessons',
    hintKey: 'panels.lessonsHint',
    shortcut: 'panel.lessons',
  },
  // ⛔⛔ **THE FINAL CHECK** — Phase M6, TASK-417–419 (TASK-410's answer, owner
  // 2026-11-04: *"One Final check window, like the Mixer: a titlebar key and
  // View ▸ Final check"*) — `Mod+9`, last in the row as it is last in
  // `PANEL_IDS`; a window of its own by default (`POPPABLE_IDS`).
  {
    id: 'finalcheck',
    glyph: 'finalcheck',
    labelKey: 'panels.finalcheck',
    hintKey: 'panels.finalcheckHint',
    shortcut: 'panel.finalcheck',
  },
];

/**
 * ⛔⛔ **THE ARRANGEMENT AS A WINDOW, WITHOUT MAKING IT A PANEL.**
 *
 * ▶ Owner instruction, 2026-09-02: *"i want the arrangment view to be able to
 * pop out ... by pop out, i mean detach from the app"*.
 *
 * ⚠ **Deliberately NOT in [`PANELS`]**, which is the titlebar's show/hide row.
 * Hiding the arrangement would leave a DAW with nowhere to put a clip, so it has
 * no button there and never will — and that reasoning says nothing about
 * *detaching*, which moves it to another display rather than taking it away.
 *
 * ⚠ It carries no `shortcut`, for the same reason: there is nothing to toggle.
 */
export const ARRANGEMENT_REGION = {
  id: 'arrangement',
  glyph: 'arrangement',
  labelKey: 'regions.arrangement',
  hintKey: 'regions.arrangementHint',
} as const;

/**
 * ⛔⛔ **THE PROMPTER AS A WINDOW ON THE SINGER'S SCREEN** — TASK-119, § F-14.
 *
 * ▶ § F-14's third display mode: *"a detached window for a second display"*.
 *
 * ⚠ **Not in [`PANELS`]**, exactly like the arrangement above and for a
 * different reason: the prompter is not a region of the application's layout at
 * all. It has no place inside the frame to be shown or hidden — its inline mode
 * is a row of the Lyric Lane and its floating mode is a layer over everything —
 * so a titlebar button would be a switch for a rectangle that does not exist.
 *
 * ⚠ It carries no `shortcut`, for the same reason `ARRANGEMENT_REGION` does
 * not: `shortcuts.ts` records that an entry with no handler is a defect.
 *
 * ⚠ **The `lyrics` glyph**, which is the one the Lyric Lane's own toggle wears.
 * The detached window is the same words in another place, so it is the same
 * mark — a second glyph would say it was a second feature.
 */
export const PROMPTER_REGION = {
  id: 'prompter',
  glyph: 'lyrics',
  labelKey: 'regions.prompter',
  hintKey: 'regions.prompterHint',
} as const;

/** The name, glyph and one-line description a detached window draws itself from. */
export interface RegionMeta {
  readonly glyph: GlyphName;
  readonly labelKey: string;
  readonly hintKey: string;
}

/**
 * ⛔⛔ **EVERY DETACHABLE REGION HAS ONE, AND `tsc` IS WHAT SAYS SO.**
 *
 * ⚠ **This used to be a `find` returning `| undefined`**, and `PanelWindow`
 * answered the `undefined` with `return null` — so a region added to
 * `DETACHABLE_IDS` without an entry here compiled clean, opened a real window,
 * and drew **nothing at all**, with no error in any console. That is the shape
 * of defect that made the whole of Phase 9 unreachable, one layer down.
 *
 * ⛔ `satisfies Record<DetachableId, RegionMeta>` is the fix and it is a
 * compile-time one: the next region cannot reach a window until it has a name.
 * A gate would have had to remember to check; this cannot be forgotten.
 */
const REGION_META = {
  // ⚠ Built from `PANELS` rather than retyped, so the titlebar's name for a
  // region and its detached window's name cannot drift apart.
  ...(Object.fromEntries(PANELS.map((panel) => [panel.id, panel])) as Record<
    PanelId,
    PanelDescriptor
  >),
  arrangement: ARRANGEMENT_REGION,
  prompter: PROMPTER_REGION,
} satisfies Record<RegionId, RegionMeta>;

/**
 * ⛔ **Every region's name, glyph and hint**, for the places that draw one: the
 * frame's region headers and splitters, the detached window's own header, and
 * the region header's detach button.
 *
 * ⚠ `PANELS` plus the arrangement and the prompter — see [`ARRANGEMENT_REGION`]
 * and [`PROMPTER_REGION`] for why the lists are different. ⚠ The stage, the
 * sheets and the lessons are panels and never windows (`DETACHABLE_IDS`), and
 * have their names all the same.
 */
export function regionMeta(id: RegionId): RegionMeta {
  return REGION_META[id];
}

/**
 * ⛔⛔ **THE ONE WRITER OF A REGION'S VISIBILITY.** Shows or hides a region, and
 * remembers it.
 *
 * ▶ **Because "asking for a region insists on it" has to be a property of
 * writing the preference, not something each opener remembers.** ⚠ There are two
 * openers today and five call sites across the menu bar, the shortcut table, the
 * timeline and the titlebar; the next one — a menu item, a *reveal the room when
 * a peer joins*, a deep link — would reintroduce the unreachable-region bug on
 * an 853 CSS px laptop by simply not knowing about a second call.
 *
 * ⚠ **Only on the way ON.** Insisting while hiding something would leave a flag
 * set for a region nobody asked to see.
 */
function setPanelShown(id: PanelId, shown: boolean): void {
  const { panels, update } = usePreferences.getState();
  // ⛔ **Only when the region is ACTUALLY collapsed right now.**
  //
  // ⚠ It insisted on every open, and `insisted` is never cleared — so opening
  // the room on a wide screen set the flag, and dragging the window narrow
  // afterwards no longer collapsed it. ▶ One session of ordinary use and the
  // documented collapse order applied to nothing, including the editor, which
  // `showPanel` opens implicitly on every clip double-click.
  if (shown && collapsedAt(useViewport.getState().width).includes(id)) {
    insistOnPanel(id);
  }
  // ⛔ A panel the walkthrough borrowed shows and hides here for the session —
  // `usePanels.lent` — and the saved layout is never touched by it.
  if (isPoppable(id) && usePanels.getState().lent[id] !== undefined) {
    usePanels.setState((state) => ({ lent: { ...state.lent, [id]: shown } }));
    return;
  }
  if (panels[id] !== shown) update({ panels: { ...panels, [id]: shown } });
}

/** What the walkthrough has borrowed into this window — see `usePanels.lent`. */
type Lent = Readonly<Partial<Record<PoppableId, boolean>>>;

/**
 * ⛔⛔ **WHETHER A PANEL LIVES IN A WINDOW OF ITS OWN** — TASK-398B, see
 * `POPPABLE_IDS`. The one place the answer is read, so the toggle, the frame and
 * the button cannot disagree about it.
 */
export function livesInWindow(id: PanelId): boolean {
  return inWindow(id, usePreferences.getState().poppedOut, usePanels.getState().lent);
}

/**
 * The rule itself, pure: a panel that can be a window, whose home is one — and
 * that the walkthrough has not borrowed into this window for now.
 */
function inWindow(
  id: PanelId,
  poppedOut: Readonly<Record<PoppableId, boolean>>,
  lent: Lent,
): boolean {
  return isPoppable(id) && poppedOut[id] && lent[id] === undefined;
}

/** Shows or hides a region, and remembers it. */
export function togglePanel(id: PanelId): void {
  // ⛔⛔ **A PANEL THAT LIVES IN A WINDOW: ITS TOGGLE OPENS AND HIDES THE WINDOW**
  // — TASK-398B (owner, 2026-11-02: *"each titlebar toggle opens its panel's
  // window"*). ⚠ Read from Rust's answer (`away`), never a copy: the window's
  // own ✕ and Alt+F4 hide it without a page hearing, and the mask tells this
  // one. Its sounds are a panel shown and hidden — nothing popped anywhere.
  if (isPoppable(id) && livesInWindow(id)) {
    const open = usePanels.getState().away[id];
    playMove(open ? 'panel.hide' : 'panel.show');
    void (open ? hidePanelWindow(id) : showPanelWindow(id));
    return;
  }
  // ⛔ **A region out in its own window is RAISED** — CRB16, 2026-09-24. ⚠ Since
  // TASK-398B a docked panel is out only on its way between homes; raising it
  // is still the one answer that cannot draw it twice.
  if (isDetachable(id) && usePanels.getState().away[id]) {
    void detachPanel(id);
    return;
  }
  // ⚠ **What the producer SEES, not what the preference holds** — see
  // `panelIsShown`. Pressing an unlit button lights it, always.
  const shown = panelIsShown(id);
  // ⛔ **Its interface sound, as it starts to move** — the timing table's
  // `panel.show` / `panel.hide`. ⚠ Here, at the producer's press, and not where
  // a region watches its own visibility: a layout restored at startup, or
  // another window's preference arriving, moves no hand and makes no sound.
  playMove(shown ? 'panel.hide' : 'panel.show');
  setPanelShown(id, !shown);
}

/**
 * ⛔ **Shows the producer where something landed on the timeline** — the
 * Pattern Rack's *Place* (TASK-387B). ⚠ The arrangement is always on screen
 * under the rack (TASK-398B/C, owner 2026-10-31: *"the pattern rack docks above
 * the arrangement just like FL Studio's"*; it has no hide), so there is nothing
 * to do — unless it is out in its own window, which is then brought to the
 * front.
 */
export function revealArrangement(): void {
  if (usePanels.getState().away.arrangement) void detachPanel('arrangement');
}

/**
 * ⛔ **Shows a region that may already be showing.**
 *
 * ⚠ Not `togglePanel`. Double-clicking a clip must OPEN the editor — using
 * the toggle would close it for anyone who already had it open, which is the
 * opposite of what the gesture asks for and is a bug a producer meets on their
 * second double-click rather than their first.
 */
export function showPanel(id: PanelId): void {
  // ⛔⛔ **A panel that lives in a window: that window opens** — TASK-398B. A
  // double-click on a clip with the editor in its own window opens the window
  // (or raises it); setting the docked flag would draw nothing anywhere.
  if (isPoppable(id) && livesInWindow(id)) {
    if (!usePanels.getState().away[id]) playMove('panel.show');
    void showPanelWindow(id);
    return;
  }
  // ⛔ **A region that is out in a window of its own is RAISED, not redrawn**
  // — TASK-063A, FR-008. Setting the preference would put a second copy of the
  // same panel inside the application window and leave a producer looking at
  // two of them, one of which is not the one their gesture reached.
  if (isDetachable(id) && usePanels.getState().away[id]) {
    void detachPanel(id);
    return;
  }
  // ⚠ **Called even when it is already on**: it may be on AND collapsed, which
  // is exactly the case where `showPanel` looks as if it did nothing.
  // ⛔ Its interface sound only when it was not on screen: the editor opened
  // by a double-click on a clip moves; one already open does not.
  if (!panelIsShown(id)) playMove('panel.show');
  setPanelShown(id, true);
}

/**
 * ⛔⛔ **POPS A REGION OUT INTO A WINDOW OF ITS OWN** — the region header's ⇱
 * (TASK-063A), and since TASK-398B a panel's new HOME: *"popped out again"*,
 * remembered per machine (`Preferences.poppedOut`), so its toggle opens and
 * hides that window from then on. ⚠ The arrangement and the prompter have no
 * toggle and no home to remember: theirs stays the session gesture it was.
 *
 * ⚠ A panel the walkthrough borrowed is the producer's again: its home is now
 * this window of its own, and the walkthrough's close leaves it there.
 */
export function popOutPanel(id: DetachableId): void {
  if (isPoppable(id)) {
    returnPanel(id);
    const { poppedOut, update } = usePreferences.getState();
    if (!poppedOut[id]) update({ poppedOut: { ...poppedOut, [id]: true } });
  }
  void detachPanel(id);
}

/**
 * ⛔⛔ **DOCKS A REGION BACK INTO THE MAIN WINDOW** — its window's ⇲ (TASK-063A),
 * and since TASK-398B a panel's new home: *"docked back in"*, remembered.
 *
 * ⚠ **Docked SHOWING.** A producer who docks a panel in wants to see it there;
 * one that started in a window has `panels[id]` off (the first-run layout), and
 * keeping that would dock it in hidden — a press that made it vanish. ⚠ Written
 * by the panel's own window, the one whose button was pressed: the main window
 * takes it from the preferences counter (`state/windows.ts`).
 */
export function dockPanel(id: DetachableId): void {
  if (isPoppable(id)) {
    returnPanel(id);
    const { poppedOut, panels, update } = usePreferences.getState();
    update({ poppedOut: { ...poppedOut, [id]: false }, panels: { ...panels, [id]: true } });
  }
  void attachPanel(id);
}

/**
 * ⛔ **The window's own close: hides it, and the panel still lives there** —
 * TASK-398B (owner: *"the window's own close hides it again"*). Its toggle opens
 * it again where it was left. ⚠ The sound is a panel hidden — nothing docked.
 */
export function closePanelWindow(id: DetachableId): void {
  playMove('panel.hide');
  void hidePanelWindow(id);
}

/**
 * ⛔ **The documented collapse order: peers → explorer → mixer → editor.**
 *
 * `product-vision.md` § Layout system fixes this order, and it is fixed for a
 * reason: the thing a producer can least afford to lose as the window narrows
 * is the arrangement, and the thing they can most afford to lose is the room
 * roster. Written as data so the order is one list rather than four `if`s.
 *
 * ⚠ **These widths are reached in real life on real machines.** The window's
 * own minimum is 1280 *physical* pixels, and at 150 % OS scaling that is about
 * 853 CSS pixels — so a laptop at the display scaling Windows ships with lands
 * in the middle of this table.
 */
export const COLLAPSE_BREAKPOINTS: readonly { readonly id: PanelId; readonly below: number }[] = [
  { id: 'room', below: 1180 },
  { id: 'explorer', below: 980 },
  { id: 'mixer', below: 820 },
  { id: 'editor', below: 700 },
];

/** Which regions this width cannot fit, whatever the user asked for. */
export function collapsedAt(width: number): readonly PanelId[] {
  return COLLAPSE_BREAKPOINTS.filter((entry) => width < entry.below).map((entry) => entry.id);
}

/**
 * How wide the frame is, so the row of buttons and the frame agree about what
 * fits.
 *
 * ⚠ A store rather than a prop: `PanelButtons` lives in the titlebar and the
 * frame lives below it, so there is no component that owns both. Threading the
 * width through the titlebar would make the titlebar know about layout, which
 * is the coupling that ends with two answers to "is the mixer showing?".
 */
interface ViewportState {
  readonly width: number;
  readonly setWidth: (width: number) => void;
}

/**
 * ⛔ The Settings pages, by id. `Settings.tsx` asserts its own `SECTIONS` list
 * satisfies this, so a page added there without a name here is a compile error
 * rather than a menu item that opens the wrong screen.
 */
export type SettingsSectionId =
  | 'general'
  | 'appearance'
  // ⛔ TASK-1343: Settings ▸ Accessibility (the owner, 2026-12-04).
  | 'accessibility'
  | 'audio'
  | 'midi'
  | 'recording'
  | 'export'
  | 'plugins'
  | 'language'
  | 'collaboration'
  | 'shortcuts'
  // ⛔ The auto-updater's disclosure and its two controls — TASK-128, § F-32.
  | 'updates'
  | 'credits'
  | 'about';

interface SettingsState {
  readonly open: boolean;
  readonly section: SettingsSectionId;
  readonly setOpen: (open: boolean) => void;
  readonly toggle: () => void;
  readonly setSection: (section: SettingsSectionId) => void;
  readonly openAt: (section: SettingsSectionId) => void;
}

/**
 * Is the Settings modal open?
 *
 * ⛔ **A store, for the same reason the viewport width is one.** The button
 * that opens Settings lives in the titlebar's row beside the five panel buttons
 * and the modal it opens lives below — there is no component that owns both, so
 * threading it through `Titlebar` made a component that never reads the value
 * carry it anyway. § F-34's *"the button IS the state"* holds structurally for
 * the five regions; this is the sixth.
 */
export const useSettingsOpen = create<SettingsState>((set) => ({
  open: false,
  // ⛔⛔ **THE SECTION LIVES HERE, NOT IN `Settings.tsx`'s `useState`.**
  //
  // ▶ It was component state, so the tab strip was its only writer — the same
  // defect recorded on `useEditorFace` below, from the same direction. The Help
  // menu has an obvious answer to *"which page do I want?"* (Shortcuts,
  // Credits, About) and no way to say so; it would have had to open Settings on
  // `general` and leave the producer to hunt.
  section: 'general',
  setOpen: (open) => {
    set({ open });
  },
  toggle: () => {
    set((state) => ({ open: !state.open }));
  },
  setSection: (section) => {
    set({ section });
  },
  /** Opens Settings **at** a page — the one thing a menu item needs. */
  openAt: (section) => {
    set({ open: true, section });
  },
}));

/**
 * ⛔⛔ **WHICH FACE THE EDITOR REGION IS SHOWING** — the clip, or the device
 * rack.
 *
 * ▶ Owner report, 2026-09-05: *"i don't know why, but when i add a plugin, it
 * should show the device rack, not the clip rack."*
 *
 * ⛔ **It was `useState` INSIDE `Editor.tsx`, which is why adding a device could
 * not reveal the rack.** The tab strip could set it and nothing else could —
 * so the one gesture that has an obvious answer to *"which face do I want
 * now?"* had no way to say so. ⚠ This is the same defect this repository keeps
 * finding from the other direction: a mechanism whose only writer is the
 * control beside it.
 *
 * ⚠ **A store rather than a prop threaded down**, because the writer is
 * `state/plugins.ts` — three components away, on the far side of a backend
 * round trip. A prop chain from `AppFrame` to `addDevice` is not a chain that
 * exists.
 *
 * ⚠ **Session state, not a preference.** Which tab a producer left the editor
 * on is not something they would want restored a week later, and persisting it
 * would open a project on the rack of a track they have not selected yet.
 */
export type EditorFace = 'clip' | 'rack';

interface EditorFaceState {
  readonly face: EditorFace;
}

export const useEditorFace = create<EditorFaceState>(() => ({
  face: 'clip',
}));

/** Show one face of the editor region. ⚠ The tab strip and every reveal below. */
export function showEditorFace(face: EditorFace): void {
  useEditorFace.setState({ face });
}

/**
 * ⛔ **Reveal the device rack**, because something was just put in it.
 *
 * ⚠ **Named for the REASON rather than the effect**, so a reader of `addDevice`
 * sees why it is called there. A bare `showEditorFace('rack')` at that call
 * site reads as an unexplained UI poke.
 */
export function revealDeviceRack(): void {
  showEditorFace('rack');
}

export const useViewport = create<ViewportState>((set) => ({
  // ⚠ Starts at the design width rather than 0. Zero would report every region
  // collapsed for the first frame, and the row would flash six disabled
  // buttons on every launch.
  width: 1440,
  setWidth: (width) => {
    set({ width });
  },
}));

/**
 * ⛔⛔ **WHETHER A REGION IS ACTUALLY ON SCREEN IN THIS WINDOW, IN ONE PLACE.**
 *
 * ▶ **The frame draws from this, and a docked toggle reads the same thing.**
 * ⚠ `togglePanel` used to flip the raw *preference*, which disagrees with what
 * a producer sees the moment a region is collapsed: the button showed **off**
 * while the preference said on, so pressing it turned the preference **off** and
 * the region stayed hidden. ⛔ An unlit button that does not light when pressed
 * is the shape § F-34 exists to forbid, and it was the last thing standing
 * between an 853 CSS px laptop and a room.
 */
export function panelIsShown(id: PanelId): boolean {
  const { panels, poppedOut } = usePreferences.getState();
  const { away, insisted, lent } = usePanels.getState();
  return isShown(
    id,
    panels,
    poppedOut,
    collapsedAt(useViewport.getState().width),
    insisted,
    away,
    lent,
  );
}

/**
 * ⛔⛔ **WHETHER A PANEL'S BUTTON IS LIT: IT IS ON SCREEN, WHEREVER IT LIVES** —
 * TASK-398B. Docked, that is [[panelIsShown]]; in a window of its own, it is that
 * window showing — Rust's answer (`away`), so a window closed by its own ✕ or
 * by Alt+F4 puts the button out with nothing on the page having heard.
 */
export function panelIsLit(id: PanelId): boolean {
  return isLit(id, panelIsShown(id), usePanels.getState().away);
}

/**
 * ⛔ **The visibility rule itself**, pure, so the button and the frame read the
 * same expression: asked for, and either not collapsed or insisted on — and
 * neither living in a window of its own (TASK-398B) nor out in one now. ⚠ A
 * panel the walkthrough borrowed is asked for by its lending, not its flag.
 */
function isShown(
  id: PanelId,
  panels: Readonly<Record<PanelId, boolean>>,
  poppedOut: Readonly<Record<PoppableId, boolean>>,
  collapsed: readonly PanelId[],
  insisted: Readonly<Record<PanelId, boolean>>,
  away: Readonly<Record<DetachableId, boolean>>,
  lent: Lent,
): boolean {
  // ⛔ A panel that lives in a window is drawn there and never here, whatever
  // its docked flag says — one mixer, not two.
  if (inWindow(id, poppedOut, lent)) return false;
  // ⚠ The stage, the sheets and the lessons are never away: they cannot be windows.
  if (isDetachable(id) && away[id]) return false;
  const asked = (isPoppable(id) ? lent[id] : undefined) ?? panels[id];
  return asked && (!collapsed.includes(id) || insisted[id]);
}

/** ⛔ The lit rule, pure: shown here, or showing in a window of its own. */
function isLit(
  id: PanelId,
  shown: boolean,
  away: Readonly<Record<DetachableId, boolean>>,
): boolean {
  return shown || (isDetachable(id) && away[id]);
}

/**
 * ⛔ **The regions this window is too narrow for, as a SUBSCRIPTION to the
 * answer rather than to the width.**
 *
 * ⚠ Subscribing to `width` itself re-rendered the whole frame on every pixel of
 * a window resize, although the answer only changes at four breakpoints. The
 * selector returns a string, so zustand compares it by value and the frame
 * renders only when a region actually crosses one.
 */
function useCollapsedAt(): readonly PanelId[] {
  const key = useViewport((state) => collapsedAt(state.width).join(' '));
  return useMemo(() => (key === '' ? [] : (key.split(' ') as PanelId[])), [key]);
}

/** Every region's real visibility, for the frame. */
export function useShownPanels(): Readonly<Record<PanelId, boolean>> {
  const panels = usePreferences((state) => state.panels);
  // ⛔ TASK-398B: a panel that lives in a window is never drawn here.
  const poppedOut = usePreferences((state) => state.poppedOut);
  const collapsed = useCollapsedAt();
  // ⛔ **A region that is out is not drawn here** — TASK-063A, FR-008.
  // Otherwise detaching the mixer would leave two of them: the one on the
  // second display, and the one the frame went on drawing in its place.
  const away = usePanels((state) => state.away);
  // ⛔⛔ **AND WHAT THE PRODUCER ASKED FOR ANYWAY** — TASK-116. ⚠ Collapsing is
  // a default, not a lock: below 1180 CSS px the room used to be hidden with its
  // button DISABLED, and an ordinary laptop at 150 % scaling sits at ~853 — so
  // there was no way to open a room at all. See `insistOnPanel`.
  const insisted = usePanels((state) => state.insisted);
  // ⛔ And what the walkthrough borrowed into this window — see `usePanels.lent`.
  const lent = usePanels((state) => state.lent);
  return Object.fromEntries(
    PANEL_IDS.map((id) => [id, isShown(id, panels, poppedOut, collapsed, insisted, away, lent)]),
  ) as Record<PanelId, boolean>;
}

/**
 * ⛔ **Every panel's button, lit or not** — see [[panelIsLit]]. ⚠ The titlebar's
 * row reads this and not `useShownPanels`: a mixer showing in its own window is
 * a lit mixer button, though the frame draws no mixer.
 */
export function useLitPanels(): Readonly<Record<PanelId, boolean>> {
  const shown = useShownPanels();
  const away = usePanels((state) => state.away);
  return Object.fromEntries(PANEL_IDS.map((id) => [id, isLit(id, shown[id], away)])) as Record<
    PanelId,
    boolean
  >;
}

/**
 * Regions the window is too narrow for.
 *
 * ⚠ **Their buttons are marked, not disabled** — TASK-116. ▶ They used to carry
 * a `disabledReason`, which is § F-34's own disabled state and was the right
 * shape for a control that could do nothing. ⛔ But collapsing a region and
 * disabling its only opener means the region is **unreachable**, and for the
 * room that made § F-07's sixty-second target unreachable too on a laptop at
 * the scaling Windows ships with. See `insistOnPanel`.
 */
export function useCollapsedPanels(): readonly PanelId[] {
  const collapsed = useCollapsedAt();
  // ⛔ **Collapsed AND NOT OVERRULED.** ⚠ It used to report a region the producer
  // had insisted on as collapsed anyway, so `PanelButtons` had to re-derive the
  // real answer as `collapsed.includes(id) && !shown[id]` — the visibility rule
  // written a second time, in a component, where it can drift.
  const insisted = usePanels((state) => state.insisted);
  // ⛔ TASK-398B: **and not living in a window of its own.** The main window's
  // width says nothing about a panel that is not in it, and "too narrow" on a
  // button that opens a window would be a sentence about the wrong window.
  const poppedOut = usePreferences((state) => state.poppedOut);
  const lent = usePanels((state) => state.lent);
  return collapsed.filter((id) => !insisted[id] && !inWindow(id, poppedOut, lent));
}

/** How big a resizable region is. */
export function usePanelSize(id: SplitId): number {
  return usePreferences((state) => state.panelSizes[id]);
}

/** Resizes a region, clamped to what a person can still grab and still read. */
export function setPanelSize(id: SplitId, size: number): void {
  const { panelSizes, update } = usePreferences.getState();
  const clamped = Math.min(SPLIT_MAX, Math.max(splitMin(id), Math.round(size)));
  if (clamped === panelSizes[id]) return;
  update({ panelSizes: { ...panelSizes, [id]: clamped } });
}
