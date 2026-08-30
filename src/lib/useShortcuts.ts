/**
 * ⛔ **Every keyboard shortcut in Ronin, dispatched from ONE listener.**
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

import { useEffect } from 'react';

import { actionFor, isTyping } from './shortcuts';
import { commandFor, isEditorAction } from '../components/editors/gestures';
import { runEditorCommand, scrollToEnd, scrollToStart, setTool } from '../state/arrangement';
import { runRollCommand, togglePencil } from '../state/editor';
import { newProject, openProject, redo, saveProject, saveProjectAs, undo } from '../state/project';
import { PANELS, togglePanel, useSettingsOpen } from '../state/layout';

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
};

export function useShortcuts(accepted: boolean, ownsChrome = true): void {
  // ⛔ **One dispatcher, reading the one table.** Every shortcut in Ronin
  // arrives here and is looked up in `SHORTCUTS`; nothing else attaches a
  // `keydown` listener of its own. Two listeners that both think they own a
  // chord is how a key starts doing two things, or one thing twice.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      // ⛔ Not one shortcut works before acceptance. Without this, `Mod+1`
      // toggles a panel behind the gate and `Mod+,` opens Settings on top of
      // it — "nothing works" has to mean nothing.
      if (!accepted) return;

      const action = actionFor(event);
      if (action === undefined) return;

      if (action === 'app.settings') {
        // ⚠ Settings is one modal in one window — see `ownsChrome`.
        if (!ownsChrome) return;
        event.preventDefault();
        useSettingsOpen.getState().toggle();
        return;
      }

      // ⛔ **The project chords, and `isTyping` guards them.** `Mod+Z` inside a
      // track-name field has to be the field's own undo, not the project's —
      // otherwise renaming a track and pressing undo once deletes the track
      // instead of taking back a letter, which is the kind of bug a producer
      // reports as "it ate my session".
      const run = PROJECT_ACTIONS[action];
      if (run !== undefined) {
        if (isTyping(event.target)) return;
        event.preventDefault();
        void run();
        return;
      }

      // ⛔ **Home and End move the arrangement's view** — owner's
      // requirement. ⚠ `defaultPrevented` is the whole guard: a fader, a
      // knob and a splitter all bind `Home`/`End` to their own minimum and
      // maximum and all of them call `preventDefault`, and this listener is on
      // the window so it runs after they have. Without the check, pulling a
      // fader to minimum would also throw the timeline back to bar 1.
      // ⛔ **The blade, and the way back** — TASK-061, FR-020, § F-09.
      if (action === 'arrangement.blade' || action === 'arrangement.pointer') {
        if (isTyping(event.target) || event.defaultPrevented) return;
        event.preventDefault();
        setTool(action === 'arrangement.blade' ? 'blade' : 'pointer');
        return;
      }

      // ⛔ **The pencil** — owner instruction, 2026-08-29. ⚠ It is handled
      // here, beside the blade, rather than through `commandFor`: the editor
      // command set is a set of EDITS over what is selected, and a mode toggle
      // is not one of those. Putting it there would have made every surface
      // that answers editor commands have to say it does not do this one.
      if (action === 'editor.pencil') {
        if (isTyping(event.target) || event.defaultPrevented) return;
        event.preventDefault();
        togglePencil();
        return;
      }

      if (action === 'arrangement.home' || action === 'arrangement.end') {
        if (isTyping(event.target) || event.defaultPrevented) return;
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
      // `isTyping` keeps `Mod+A` from stealing select-all inside a track-name
      // field, and `defaultPrevented` keeps the arrows off a fader — a slider
      // binds them to its own step and calls `preventDefault`, and this
      // listener is on the window so it runs afterwards.
      if (isEditorAction(action)) {
        if (isTyping(event.target) || event.defaultPrevented) return;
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
        const inRoll = document.activeElement?.closest('[data-testid="region-editor"]') != null;
        if (inRoll && runRollCommand(command)) return;
        runEditorCommand(command);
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
      togglePanel(panel.id);
    };
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [accepted, ownsChrome]);
}
