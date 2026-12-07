/**
 * ⛔⛔ **THE WALKTHROUGH: MIDI MASTER, FLIPCOPY AND TAKELIGHT WITHIN WAVELYNE**
 * — TASK-361G.
 *
 * ▶ Owner, 2026-10-28: *"i think i will have a tutorial or something so that
 * flipcopy and midi master can be used within Wavelyne"*. Its form, chosen
 * 2026-10-29: **an in-app walkthrough** — steps inside Wavelyne that point at
 * the real controls, in eighteen languages. Opened from Help ▸ *Tutorial*
 * (`MenuBar`), drawn by `components/tutorial/Tutorial.tsx`.
 *
 * # ⛔ Every step points at a real control, and never at nothing
 *
 * A step is a list of **targets in order of preference**, each a control some
 * component of Wavelyne draws, found by its `data-testid` — never a copy of the
 * control. The first one on screen is ringed and its sentence says what to do
 * there; ⚠ the ones further down are what to do FIRST when the control the step
 * is about does not exist yet (no MIDI track, the explorer hidden, the browser
 * in a folder). ⛔ **And the last target of every step is a titlebar control**,
 * which is always drawn — so a step can lead to something, never to an empty
 * screen. `targets.test.tsx` holds both: every target is drawn by the component
 * named for it, and every list ends on the titlebar.
 *
 * ⚠ **What happens inside a plugin's own window is told, not pointed at.**
 * MIDI Master's Song tab, Flipcopy's glass and Takelight's search are the
 * plugins' own interfaces in windows Wavelyne does not draw; the step's target
 * is the Wavelyne control the producer goes back to — the rack's *Open*, the
 * arrangement a song is dropped on.
 *
 * # ⚠ Whether it is open is this window's; whether it was finished is the machine's
 *
 * The rule the floating prompter and the grade keep: a walkthrough that
 * reopened at launch would cover the screen of somebody who closed it. ⛔ Only
 * **Finish** writes `tutorialFinished`, and finishing never stops it opening
 * again.
 *
 * # ⛔⛔ It borrows the panels it points into — TASK-398B (2026-11-02)
 *
 * Since the first-run layout, the Explorer and the Editor start in windows of
 * their own, where a ring drawn in this window cannot reach their rows and
 * cards. So while the walkthrough is open it docks those two in ([`lend`]),
 * and when it closes — ✕, `Esc` or *Finish* — each goes back to its window,
 * shown or hidden as it was ([`giveBack`]). A panel already docked is left as it
 * is, and the Mixer and the Room, which it never points into, stay in theirs.
 *
 * ⛔⛔ **Lent for this session, never written** (M4's `/simplify`, 2026-11-02):
 * the lending is `usePanels.lent`, read where the layout's answers are
 * (`state/layout.ts`), and the preferences never hear of it — so a crash or a
 * quit half way through leaves the saved layout as it was, and a dock or a
 * pop-out the producer makes meanwhile stands when it closes.
 */

import { create } from 'zustand';

import { BUNDLED_CLAP_IDS } from './bundledPlugins';
import { hidePanelWindow, lendPanels, returnPanels, showPanelWindow, usePanels } from './panels';
import { usePreferences, type PoppableId } from './preferences';

/** The three, as the walkthrough names them. */
export type TutorialPlugin = 'midiMaster' | 'flipcopy' | 'takelight';

const [MIDI_MASTER_ID = '', FLIPCOPY_ID = '', TAKELIGHT_ID = ''] = BUNDLED_CLAP_IDS;

/**
 * ⛔ **Each plugin's CLAP id and its name.** The id finds its row and its *Add*
 * in the browser (`plugin-…`, `plugin-add-…`), straight from the list that marks
 * them stock; ⚠ the name finds its card in the rack, because a rack card carries
 * no plugin id (`bindings/DeviceCard.ts`) and its name is the plugin's own. The
 * names are product names: the same in every language, and never translated.
 */
export const TUTORIAL_PLUGINS: Readonly<
  Record<TutorialPlugin, { readonly uid: string; readonly name: string }>
> = {
  midiMaster: { uid: MIDI_MASTER_ID, name: 'MIDI Master' },
  flipcopy: { uid: FLIPCOPY_ID, name: 'Flipcopy' },
  takelight: { uid: TAKELIGHT_ID, name: 'Takelight' },
};

/** One control a step may point at, and what to do there. */
export interface TutorialTarget {
  /** The control's `data-testid` — or several, any of which will do. */
  readonly testId: string | readonly string[];
  /** ⚠ A prefix rather than a whole id: one control drawn per device. */
  readonly prefix?: true;
  /** Ring every match together — the three rows of the browser. */
  readonly all?: true;
  /**
   * Only while it is in this state: a key that can be pressed, one that cannot
   * (an *Add* with no track selected), or a tab that is not the open one.
   */
  readonly state?: 'enabled' | 'disabled' | 'unselected';
  /** Only on the rack card of this plugin. */
  readonly onCard?: TutorialPlugin;
  /**
   * ⛔ Only in a row the browser marks as Wavelyne's own (`data-bundled`),
   * never another plugin that claims the same id (review, 2026-10-30: C-9).
   */
  readonly bundled?: true;
  /** Only while one of these is drawn too. */
  readonly whileShown?: readonly string[];
  /** What to do there: a `tutorial.say.*` key, given the step's `{{name}}`. */
  readonly say: string;
  /** ⛔ The component that draws it — read by the gate in `targets.test.tsx`. */
  readonly drawnBy: string;
}

/** One step of the walkthrough. */
export interface TutorialStep {
  readonly id: string;
  /** Its heading — a `tutorial.<id>.title` key. */
  readonly title: string;
  /** What this step is about, whatever is on screen — `tutorial.<id>.about`. */
  readonly about: string;
  /** The plugins its sentences name, as `{{name}}`. */
  readonly names: readonly TutorialPlugin[];
  /** ⛔ In order of preference; the last one is always drawn. */
  readonly targets: readonly TutorialTarget[];
}

const BROWSER = 'src/components/explorer/Browser.tsx';
const LOCATION = 'src/components/explorer/LocationBar.tsx';
const PANELS = 'src/components/titlebar/PanelButtons.tsx';
const MENUS = 'src/components/menus/MenuBar.tsx';
const CARD = 'src/components/devices/DeviceCard.tsx';
const EDITOR = 'src/components/editors/Editor.tsx';
const HEADERS = 'src/components/arrangement/Arrangement.tsx';
const TIMELINE = 'src/components/arrangement/Timeline.tsx';
const NOTICE = 'src/components/arrangement/DropNotice.tsx';

/** The two lists a place's plugins are drawn in — one of them while in Plugins. */
const IN_PLUGINS = ['browser-plugins', 'plugins-none'];

/*
 * ⚠ **The three ways back to the plugin list, each written once** (M2's
 * `/simplify`, 2026-10-30) — every step that leads to a plugin names them, in
 * its own order among its other targets: Plugins from the categories, the
 * browser's ‹ from inside a folder, and the explorer's own titlebar button
 * when it is hidden.
 */
const OPEN_PLUGINS: TutorialTarget = {
  testId: 'browser-place-plugins',
  say: 'tutorial.say.openPlugins',
  drawnBy: BROWSER,
};
const BACK_TO_PLACES: TutorialTarget = {
  testId: 'explorer-back',
  state: 'enabled',
  say: 'tutorial.say.backToPlaces',
  drawnBy: LOCATION,
};
const SHOW_EXPLORER: TutorialTarget = {
  testId: 'panel-button-explorer',
  say: 'tutorial.say.showExplorer',
  drawnBy: PANELS,
};

/**
 * ⛔ **The plugin's own card on the rack**: its *Open*, where `opened` is said
 * — the work inside the plugin's window is told there — and, on a system that
 * cannot show a plugin's window (`opensToMore` — macOS and Linux, today), the
 * card itself, saying so rather than pointing past it.
 */
function onItsCard(plugin: TutorialPlugin, opened: string): readonly TutorialTarget[] {
  return [
    { testId: 'device-open-', prefix: true, onCard: plugin, say: opened, drawnBy: CARD },
    {
      testId: 'device-card-',
      prefix: true,
      onCard: plugin,
      say: 'tutorial.say.noWindow',
      drawnBy: CARD,
    },
  ];
}

/**
 * ⛔ **The way to a plugin's *Add*, from wherever the producer is.**
 *
 * Its key while a track is selected; the arrangement's track names while none
 * is; Plugins from the browser's categories; the Track menu when the selected
 * track is the wrong kind for it (the browser lists only what fits — owner,
 * 2026-09-04); the browser's ‹ from inside a folder; and the explorer's own
 * titlebar button when it is hidden.
 */
function toItsAdd(
  plugin: TutorialPlugin,
  kind: 'midi' | 'audio',
  noTrack: string,
): readonly TutorialTarget[] {
  const add = `plugin-add-${TUTORIAL_PLUGINS[plugin].uid}`;
  return [
    { testId: add, state: 'enabled', bundled: true, say: 'tutorial.say.add', drawnBy: BROWSER },
    { testId: 'arrangement-headers', whileShown: [add], say: noTrack, drawnBy: HEADERS },
    OPEN_PLUGINS,
    // ⚠ Only while the Track menu is open — the producer is following the line
    // below, so the ring goes to the item it names.
    {
      testId: `menu-track-add-${kind}`,
      say: kind === 'midi' ? 'tutorial.say.chooseMidi' : 'tutorial.say.chooseAudio',
      drawnBy: MENUS,
    },
    {
      testId: 'track-menu-button',
      whileShown: IN_PLUGINS,
      say: kind === 'midi' ? 'tutorial.say.midiTrack' : 'tutorial.say.audioTrack',
      drawnBy: MENUS,
    },
    BACK_TO_PLACES,
    SHOW_EXPLORER,
  ];
}

/**
 * ⛔ **The way to a plugin's window**: its card's *Open*, then *Add* if it is not
 * on the track yet. ⚠ `opened` is what the step says at *Open*, which is where
 * the work inside the plugin's window is told.
 */
function toItsWindow(
  plugin: TutorialPlugin,
  kind: 'midi' | 'audio',
  opened: string,
  noTrack: string,
): readonly TutorialTarget[] {
  return [...onItsCard(plugin, opened), ...toItsAdd(plugin, kind, noTrack)];
}

export const TUTORIAL_STEPS: readonly TutorialStep[] = [
  {
    id: 'find',
    title: 'tutorial.find.title',
    about: 'tutorial.find.about',
    names: ['midiMaster', 'flipcopy', 'takelight'],
    targets: [
      // ⛔ The three rows themselves, ringed together — the stock badge and
      // their one key, Add (TASK-361A).
      {
        testId: Object.values(TUTORIAL_PLUGINS).map(({ uid }) => `plugin-${uid}`),
        all: true,
        bundled: true,
        say: 'tutorial.say.theThree',
        drawnBy: BROWSER,
      },
      OPEN_PLUGINS,
      { testId: 'plugins-none', say: 'tutorial.say.noneFit', drawnBy: BROWSER },
      BACK_TO_PLACES,
      SHOW_EXPLORER,
    ],
  },
  {
    id: 'addMidiMaster',
    title: 'tutorial.addMidiMaster.title',
    about: 'tutorial.addMidiMaster.about',
    names: ['midiMaster'],
    targets: [
      // ⚠ Already done: its card is on the rack.
      {
        testId: 'device-card-',
        prefix: true,
        onCard: 'midiMaster',
        say: 'tutorial.say.onRack',
        drawnBy: CARD,
      },
      ...toItsAdd('midiMaster', 'midi', 'tutorial.say.selectTrack'),
    ],
  },
  {
    id: 'openMidiMaster',
    title: 'tutorial.openMidiMaster.title',
    about: 'tutorial.openMidiMaster.about',
    names: ['midiMaster'],
    targets: [
      ...onItsCard('midiMaster', 'tutorial.say.open'),
      // ⚠ The rack is a tab of the editor (`Editor.tsx`), and a card is drawn
      // only while it is the open one.
      {
        testId: 'editor-tab-rack',
        state: 'unselected',
        say: 'tutorial.say.rackTab',
        drawnBy: EDITOR,
      },
      { testId: 'editor-rack', say: 'tutorial.say.notOnTrack', drawnBy: EDITOR },
      { testId: 'panel-button-editor', say: 'tutorial.say.showEditor', drawnBy: PANELS },
    ],
  },
  {
    id: 'dragSong',
    title: 'tutorial.dragSong.title',
    about: 'tutorial.dragSong.about',
    names: ['midiMaster'],
    targets: [
      // ⛔ The arrangement, which is where the drop lands (`state/drop.ts`):
      // empty ground below the last track makes the song's tracks and sections.
      // ⚠ **Its own canvas is the step's end since TASK-398B.** The titlebar's
      // *Arrangement* button was the fallback while the rack could take the
      // centre's place; the rack docks above the timeline now, the button is
      // retired, and the timeline has no hide — see `targets.test.tsx`, gate 3.
      { testId: 'arrangement-canvas', say: 'tutorial.say.dropHere', drawnBy: TIMELINE },
    ],
  },
  {
    id: 'dropNotice',
    title: 'tutorial.dropNotice.title',
    about: 'tutorial.dropNotice.about',
    names: ['midiMaster'],
    targets: [
      { testId: 'drop-landed', say: 'tutorial.say.noticeHere', drawnBy: NOTICE },
      // ⚠ The step's end since TASK-398B, as `dragSong`'s.
      { testId: 'arrangement-canvas', say: 'tutorial.say.noticeAfter', drawnBy: TIMELINE },
    ],
  },
  {
    id: 'flipcopy',
    title: 'tutorial.flipcopy.title',
    about: 'tutorial.flipcopy.about',
    names: ['flipcopy'],
    targets: toItsWindow('flipcopy', 'audio', 'tutorial.say.flipOpen', 'tutorial.say.selectTrack'),
  },
  {
    id: 'takelight',
    title: 'tutorial.takelight.title',
    about: 'tutorial.takelight.about',
    names: ['takelight'],
    targets: toItsWindow('takelight', 'audio', 'tutorial.say.takeOpen', 'tutorial.say.selectVocal'),
  },
];

interface TutorialState {
  /** The walkthrough is up, in this window. */
  readonly open: boolean;
  /** Which step, an index into [`TUTORIAL_STEPS`]. */
  readonly step: number;
}

/** ⚠ The house shape — `create<T>(() => …)` with no `set`. See `state/seam.ts`. */
export const useTutorial = create<TutorialState>(() => ({ open: false, step: 0 }));

/** The panels whose controls the steps ring — and so must be in this window while it runs. */
const POINTS_INTO: readonly PoppableId[] = ['explorer', 'editor'];

/** The lent panels whose windows [`lend`] hid, to show again on the way back. */
let hid: readonly PoppableId[] = [];

/**
 * ⛔ Docks in, for this session, the panels the walkthrough points into that
 * live in windows — `usePanels.lent`, nothing written. Silent: no moves.
 */
function lend(): void {
  const { poppedOut } = usePreferences.getState();
  const { away } = usePanels.getState();
  const borrowed = POINTS_INTO.filter((id) => poppedOut[id]);
  if (borrowed.length === 0) return;
  hid = borrowed.filter((id) => away[id]);
  lendPanels(borrowed);
  for (const id of hid) void hidePanelWindow(id);
}

/**
 * ⛔ Ends the lending: each panel lives where the preferences say again. ⚠ A
 * window [`lend`] hid is shown again only if its panel is still lent and still
 * lives in one — a dock made meanwhile (`dockPanel`, from the panel's own
 * window) or a pop-out (`popOutPanel`) is the producer's, and stands.
 */
function giveBack(): void {
  const { lent } = usePanels.getState();
  const { poppedOut } = usePreferences.getState();
  const reshow = hid.filter((id) => lent[id] !== undefined && poppedOut[id]);
  hid = [];
  returnPanels();
  for (const id of reshow) void showPanelWindow(id);
}

/** Opens it at the first step — Help ▸ *Tutorial*. */
export function openTutorial(): void {
  // ⚠ Lent once: opened again while open, it starts over and borrows nothing more.
  if (!useTutorial.getState().open) lend();
  useTutorial.setState({ open: true, step: 0 });
}

/** Closes it, unfinished — its ✕ and `Esc`. */
export function closeTutorial(): void {
  useTutorial.setState({ open: false });
  giveBack();
}

/**
 * ⛔ **Closes it and remembers it was finished** — *Finish*, on the last step.
 * The one writer of `tutorialFinished`.
 */
export function finishTutorial(): void {
  useTutorial.setState({ open: false });
  usePreferences.getState().update({ tutorialFinished: true });
  giveBack();
}

/** The next step, or *Finish* on the last one. */
export function nextStep(): void {
  const { step } = useTutorial.getState();
  if (step >= TUTORIAL_STEPS.length - 1) {
    finishTutorial();
    return;
  }
  useTutorial.setState({ step: step + 1 });
}

/** The step before, and nowhere before the first. */
export function previousStep(): void {
  useTutorial.setState({ step: Math.max(0, useTutorial.getState().step - 1) });
}

/** ⚠ For the tests, which share one module between cases. */
export function resetTutorialForTest(): void {
  useTutorial.setState({ open: false, step: 0 });
  hid = [];
}
