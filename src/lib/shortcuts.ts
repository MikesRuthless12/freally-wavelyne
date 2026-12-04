/**
 * The keyboard shortcut registry — **one table, and it is the only one.**
 *
 * ⛔ Two places that both know a shortcut is how a shortcut starts lying: the
 * handler fires on `Ctrl+3`, the Settings list says `Ctrl+4`, and neither is
 * wrong about itself. So the handlers, the tooltips and Settings → Shortcuts
 * all read `SHORTCUTS`, and nothing else names a chord anywhere.
 *
 * ⚠ **`Mod`, not `Ctrl`.** Every chord is written with the abstract modifier
 * and resolved per platform on the way to both the matcher and the label:
 * `⌘` on macOS, `Ctrl` everywhere else. Writing `Ctrl` in the table and
 * special-casing macOS at the point of use is how half the shortcuts get
 * ported and half do not.
 */

import { panelIsShown } from '../state/layout';
import { PANEL_IDS, usePreferences, type PanelId } from '../state/preferences';

/**
 * Is this an Apple keyboard?
 *
 * ⚠ Sniffed once, from the platform rather than the user agent, and tolerant of
 * being asked outside a browser (the unit tests import this module in jsdom,
 * where `navigator` exists, and in node, where it may not).
 */
export const IS_APPLE: boolean =
  typeof navigator !== 'undefined' && /mac|iphone|ipad/i.test(navigator.platform ?? '');

/** Everything in Wavelyne that a key can do. ⚠ Phase 1's share; it grows per phase. */
export type ShortcutId =
  | 'panel.explorer'
  | 'panel.patterns'
  | 'panel.editor'
  | 'panel.mixer'
  | 'panel.room'
  // ⛔ The stage's region (TASK-372): `Mod+6`, derived from `PANEL_IDS` below.
  | 'panel.stage'
  // ⛔ The Sheets panel (TASK-390, 2026-11-02): `Mod+7`, derived the same way.
  | 'panel.sheets'
  // ⛔ The Lessons panel (TASK-401, 2026-11-04): `Mod+8`, derived the same way.
  | 'panel.lessons'
  // ⛔ The Final check window (Phase M6, 2026-11-04): `Mod+9`, derived the same way.
  | 'panel.finalcheck'
  | 'app.settings'
  | 'project.new'
  | 'project.open'
  | 'project.save'
  | 'project.saveAs'
  | 'project.undo'
  | 'project.redo'
  | 'project.sessionCard'
  | 'arrangement.home'
  | 'arrangement.end'
  // ⛔ The editor gesture set — TASK-054, FR-021. One set across the
  // arrangement, the piano roll, the drum grid and the automation lane.
  | 'arrangement.blade'
  | 'arrangement.pointer'
  // ⛔ FL Studio's playlist letters, by function (TASK-437S, the owner, 2026-11-04).
  | 'arrangement.draw'
  | 'arrangement.paint'
  | 'arrangement.erase'
  | 'arrangement.mute'
  | 'arrangement.slip'
  | 'arrangement.audition'
  | 'arrangement.copy'
  | 'arrangement.paste'
  | 'arrangement.markerPrevious'
  | 'arrangement.markerNext'
  | 'editor.quantize'
  | 'editor.humanize'
  | 'editor.legato'
  | 'editor.reverseNotes'
  | 'editor.toScale'
  | 'editor.selectAll'
  | 'editor.clearSelection'
  | 'editor.delete'
  | 'editor.duplicateAfter'
  | 'editor.duplicateInPlace'
  | 'editor.nudgeLeft'
  | 'editor.nudgeRight'
  | 'editor.moveUp'
  | 'editor.moveDown'
  | 'editor.octaveUp'
  | 'editor.octaveDown'
  // ⛔ **Draw mode, the way Ableton has it** — owner instruction, 2026-08-29.
  | 'editor.pencil'
  // ⛔ TASK-437T: the roll's clipboard, scoped to the roll.
  | 'editor.copy'
  | 'editor.cut'
  | 'editor.paste'
  | 'editor.fold'
  | 'editor.ghosts'
  | 'editor.velocityLane'
  | 'editor.chanceLane'
  | 'editor.deviationLane'
  // ⛔⛔ **THE TRANSPORT'S OWN KEY, AND IT ARRIVES AT EXP-04.**
  //
  // ▶ `build-explorer-prompts.md` § 7: *"`Space` belongs to the transport, not
  // to a row."* ⚠ It joins the table here rather than at TASK-030 for the
  // reason every other entry does — an entry with no handler behind it is a
  // shortcut the Settings list promises and nothing delivers — and the handler
  // in `useShortcuts` lands in the same commit.
  | 'transport.playPause'
  // ⛔ Wavelyne Retro Record's save — TASK-483: `Mod+Shift+R`.
  | 'transport.retroSave'
  // ⛔ The stage's cameras (TASK-377): `V` and `Shift+V`, Handscore's — while the stage has the
  // focus (`scope`), where the arrangement's pointer and the roll's velocity lane have nothing to
  // act on.
  | 'stage.viewNext'
  | 'stage.viewBack'
  // ⛔ The device rack's grouping, Ableton's (the owner, 2026-11-17: *"i need to group the same
  // way as Ableton"*): `Mod+G` groups the selected cards, `Mod+Shift+G` takes the selected card's
  // group apart — while the rack has the focus (`scope`).
  | 'rack.group'
  | 'rack.ungroup'
  // ⛔ And the same two wherever the focus is, while the stage shows (the owner, 2026-10-31):
  // `whileShown`.
  | 'stage.viewNextShown'
  | 'stage.viewBackShown'
  // ⛔ The Sheets panel's reader (TASK-394): 1–9 open the tray's first nine sheets while the panel
  // shows (`whileShown`), the full score first; Esc goes back — in the panel (`scope`).
  | 'sheets.open1'
  | 'sheets.open2'
  | 'sheets.open3'
  | 'sheets.open4'
  | 'sheets.open5'
  | 'sheets.open6'
  | 'sheets.open7'
  | 'sheets.open8'
  | 'sheets.open9'
  | 'sheets.back';

/**
 * How Settings → Shortcuts groups the table.
 *
 * ⚠ `transport`'s bindings arrive with the surface they drive — ⛔ an entry
 * in this table with no handler behind it is a shortcut the Settings list
 * promises and nothing delivers, which is the same defect as a control nobody
 * reads. `editor` joined at TASK-054, when the gesture layer behind it started
 * existing.
 */
export type ShortcutGroup =
  | 'panels'
  | 'application'
  | 'project'
  | 'transport'
  | 'arrangement'
  | 'editor'
  | 'stage'
  | 'sheets'
  | 'rack';

/**
 * ⛔⛔ **A PANEL WHOSE OWN KEYS ANSWER ONLY WHILE IT HAS THE FOCUS** — TASK-377.
 *
 * ▶ The stage's cameras are Handscore's `V` and `Shift+V`, and Wavelyne spent both long ago: the
 * arrangement's pointer (TASK-061) and the roll's velocity lane. Neither has anything to act on in
 * the stage, and the stage's view has nothing to do in the arrangement. So a panel may have keys of
 * its own, **in this one table** (never a listener of its own, which would be the second place that
 * knows a chord), that answer only where the focus is inside it — the element marked
 * `data-shortcut-scope="<scope>"` (`StagePanel.tsx`). Everywhere else the window's answer stands.
 */
export type ShortcutScope = (typeof SCOPES)[number];

/**
 * Every panel scope, as `data-shortcut-scope` names it.
 *
 * ⛔ TASK-437S: `arrangement` (`Arrangement.tsx`) — FL Studio's tool letters answer only there,
 * so the roll's pencil keeps `P` everywhere else and the computer keyboard keeps `S`, `D`,
 * `T` and `C` as notes; and `roll`, the editor's region (by its test id, the selector the
 * dispatcher already asks), for the roll's own keys.
 */
const SCOPES = ['stage', 'sheets', 'roll', 'arrangement', 'rack'] as const;

/** ⚠ The editor's region, the roll's scope — the selector `useShortcuts` already asks. */
export const ROLL_REGION = '[data-testid="region-editor"]';

/**
 * ⛔ **The groups that act on an editing surface** — the arrangement's tools, the editor's
 * gestures: a panel's own key may share their chord (`mayShare`), because inside that panel there
 * is no arrangement or roll for them to act on. ⚠ Never the window-wide groups — the panels, the
 * application, the project, the transport — whose keys answer wherever the focus is: `Space` plays
 * in the stage too.
 */
const SURFACE_GROUPS: readonly ShortcutGroup[] = ['arrangement', 'editor'];

/** ⚠ The surfaces a scope's keys may share with, where not [[SURFACE_GROUPS]]. */
const SURFACES_OF: Partial<Record<ShortcutScope, readonly ShortcutGroup[]>> = {
  roll: ['arrangement'],
  arrangement: ['editor'],
};

/** One action and the keys that reach it. */
export interface Shortcut {
  readonly id: ShortcutId;
  /** Written with `Mod` for the platform's primary modifier. */
  readonly chord: string;
  readonly group: ShortcutGroup;
  /**
   * ⛔ **A second key that means the same thing because a KEYBOARD says so.**
   *
   * A MacBook has no `Delete` key: the one labelled `delete` sends
   * `Backspace`. Binding `Delete` alone would leave every Apple laptop unable
   * to delete anything, which is not a preference and cannot be fixed by
   * rebinding — the key does not exist to bind.
   *
   * ⚠ **Matched, but never shown and never rebindable.** Settings lists the
   * primary chord; this is the physical fallback underneath it, and letting a
   * producer rebind it would create the second place that knows a chord which
   * this whole file exists to prevent.
   */
  readonly also?: string;
  /**
   * ⛔ Answers only while the focus is inside this panel ([[ShortcutScope]], TASK-377) — and
   * there, before a window-wide surface action on the same chord.
   */
  readonly scope?: ShortcutScope;
  /**
   * ⛔ **Answers only while this panel shows, in the window that draws it** — wherever the focus
   * is. The stage's views from anywhere (owner, 2026-10-31) and the reader's 1–9 (TASK-394).
   * ⚠ Checked once, beside `scope`, in [[actionFor]] (M4's `/simplify`: each was a branch of its
   * own in the dispatcher, and the two gated differently). While the panel is hidden the key is
   * nobody's: nothing claims it, so nothing prevents it.
   */
  readonly whileShown?: PanelId;
}

/**
 * ⛔ **The roll's view toggles**, as one list.
 *
 * ⚠ **Here rather than inline in the dispatcher**, so `toggleRollView`'s
 * exhaustive `switch` is typed against exactly these — a sixth added to this
 * array and forgotten there is a **compile error** rather than a chord that
 * silently does nothing.
 */
export const ROLL_TOGGLES = [
  'editor.fold',
  'editor.ghosts',
  'editor.velocityLane',
  'editor.chanceLane',
  'editor.deviationLane',
] as const satisfies readonly ShortcutId[];

/** One of the roll's view toggles. */
export type RollToggle = (typeof ROLL_TOGGLES)[number];

/**
 * ⛔ **The reader's nine keys, in order** (TASK-394): the `n`-th opens the tray's `n`-th sheet,
 * the full score first. ⚠ A list, so the dispatcher reads a key's number rather than its name.
 */
export const SHEET_KEYS = [
  'sheets.open1',
  'sheets.open2',
  'sheets.open3',
  'sheets.open4',
  'sheets.open5',
  'sheets.open6',
  'sheets.open7',
  'sheets.open8',
  'sheets.open9',
] as const satisfies readonly ShortcutId[];

export const SHORTCUTS: readonly Shortcut[] = [
  // ⛔ **`Mod+1…9` is derived from the region order, not transcribed from it.**
  // The digit a user presses is the region's index in `PANEL_IDS`, which is also
  // the order `PANELS` draws the titlebar row in — so the row they see and the
  // numbers they press cannot come apart. Written out by hand, reordering the
  // regions left both files individually correct and the product wrong, with
  // nothing to fail.
  ...PANEL_IDS.map((id, index): Shortcut => ({
    id: `panel.${id}`,
    chord: `Mod+${index + 1}`,
    group: 'panels',
  })),
  // ⚠ `Mod+,` is the one shortcut every desktop application on every platform
  // already agrees on. It joins the table here rather than at TASK-017 because
  // that is when the modal it opens started existing — an entry with no handler
  // behind it is a shortcut the Settings list promises and nothing delivers.
  { id: 'app.settings', chord: 'Mod+,', group: 'application' },

  // ⛔ **The six every DAW and every editor already agrees on.** They join the
  // table at TASK-041, when the File menu behind them started existing — an
  // entry here with no handler is a shortcut the Settings list promises and
  // nothing delivers.
  //
  // ⚠ `Mod+Shift+Z` for redo rather than `Mod+Y`. Both are in use in the wild;
  // `Mod+Shift+Z` is what macOS, Ableton and Bitwig use and it is the one a
  // producer's fingers already know. `Mod+Y` is rebindable like everything
  // else, which is the answer for anyone who wants it.
  { id: 'project.new', chord: 'Mod+N', group: 'project' },
  { id: 'project.open', chord: 'Mod+O', group: 'project' },
  { id: 'project.save', chord: 'Mod+S', group: 'project' },
  { id: 'project.saveAs', chord: 'Mod+Shift+S', group: 'project' },
  { id: 'project.undo', chord: 'Mod+Z', group: 'project' },
  { id: 'project.redo', chord: 'Mod+Shift+Z', group: 'project' },
  // ⛔ § F-31 names this chord: "Ctrl/Cmd+Shift+C, or File → Session card".
  { id: 'project.sessionCard', chord: 'Mod+Shift+C', group: 'project' },

  // ⛔ **Home and End, and they are in THIS table** — owner's requirement at
  // Phase Gate 4. A local listener on the arrangement would be a second place
  // that knows a chord, which is the exact thing this file exists to prevent:
  // Settings ▸ Shortcuts would then list two of the twelve bindings it does
  // not actually control.
  //
  // ⚠ **Bare keys, with no modifier, and that is deliberate.** Every DAW
  // binds them this way, and the two places they would otherwise clash — a text
  // field, and a control that uses them for its own minimum and maximum — are
  // both already handled: `isTyping` guards the first and `defaultPrevented`
  // guards the second. See `lib/useShortcuts.ts`.
  // ⛔ **The blade, and the way back** — TASK-061, FR-020. § F-09 gives it
  // `B`; `V` is what every DAW gives the pointer, and ⚠ § F-09 also says the
  // tool must never be left selected after a momentary use, so there has to be
  // a key that takes it off.
  // ⛔⛔ **AND FL STUDIO'S LETTERS, BY FUNCTION** — TASK-437S (the owner, 2026-11-04): P draw,
  // B paint, D erase, T mute, S slip, C slice, V select. ⚠ So the blade MOVED from `B` to `C`
  // (`B` is the paint's). ⛔ **Scoped to the arrangement** — they answer while the focus is in it
  // (the canvas takes it on a press): `P` is the roll's pencil everywhere else, and the computer
  // keyboard's `S`, `D`, `T` and `C` stay notes (CRA7: a letter that is a shortcut is the
  // shortcut's). `Ctrl`+`C`/`V` copy and paste at the playhead; `Alt`+`←`/`→` the
  // markers (FL's own marker keys are on the number pad, which a laptop has not got).
  { id: 'arrangement.blade', chord: 'C', group: 'arrangement', scope: 'arrangement' },
  { id: 'arrangement.pointer', chord: 'V', group: 'arrangement', scope: 'arrangement' },
  { id: 'arrangement.draw', chord: 'P', group: 'arrangement', scope: 'arrangement' },
  { id: 'arrangement.paint', chord: 'B', group: 'arrangement', scope: 'arrangement' },
  { id: 'arrangement.erase', chord: 'D', group: 'arrangement', scope: 'arrangement' },
  { id: 'arrangement.mute', chord: 'T', group: 'arrangement', scope: 'arrangement' },
  { id: 'arrangement.slip', chord: 'S', group: 'arrangement', scope: 'arrangement' },
  // ⚠ `Y`, FL's playback tool's: a pressed clip heard alone.
  { id: 'arrangement.audition', chord: 'Y', group: 'arrangement', scope: 'arrangement' },
  { id: 'arrangement.copy', chord: 'Mod+C', group: 'arrangement', scope: 'arrangement' },
  { id: 'arrangement.paste', chord: 'Mod+V', group: 'arrangement', scope: 'arrangement' },
  { id: 'arrangement.markerPrevious', chord: 'Alt+ArrowLeft', group: 'arrangement' },
  { id: 'arrangement.markerNext', chord: 'Alt+ArrowRight', group: 'arrangement' },
  { id: 'arrangement.home', chord: 'Home', group: 'arrangement' },
  { id: 'arrangement.end', chord: 'End', group: 'arrangement' },

  // ⛔ **The editor gesture set — TASK-054, FR-021.** One set across the
  // arrangement, the piano roll, the drum grid and the automation lane, and the
  // roadmap is explicit that a second implementation of any of them is a defect.
  // They are in THIS table for the reason Home and End are: a local listener on
  // an editor would be a second place that knows a chord.
  //
  // ⚠ **Bare keys again, guarded the same way.** `isTyping` keeps them out of
  // a text field and `defaultPrevented` keeps them off a fader — a slider binds
  // the arrows to its own step and calls `preventDefault`, and this listener is
  // on the window so it runs afterwards.
  //
  // ⚠ **`Shift+Arrow` joined at TASK-055**, when the piano roll gave it
  // something to mean. It was deliberately absent before that: an entry with no
  // handler behind it is a shortcut the Settings list promises and nothing
  // delivers. ⚠ The arrangement leaves it alone — a track is not an octave —
  // so it does nothing there, which is honest rather than surprising.
  // ⛔ **The five transforms a producer reaches for by muscle memory** —
  // TASK-056. ⚠ The other two (invert, stretch) take an argument nobody can
  // supply from a key, so they live in the toolbar only. A shortcut that
  // guessed the argument would be a shortcut that did the wrong thing quickly.
  { id: 'editor.quantize', chord: 'Mod+U', group: 'editor' },
  { id: 'editor.humanize', chord: 'Mod+Shift+U', group: 'editor' },
  { id: 'editor.legato', chord: 'Mod+L', group: 'editor' },
  { id: 'editor.reverseNotes', chord: 'Mod+R', group: 'editor' },
  { id: 'editor.toScale', chord: 'Mod+K', group: 'editor' },
  { id: 'editor.selectAll', chord: 'Mod+A', group: 'editor' },
  { id: 'editor.clearSelection', chord: 'Escape', group: 'editor' },
  { id: 'editor.delete', chord: 'Delete', group: 'editor', also: 'Backspace' },
  // ⚠ `Shift+D` duplicates AFTER, `Mod+D` duplicates IN PLACE. FR-021 names
  // both, and they are different gestures: one extends a phrase, the other
  // stacks a layer on it.
  { id: 'editor.duplicateAfter', chord: 'Shift+D', group: 'editor' },
  { id: 'editor.duplicateInPlace', chord: 'Mod+D', group: 'editor' },
  { id: 'editor.nudgeLeft', chord: 'ArrowLeft', group: 'editor' },
  { id: 'editor.nudgeRight', chord: 'ArrowRight', group: 'editor' },
  { id: 'editor.moveUp', chord: 'ArrowUp', group: 'editor' },
  { id: 'editor.moveDown', chord: 'ArrowDown', group: 'editor' },
  { id: 'editor.octaveUp', chord: 'Shift+ArrowUp', group: 'editor' },
  { id: 'editor.octaveDown', chord: 'Shift+ArrowDown', group: 'editor' },
  // ⛔ **`P`, and NOT `B`.** Ableton toggles draw mode with `B`, and this
  // product already spends `B` on the arrangement's blade — which is a tool a
  // producer reaches for far more often and has been bound since TASK-061.
  // ⚠ Rebinding it is one line in Settings → Shortcuts for anybody whose hands
  // expect Ableton's; silently moving the blade would not be.
  // ⛔ TASK-437S: `P` is the arrangement's draw tool too (FL's letter) — while the focus is in
  // the arrangement (its scope); everywhere else it is still the pencil.
  { id: 'editor.pencil', chord: 'P', group: 'editor' },
  // ⛔⛔ **THE ROLL'S CLIPBOARD** — TASK-437T (FL Studio's piano roll's Ctrl+C / Ctrl+X / Ctrl+V).
  // ⛔ **Scoped to the roll** (its region, TASK-437S's `roll` scope): with the focus in the
  // arrangement, `Ctrl`+`C` / `V` are its clips' (`arrangement.copy` / `paste`, scoped there);
  // two scopes never overlap, so neither shadows the other.
  { id: 'editor.copy', chord: 'Mod+C', group: 'editor', scope: 'roll' },
  { id: 'editor.cut', chord: 'Mod+X', group: 'editor', scope: 'roll' },
  { id: 'editor.paste', chord: 'Mod+V', group: 'editor', scope: 'roll' },

  // ⛔⛔ **THE FIVE ROLL TOGGLES, BOUND 2026-09-16.** ▶ Owner: *"have you updated
  // my keyboard shortcuts for my app and for my docs site lately"*. They had
  // not been: scale folding and the velocity lane have had toolbar buttons
  // since Phase 5 with no chord, and B5-1's ghosts and B5-2/B5-3's two lanes
  // arrived the same day with the same gap.
  //
  // ⚠ **All five are view toggles, so all five are bare keys** — the modifier
  // space is spent on the things that CHANGE the music, which is the
  // distinction a producer's hands already make.
  //
  // ⚠ `F` folds, `G` ghosts. The three lanes share `Shift` and their own
  // initial: velocity, chance, and range (B5-3's velocity range). ⛔ `Shift+R`
  // rather than `Shift+D` for deviation, because `Shift+D` has duplicated a
  // note since TASK-054 and moving it would be silently changing a gesture
  // somebody's hands already know.
  { id: 'editor.fold', chord: 'F', group: 'editor' },
  { id: 'editor.ghosts', chord: 'G', group: 'editor' },
  { id: 'editor.velocityLane', chord: 'Shift+V', group: 'editor' },
  { id: 'editor.chanceLane', chord: 'Shift+C', group: 'editor' },
  { id: 'editor.deviationLane', chord: 'Shift+R', group: 'editor' },

  // ⛔⛔ **`Space` IS PLAY/PAUSE, AND EVERY DAW AGREES.**
  //
  // ⚠ **In THIS table rather than as a listener on the transport bar**, for the
  // reason Home and End are: a local listener would be a second place that
  // knows a chord, and Settings ▸ Shortcuts would then list a binding it does
  // not actually control.
  //
  // ⛔ **Written `Space`, matched against `event.key === ' '`.** A chord stored
  // as a literal space renders as an EMPTY ROW in the shortcut list — one a
  // producer cannot read, cannot search for and would rebind by accident. The
  // reconciliation happens once, in `matchesChord`, rather than in every
  // reader. ⚠ Same class of defect as the `Mod++` chord that was storable,
  // displayable and dead.
  { id: 'transport.playPause', chord: 'Space', group: 'transport' },
  // ⛔⛔ **WAVELYNE RETRO RECORD'S SAVE** — TASK-483: the last minutes of the input, saved after the
  // fact. ⚠ `Mod+Shift+R`, chosen against TASK-437S's FL letters (`P` `B` `D` `T` `S` `C`, the
  // arrangement's alone): R for record, and the two modifiers keep it off every letter a computer
  // keyboard plays as a note. `Mod+R` is the roll's reverse and `Shift+R` its deviation lane, so it
  // takes neither. ⛔ The opt-in global hotkey registers THIS chord with the system — one binding,
  // remapped here, never a second one somewhere else.
  { id: 'transport.retroSave', chord: 'Mod+Shift+R', group: 'transport' },

  // ⛔⛔ **THE STAGE'S CAMERAS — TASK-377, Handscore's own keys.** `V` steps on through what
  // stands' shots — Front, Top, Side, then its hand shots — and `Shift+V` back (a 1.4 s glide, a
  // cut under reduced motion: `stage/views.ts`). ⚠ **Scoped to the stage**: the same chords are
  // the pointer and the velocity lane everywhere else, and a text field or a select in the stage
  // keeps its letters (`isTyping`).
  { id: 'rack.group', chord: 'Mod+G', group: 'rack', scope: 'rack' },
  { id: 'rack.ungroup', chord: 'Mod+Shift+G', group: 'rack', scope: 'rack' },
  { id: 'stage.viewNext', chord: 'V', group: 'stage', scope: 'stage' },
  { id: 'stage.viewBack', chord: 'Shift+V', group: 'stage', scope: 'stage' },
  // ⛔⛔ **AND WHEREVER THE FOCUS IS, WHILE THE STAGE SHOWS** — the owner, 2026-10-31: *"i also
  // need shortcut keys to change views of the instruments from front, to top, to side, etc.
  // while the stage is showing"*. ▶ `V` is the arrangement's pointer outside the stage, so these
  // take `Alt`: free everywhere, and answered only while the stage panel shows (`useShortcuts`).
  { id: 'stage.viewNextShown', chord: 'Alt+V', group: 'stage', whileShown: 'stage' },
  { id: 'stage.viewBackShown', chord: 'Alt+Shift+V', group: 'stage', whileShown: 'stage' },

  // ⛔⛔ **THE SHEETS' READER — TASK-394** (owner, 2026-11-02: *1–9, the first nine sheets in the
  // tray's order, the full score first, only while the Sheets panel shows*; Handscore had 1–4).
  // ⚠ Bare digits, free everywhere else, answered only while the panel shows (`whileShown`);
  // a text field keeps them (`isTyping`). Esc goes back — in the panel, where there is no
  // selection for the editor's Esc to clear (`scope`).
  ...SHEET_KEYS.map((id, index): Shortcut => ({
    id,
    chord: String(index + 1),
    group: 'sheets',
    whileShown: 'sheets',
  })),
  { id: 'sheets.back', chord: 'Escape', group: 'sheets', scope: 'sheets' },
];

/**
 * ⛔ **Whether two actions may share a chord** (TASK-377): only a panel's own key and an editing
 * surface's — the one answers inside the panel, the other everywhere else, and neither has anything
 * to act on where the other answers. Every other pair on one chord is a conflict: two of the
 * window's (`actionFor` answers the first), two of one panel's, or a panel's and a window-wide one
 * (which must answer in the panel too).
 */
export function mayShare(a: Shortcut, b: Shortcut): boolean {
  // ⛔ Two scopes never overlap (TASK-437S): the roll's `Ctrl`+`C` and the arrangement's.
  if (a.scope !== undefined && b.scope !== undefined) return a.scope !== b.scope;
  const [scoped, other] = a.scope !== undefined ? [a, b] : [b, a];
  if (scoped.scope === undefined) return false;
  // ⛔ The roll's keys share only the arrangement's (the editor's act on the roll itself), and
  // the arrangement's only the editor's (the arrangement's own act on the arrangement).
  const surfaces = SURFACES_OF[scoped.scope] ?? SURFACE_GROUPS;
  return surfaces.includes(other.group);
}

/** The panel scope `target` is inside, if any. */
function scopeOf(target: EventTarget | null): ShortcutScope | undefined {
  if (!(target instanceof Element)) return undefined;
  const named = target.closest('[data-shortcut-scope]')?.getAttribute('data-shortcut-scope');
  const scope = SCOPES.find((each) => each === named);
  if (scope !== undefined) return scope;
  return target.closest(ROLL_REGION) !== null ? 'roll' : undefined;
}

/** The chord this action ships with, before any remapping. */
export function defaultChordFor(id: ShortcutId): string {
  const shortcut = SHORTCUTS.find((entry) => entry.id === id);
  if (shortcut === undefined) throw new Error(`no shortcut is registered for ${id}`);
  return shortcut.chord;
}

/**
 * The chord bound to an action **right now**, honouring this machine's
 * remapping.
 *
 * ⛔ Every reader goes through here — the dispatcher, the tooltips and the
 * Settings list. Two places that both know a shortcut is how a shortcut starts
 * lying: the handler fires on one chord, the list shows another, and neither is
 * wrong about itself.
 */
export function chordFor(id: ShortcutId): string {
  return usePreferences.getState().shortcuts[id] ?? defaultChordFor(id);
}

/** Every action's current chord. */
export function useChords(): Readonly<Record<ShortcutId, string>> {
  const overrides = usePreferences((state) => state.shortcuts);
  return Object.fromEntries(
    SHORTCUTS.map((shortcut) => [shortcut.id, overrides[shortcut.id] ?? shortcut.chord]),
  ) as Record<ShortcutId, string>;
}

/**
 * Which other action already owns this chord, if any.
 *
 * ⛔ **Conflicts are refused, not resolved.** `actionFor` returns the *first*
 * match, so two actions on one chord silently makes the second unreachable —
 * and the user meets that as "this key does the wrong thing", with nothing
 * anywhere saying why.
 */
export function conflictFor(
  chord: string,
  exclude: ShortcutId,
  // ⚠ Settings' draft, while chords are remapped and not yet applied (2026-11-17).
  overrides: Readonly<Partial<Record<ShortcutId, string>>> = usePreferences.getState().shortcuts,
): ShortcutId | undefined {
  // ⛔ **Compared in one spelling** — CRB8. A binding stored as `'Mod+ '` by a
  // build older than [[normaliseChord]] and a chord captured as `'Mod+Space'`
  // are the same keystroke, and a string comparison called them no conflict.
  const wanted = normaliseChord(chord);
  const mine = SHORTCUTS.find((shortcut) => shortcut.id === exclude);
  return SHORTCUTS.find(
    (shortcut) =>
      shortcut.id !== exclude &&
      normaliseChord(overrides[shortcut.id] ?? shortcut.chord) === wanted &&
      // ⛔ TASK-377: a panel's own key and an editing surface's answer in different places.
      !(mine !== undefined && mayShare(mine, shortcut)),
  )?.id;
}

/**
 * ⛔⛔ **ONE SPELLING PER KEYSTROKE: THE SPACE BAR IS `Space`, NEVER `' '`** —
 * CRB8.
 *
 * ▶ The table writes play/pause as `Space`, and [[chordFromEvent]] turned the
 * same key into a literal `' '`. So Settings ▸ Shortcuts could bind the space
 * bar to anything: [[conflictFor]] compared `' '` with `'Space'`, saw two
 * different strings and let it through — and the new owner stole play/pause,
 * because [[actionFor]] answers with the first match and [[matchesChord]]
 * matched both.
 *
 * ⚠ Everything else passes through unchanged, so this is safe to call on any
 * chord, stored or captured.
 */
export function normaliseChord(chord: string): string {
  const { mod, alt, shift, key } = parseChord(chord);
  if (key !== ' ') return chord;
  const parts: string[] = [];
  if (mod) parts.push('Mod');
  if (alt) parts.push('Alt');
  if (shift) parts.push('Shift');
  parts.push('Space');
  return parts.join('+');
}

/** Remaps an action. Returns the conflicting action, and changes nothing, if there is one. */
export function setChord(id: ShortcutId, chord: string): ShortcutId | undefined {
  const conflict = conflictFor(chord, id);
  if (conflict !== undefined) return conflict;
  const { shortcuts, update } = usePreferences.getState();
  update({ shortcuts: { ...shortcuts, [id]: chord } });
  return undefined;
}

/** Puts an action back to the chord it ships with. */
export function resetChord(id: ShortcutId): void {
  const { shortcuts, update } = usePreferences.getState();
  const next = { ...shortcuts };
  delete next[id];
  update({ shortcuts: next });
}

/**
 * The chord a key event represents, in this table's notation — or `undefined`
 * for a keystroke that cannot be one.
 *
 * ⛔ A bare modifier is not a chord. Capturing `Shift` on its own would bind an
 * action to a key the user presses on the way to every other chord.
 */
export function chordFromEvent(event: KeyboardEvent | React.KeyboardEvent): string | undefined {
  const key = event.key;
  if (key === 'Control' || key === 'Meta' || key === 'Shift' || key === 'Alt') return undefined;

  const parts: string[] = [];
  if (IS_APPLE ? event.metaKey : event.ctrlKey) parts.push('Mod');
  if (event.altKey) parts.push('Alt');
  if (event.shiftKey) parts.push('Shift');

  // ⚠ A digit is named by its physical key, for the same AZERTY reason
  // `matchesChord` matches by `code`: on a French layout the unshifted "1"
  // produces "&", and binding "&" would make the chord unpressable.
  const digit = /^Digit([0-9])$/.exec(event.code);
  // ⛔ **The space bar is captured as the word the table uses** — CRB8, see
  // [[normaliseChord]]. A literal `' '` passed the conflict check against
  // play/pause's `Space` and stole it.
  const space = key === ' ' || event.code === 'Space';
  parts.push(digit?.[1] ?? (space ? 'Space' : key.length === 1 ? key.toUpperCase() : key));
  return parts.join('+');
}

/**
 * A chord split into its modifiers and its key.
 *
 * ⛔ **Read from the front, not by splitting on `+`.** The separator and a
 * bindable key are the same character: `Mod++` is `Ctrl` and the plus key, and
 * `'Mod++'.split('+')` is `['Mod', '', '']` — so the key came out empty and the
 * chord could never match anything. It was storable, displayable, and dead.
 */
export function parseChord(chord: string): {
  mod: boolean;
  alt: boolean;
  shift: boolean;
  key: string;
} {
  const wants = { mod: false, alt: false, shift: false, key: chord };
  const prefixes = [
    ['Mod+', 'mod'],
    ['Alt+', 'alt'],
    ['Shift+', 'shift'],
  ] as const;

  let matched = true;
  while (matched) {
    matched = false;
    for (const [prefix, flag] of prefixes) {
      // ⚠ `length > prefix.length` so a chord that is nothing but modifiers
      // cannot be eaten down to an empty key, which is the state this whole
      // function exists to prevent.
      if (!wants[flag] && wants.key.startsWith(prefix) && wants.key.length > prefix.length) {
        wants[flag] = true;
        wants.key = wants.key.slice(prefix.length);
        matched = true;
      }
    }
  }
  return wants;
}

/** How a chord is written for this platform's user. */
export function formatChord(chord: string): string {
  // ⚠ The same parser as `matchesChord`, so what the list shows and what the
  // handler answers to cannot disagree — including for a chord on `+` itself.
  const { mod, alt, shift, key } = parseChord(chord);
  const parts: string[] = [];
  if (mod) parts.push(IS_APPLE ? '⌘' : 'Ctrl');
  if (alt) parts.push(IS_APPLE ? '⌥' : 'Alt');
  if (shift) parts.push(IS_APPLE ? '⇧' : 'Shift');
  parts.push(key);
  return parts.join(IS_APPLE ? '' : '+');
}

/**
 * Does this key event mean this chord?
 *
 * ⚠ **Digits are matched by `code`, not by `key`.** On a French AZERTY layout
 * the unshifted `1` key produces `&`, so `event.key === '1'` is false for the
 * keystroke the user thinks of as "one" — `Ctrl+1` would simply not work in
 * France, which is exactly the kind of bug that is never found at home.
 */
export function matchesChord(event: KeyboardEvent, chord: string): boolean {
  const { key, ...wants } = parseChord(chord);

  const modifier = IS_APPLE ? event.metaKey : event.ctrlKey;
  // ⛔ Both directions. Matching only the modifiers the chord asks for makes
  // `Ctrl+1` fire on `Ctrl+Shift+1` too, and steals a chord somebody else owns.
  if (modifier !== wants.mod) return false;
  if (event.altKey !== wants.alt) return false;
  if (event.shiftKey !== wants.shift) return false;
  // ⚠ The *other* primary modifier must be up: on macOS a `Ctrl+1` should not
  // trigger a `Mod+1` binding, and vice versa.
  if ((IS_APPLE ? event.ctrlKey : event.metaKey) && wants.mod) return false;

  if (/^[0-9]$/.test(key)) return event.code === `Digit${key}`;
  // ⚠ **The space bar's `key` is a single space**, which is unreadable in a
  // settings list and unwritable in a chord string — `'Mod+ '` is indexable by
  // nobody. The table spells it `Space` and the two are reconciled HERE, once,
  // rather than in every reader.
  // ⛔ A stored `' '` from before [[normaliseChord]] is the same keystroke, and
  // is matched by the same rule — CRB8.
  if (key === 'Space' || key === ' ') return event.key === ' ' || event.code === 'Space';
  return event.key.toLowerCase() === key.toLowerCase();
}

/**
 * Is the user typing rather than driving the application?
 *
 * ⛔ A shortcut that fires inside a text field is a shortcut that eats what
 * somebody was writing. `Mod+,` in a track-name field must type a comma.
 */
export function isTyping(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  return target.closest('input, textarea, select, [contenteditable="true"]') !== null;
}

/**
 * Which action, if any, this key event asks for.
 *
 * ⚠ Deliberately a pure function rather than a hook. The dispatcher is one
 * `useEffect` in `useShortcuts`, and everything interesting about the matching is
 * testable without rendering anything.
 *
 * ⛔ `shows` says which panels show in this window, for the keys that answer
 * only then ([[Shortcut.whileShown]]) — the dispatcher's own rule; by default,
 * whether the panel is on screen (`panelIsShown`).
 */
export function actionFor(
  event: KeyboardEvent,
  shows: (panel: PanelId) => boolean = panelIsShown,
): ShortcutId | undefined {
  if (isTyping(event.target)) return undefined;
  const overrides = usePreferences.getState().shortcuts;
  const pressed = (shortcut: Shortcut) => {
    // ⛔ A key whose panel is hidden here is nobody's.
    if (shortcut.whileShown !== undefined && !shows(shortcut.whileShown)) return false;
    const bound = overrides[shortcut.id] ?? shortcut.chord;
    if (matchesChord(event, bound)) return true;
    // ⚠ The physical fallback, and ONLY while the chord is the one it ships
    // with. A producer who rebound Delete to something else has said what they
    // want, and having `Backspace` keep working underneath would be a binding
    // Settings does not list and they cannot get rid of. See `Shortcut.also`.
    return shortcut.also !== undefined && bound === shortcut.chord
      ? matchesChord(event, shortcut.also)
      : false;
  };
  // ⛔ TASK-377: inside a panel with keys of its own, its own answer first; outside, none of them.
  const scope = scopeOf(event.target);
  const own =
    scope === undefined
      ? undefined
      : SHORTCUTS.find((shortcut) => shortcut.scope === scope && pressed(shortcut));
  return (
    own?.id ?? SHORTCUTS.find((shortcut) => shortcut.scope === undefined && pressed(shortcut))?.id
  );
}
