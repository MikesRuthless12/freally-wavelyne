/**
 * ⛔ **Every keyboard shortcut in Wavelyne, dispatched from ONE listener.**
 *
 * ⛔ **A hook rather than the body of `App`, because there are now two windows
 * that need it** — TASK-063A, FR-008. A detached piano roll whose `Mod+U` did
 * nothing would be an editor with half its gestures missing, and the half that
 * was missing would be the half a producer uses most. Two copies of this
 * dispatcher is two tables that can disagree about what a chord does.
 *
 * ⚠ `accepted` is the EULA gate. § F-27: not one shortcut works before the
 * user chooses Agree.
 *
 * ⛔ **`ownsChrome` is which window this is.** The panel row and Settings
 * belong to the APPLICATION window: they write per-machine preferences, and a
 * detached mixer toggling the main window's explorer from a chord would leave
 * the two windows disagreeing about a layout only one of them draws. Every
 * other chord — the project's, the arrangement's, the editor's — reaches the
 * backend or this window's own surface and works in both.
 */

import { openSessionCard } from '../state/sessionCard';
import { saveRetroByKey } from '../retro/state';
import { useEffect } from 'react';

import { actionFor, ROLL_REGION, ROLL_TOGGLES, SHEET_KEYS, type RollToggle } from './shortcuts';
import { commandFor, isEditorAction } from '../components/editors/gestures';
import {
  SUBTICKS_PER_TICK,
  runEditorCommand,
  scrollToEnd,
  scrollToStart,
  setTool,
  type Tool,
} from '../state/arrangement';
import { canPaste, copySelection, jumpToMarker, pasteAt } from '../state/arrange';
import { playheadNow } from '../state/meters';
import { togglePlayback } from '../state/transport';
import {
  copySelection as copyNotes,
  cutSelection,
  pasteNotes,
  runRollCommand,
  togglePencil,
  toggleRollView,
  useEditor,
} from '../state/editor';
import { newProject, openProject, redo, saveProject, saveProjectAs, undo } from '../state/project';
import { PANELS, panelIsShown, togglePanel, useSettingsOpen } from '../state/layout';
import { stepView } from '../stage/views';
import { groupSelected, ungroupSelected } from '../state/plugins';
import i18n from '../i18n';
import { closeSheet, openSheetNumber } from '../components/sheets/reader';

/**
 * The chords that reach the project, and what each one runs.
 *
 * ⚠ **Module scope, not inside the handler.** It was rebuilt — an object plus
 * six closures — on every `keydown` in the window, before the guard that
 * discards most of them had even run. All six are module-level imports, so
 * there is nothing to capture.
 */
const PROJECT_ACTIONS: Partial<Record<string, () => Promise<void>>> = {
  'project.new': newProject,
  'project.open': () => openProject(),
  'project.save': saveProject,
  'project.saveAs': saveProjectAs,
  'project.undo': undo,
  'project.redo': redo,
  // ⛔ TASK-121. Without this line the chord is in the table, shows in the
  // shortcut sheet, and does nothing when pressed.
  'project.sessionCard': openSessionCard,
};

/** Whether `target` is inside the editor's region (the roll's scope). */
function inRoll(target: EventTarget | null): boolean {
  return target instanceof Element && target.closest(ROLL_REGION) !== null;
}

/** The playhead, in ticks — read at the press. */
function playheadTick(): number {
  const now = playheadNow();
  return now === null ? 0 : now.position / SUBTICKS_PER_TICK;
}

/** A tool key: the tool chosen, and the key claimed. */
const toolKey =
  (tool: Tool): (() => boolean) =>
  () => {
    setTool(tool);
    return true;
  };

/**
 * ⛔ **The arrangement's keys, and what each runs** — answering whether it claimed the key.
 * ⚠ Copy claims `Ctrl`+`C` only with clips selected, and paste only with clips copied: with
 * nothing to act on, the key is left to the page (a selected sentence still copies).
 */
const ARRANGE_KEYS: Partial<Record<string, () => boolean>> = {
  'arrangement.pointer': toolKey('pointer'),
  'arrangement.blade': toolKey('blade'),
  'arrangement.draw': toolKey('draw'),
  'arrangement.paint': toolKey('paint'),
  'arrangement.erase': toolKey('erase'),
  'arrangement.mute': toolKey('mute'),
  'arrangement.slip': toolKey('slip'),
  'arrangement.audition': toolKey('audition'),
  'arrangement.copy': () => copySelection() > 0,
  'arrangement.paste': () => {
    if (!canPaste()) return false;
    void pasteAt(playheadTick());
    return true;
  },
  'arrangement.markerPrevious': () => jumpToMarker(playheadTick(), -1),
  'arrangement.markerNext': () => jumpToMarker(playheadTick(), 1),
};

/**
 * ⛔ **The roll's clipboard keys** — TASK-437T, answering whether each claimed its key. ⚠ As
 * the arrangement's: with nothing to act on (no note to copy, none chosen to cut, nothing
 * copied to paste), the key is left to the page.
 */
const ROLL_KEYS: Partial<Record<string, () => boolean>> = {
  // ⚠ Copy reads an empty choice as the whole pattern, as the Edit menu does.
  'editor.copy': () => copyNotes() > 0,
  'editor.cut': () => {
    if (useEditor.getState().selection.length === 0) return false;
    void cutSelection();
    return true;
  },
  'editor.paste': () => {
    if (useEditor.getState().clipboard.length === 0) return false;
    void pasteNotes();
    return true;
  },
};

/** ⛔ The stage's four view keys, and which way each steps (TASK-377, 2026-10-31). */
/**
 * ⛔ The device rack's grouping (the owner, 2026-11-17: Ableton's way). ⚠ Each claims its key only
 * when it acted: Ctrl+G with fewer than two selected, or Ctrl+Shift+G with no group selected, is
 * left alone.
 */
const RACK_KEYS: Partial<Record<string, () => boolean>> = {
  'rack.group': () => groupSelected(i18n.t('devices.newGroup')),
  'rack.ungroup': () => ungroupSelected(),
};

const STAGE_STEPS: Partial<Record<string, 1 | -1>> = {
  'stage.viewNext': 1,
  'stage.viewBack': -1,
  'stage.viewNextShown': 1,
  'stage.viewBackShown': -1,
};

/**
 * ⛔⛔ **DOES THIS ELEMENT LEGITIMATELY OWN THE SPACE BAR?**
 *
 * ▶ `build-explorer-prompts.md` § 7's last sentence, as a function: *"a global
 * handler that stands down for 'any button' will swallow this fix — it must
 * stand down for buttons that are NOT rows of a composite widget."*
 *
 * ⚠ **`true` for an ordinary button** (Play, Stop, a toolbar toggle), because
 * every platform activates one with the space bar and stealing that would break
 * the Play button in the course of fixing the browser.
 *
 * ⛔ **`false` for a row**, even though a row is *implemented* as a `<button>`.
 * An `option` and a `treeitem` are chosen with `Enter` and the arrows; `Space`
 * was never theirs, so handing it to the transport takes nothing away.
 */
function ownsSpace(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  const control = target.closest('button, [role="button"], a[href], summary');
  if (control === null) return false;
  // ⚠ Checked on the control itself AND on what it sits in, because a row may
  // carry the role or may be an item inside a listbox that does.
  const role = control.getAttribute('role');
  if (role === 'option' || role === 'treeitem') return false;
  return control.closest('[role="listbox"], [role="tree"], [data-composite-rows]') === null;
}

export function useShortcuts(accepted: boolean, ownsChrome = true): void {
  // ⛔ **One dispatcher, reading the one table.** Every shortcut in Wavelyne
  // arrives here and is looked up in `SHORTCUTS`; nothing else attaches a
  // `keydown` listener of its own. Two listeners that both think they own a
  // chord is how a key starts doing two things, or one thing twice.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      // ⛔ Not one shortcut works before acceptance. Without this, `Mod+1`
      // toggles a panel behind the gate and `Mod+,` opens Settings on top of
      // it — "nothing works" has to mean nothing.
      if (!accepted) return;

      // ⛔ **`actionFor` answers nothing while the producer is typing**, so every
      // branch below is already past `isTyping` — `Mod+,` in a track-name field
      // types a comma, and no branch needs to ask again. ⛔ Nor a key whose panel
      // is not on screen in this window (`whileShown`): the stage, the sheets and
      // the lessons are drawn in the application window only — see `ownsChrome`.
      const action = actionFor(event, ownsChrome ? panelIsShown : () => false);
      if (action === undefined) return;

      if (action === 'app.settings') {
        // ⚠ Settings is one modal in one window — see `ownsChrome`.
        if (!ownsChrome) return;
        event.preventDefault();
        useSettingsOpen.getState().toggle();
        return;
      }

      // ⛔ **The project chords, and `isTyping` guards them** — inside
      // `actionFor`, above. `Mod+Z` inside a track-name field has to be the
      // field's own undo, not the project's — otherwise renaming a track and
      // pressing undo once deletes the track instead of taking back a letter,
      // which is the kind of bug a producer reports as "it ate my session".
      // ⛔ TASK-483: **Wavelyne Retro Record's save** — in every window; a held key is one save.
      if (action === 'transport.retroSave') {
        if (event.repeat) return;
        event.preventDefault();
        void saveRetroByKey();
        return;
      }

      const run = PROJECT_ACTIONS[action];
      if (run !== undefined) {
        event.preventDefault();
        void run();
        return;
      }

      // ⛔⛔ **`Space` IS THE TRANSPORT'S, AND A BROWSER ROW MUST NOT EAT IT.**
      //
      // ▶ `build-explorer-prompts.md` § 7: *"a browser row implemented as a
      // `<button>` activates on `Space`, which silently takes play/pause away
      // from a user whose focus is in the browser — the place they are most
      // likely to be when they want to hear something."*
      //
      // ⛔⛔ **THIS IS WHY THERE IS NO `defaultPrevented` GUARD HERE, and it is
      // the whole subtlety of the gate.** The row calls `preventDefault` on
      // `Space` to stop itself activating; React's listener runs on the way up,
      // before this window listener does. A `defaultPrevented` check would
      // therefore see the row's own suppression and stand down — which is
      // exactly the bug, wearing the clothes of the guard that prevents it.
      //
      // ⚠ **What stands in for it instead: the target must not be a control
      // that legitimately owns `Space`.** An ordinary button — Play, Stop, a
      // toolbar toggle — is activated with the space bar by every platform's
      // convention, and taking that away to feed the transport would break the
      // Play button itself. ⛔ **But a row of a composite widget is NOT such a
      // control**: ARIA agrees rather than being worked around, because an
      // `option` and a `treeitem` are chosen with `Enter` and the arrows and
      // never with `Space`. So the stand-down is for buttons that are *not*
      // rows, which is the distinction § 7 spells out in its last sentence.
      if (action === 'transport.playPause') {
        if (ownsSpace(event.target)) return;
        // ⛔ **A HELD SPACE BAR IS ONE GESTURE, NOT THIRTY.** After the
        // operating system's repeat delay a held key auto-repeats at about 30
        // ms, and every repeat used to be dispatched as a fresh press. ⛔ That
        // is not merely wasteful: `transport_stop` reaches
        // `Transport::press_stop`, and a stop sent to an already-stopped
        // transport is `locate(0)` — *"once stops, twice goes home"*, owner
        // 2026-08-27 — so holding the key threw the playhead to bar 1, losing
        // exactly the position this feature exists to preserve. ⚠ The same
        // guard, for the same reason, as `editors/keyboard/Keyboard.tsx`.
        if (event.repeat) return;
        event.preventDefault();
        // ⛔ **The decision itself lives in `state/transport.ts`.** What the
        // engine is doing, what a duplicate stop does to it, and where the
        // playhead goes back to are transport policy — not something a shortcut
        // table should hold a second opinion about. `togglePlayback` is also
        // what keeps `Space` and the Stop button from coming apart: it stops
        // through the same `stop()` the button calls, and adds the *return* that
        // is the space bar's alone.
        //
        // ⛔ Recording is deliberately NOT stopped by `Space` — a producer
        // reaching for pause mid-take would lose the take — and that rule lives
        // there too, beside the count-in that is the same take one beat earlier.
        void togglePlayback();
        return;
      }

      // ⛔ **The arrangement's tools, on FL Studio's letters** — TASK-061's blade and pointer,
      // TASK-437S's draw, paint, erase, mute and slip; and its copy, paste and marker jumps.
      // ⚠ `actionFor` answers the letters only with the focus in the arrangement (their scope).
      // ⛔ TASK-437T: the roll's clipboard — `actionFor` answers them only in the roll's region.
      // ⚠ Either claims its key only when it acted (see each table).
      const claim = ROLL_KEYS[action] ?? ARRANGE_KEYS[action] ?? RACK_KEYS[action];
      if (claim !== undefined) {
        if (event.defaultPrevented) return;
        if (claim()) event.preventDefault();
        return;
      }

      // ⛔ **The pencil** — owner instruction, 2026-08-29. ⚠ It is handled
      // here, beside the blade, rather than through `commandFor`: the editor
      // command set is a set of EDITS over what is selected, and a mode toggle
      // is not one of those. Putting it there would have made every surface
      // that answers editor commands have to say it does not do this one.
      if (action === 'editor.pencil') {
        if (event.defaultPrevented) return;
        event.preventDefault();
        togglePencil();
        return;
      }

      // ⛔⛔ **THE FIVE ROLL VIEW TOGGLES** — bound 2026-09-16 at the owner's
      // asking. ⚠ Handled here beside the pencil and for the same reason: the
      // editor command set is a set of EDITS over what is selected, and *"show
      // me the chance lane"* is not one. Putting them there would make every
      // surface that answers editor commands have to say it does not do these.
      //
      // ⚠ **`view` is read at the moment of the press**, not closed over, so a
      // chord pressed with nothing open is a no-op rather than a toggle a
      // producer cannot see the effect of.
      if ((ROLL_TOGGLES as readonly string[]).includes(action)) {
        if (event.defaultPrevented) return;
        event.preventDefault();
        toggleRollView(action as RollToggle);
        return;
      }

      // ⛔ **Home and End move the arrangement's view** — owner's
      // requirement. ⚠ `defaultPrevented` is the whole guard: a fader, a
      // knob and a splitter all bind `Home`/`End` to their own minimum and
      // maximum and all of them call `preventDefault`, and this listener is on
      // the window so it runs after they have. Without the check, pulling a
      // fader to minimum would also throw the timeline back to bar 1.
      if (action === 'arrangement.home' || action === 'arrangement.end') {
        if (event.defaultPrevented) return;
        event.preventDefault();
        if (action === 'arrangement.home') scrollToStart();
        else scrollToEnd();
        return;
      }

      // ⛔ **The editor gesture set — TASK-054, FR-021.** One set across the
      // arrangement, the piano roll, the drum grid and the automation lane, so
      // it is dispatched from the one window listener like everything else.
      //
      // ⚠ **Guarded exactly as Home and End are**, and for the same reasons:
      // `isTyping` (in `actionFor`) keeps `Mod+A` from stealing select-all
      // inside a track-name field, and `defaultPrevented` keeps the arrows off a
      // fader — a slider binds them to its own step and calls `preventDefault`,
      // and this listener is on the window so it runs afterwards.
      if (isEditorAction(action)) {
        if (event.defaultPrevented) return;
        const command = commandFor(action);
        if (command === undefined) return;
        event.preventDefault();
        // ⛔ **WHICH surface the keys act on is decided by focus.** Two
        // editors answer the same chords — the arrangement moves clips, the
        // piano roll moves notes — and a rule like *"the editor wins if it is
        // open"* would take `Delete` away from the arrangement for the rest of
        // the session the first time a clip was opened.
        //
        // ⚠ `runRollCommand` answers `false` when nothing is open, so the
        // arrangement still gets the key even with the region showing and
        // empty.
        if (inRoll(document.activeElement) && runRollCommand(command)) return;
        runEditorCommand(command);
        return;
      }

      // ⛔⛔ **THE STAGE'S CAMERAS — TASK-377.** `actionFor` answers `V`/`Shift+V` only while the
      // focus is in the stage (their `scope`), and `Alt+V`/`Alt+Shift+V` only while the stage
      // shows (`whileShown`), so here they are the stage's alone. ⚠ A held `V` is one step, not
      // thirty: each glide takes 1.4 s, and an auto-repeat would spin through every shot.
      const step = STAGE_STEPS[action];
      if (step !== undefined) {
        event.preventDefault();
        if (!event.repeat) stepView(step);
        return;
      }

      // ⛔⛔ **THE SHEETS' READER — TASK-394.** 1–9 open the tray's first nine sheets (the same
      // number again goes back), Esc goes back — ⚠ `actionFor` answers them only while the Sheets
      // panel shows, in the window that draws it (`whileShown`; Esc by its `scope`); a number the
      // tray has no sheet for, or Esc with nothing open, is left alone: nothing claims it, so
      // nothing prevents it. A held key is one press.
      const nth = (SHEET_KEYS as readonly string[]).indexOf(action);
      if (nth >= 0 || action === 'sheets.back') {
        if (event.repeat) {
          event.preventDefault();
          return;
        }
        if (nth >= 0 ? openSheetNumber(nth) : closeSheet()) event.preventDefault();
        return;
      }

      const panel = PANELS.find((entry) => entry.shortcut === action);
      if (panel === undefined) return;
      // ⚠ A detached window does not own the panel row — see `ownsChrome`.
      if (!ownsChrome) return;
      // ⚠ Only after something has actually claimed the key. Preventing the
      // default for a chord nothing handles takes it away from the webview and
      // from the operating system for no reason.
      event.preventDefault();

      // ⛔⛔ **EVERY PANEL'S CHORD IS ITS TOGGLE, THE RACK'S INCLUDED** —
      // TASK-398B. ▶ From 2026-09-16 `Mod+2` flipped the centre between the rack
      // and the timeline (`toggleCentreView`, retired); the rack docks above the
      // arrangement now, so its chord shows and hides it like the others — or,
      // for a panel that lives in a window of its own, opens and hides that
      // window (`togglePanel`).
      togglePanel(panel.id);
    };
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [accepted, ownsChrome]);
}
