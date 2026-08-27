/**
 * The application.
 *
 * ⛔ **The window is borderless from TASK-016**, so everything a user sees —
 * including the titlebar and the − □ ✕ — is drawn here. There is no operating
 * system chrome to fall back on: an exception thrown above this component
 * leaves a window that cannot be closed or moved, which is why `ErrorBoundary`
 * (TASK-024B) sits outside it in `main.tsx` rather than inside.
 *
 * ⛔ **Three rows, and the middle one takes everything left over.** The
 * titlebar and the status strip are fixed-height chrome; `AppFrame` is
 * `flex: 1`. That is what makes the strip at the bottom worth having at all —
 * it is 22 px where the footer it replaced was around 60, and every pixel of
 * the difference went to the arrangement, which is the thing a producer
 * actually works in.
 *
 * ⚠ **There is no theme control and no language control on this screen**, by
 * owner's decision on 2026-08-25. Both live in Settings, where every other
 * preference already lived — the pair in the footer were a *second* set of the
 * same controls, and the language one had already caused the bug where a
 * picker that forgot the choice on relaunch sat beside one that remembered it.
 */

import { useEffect } from 'react';

import { AppFrame } from './components/layout/AppFrame';
import { Eula } from './components/eula/Eula';
import { Settings } from './components/settings/Settings';
import { CutSweep } from './components/motion/Cut';
import { StatusBar } from './components/status/StatusBar';
import { useStatusHints } from './components/status/hints';
import { Titlebar } from './components/titlebar/Titlebar';
import { actionFor, isTyping } from './lib/shortcuts';
import { commandFor, isEditorAction } from './components/editors/gestures';
import { runEditorCommand, scrollToEnd, scrollToStart } from './state/arrangement';
import { runRollCommand } from './state/editor';
import { newProject, openProject, redo, saveProject, saveProjectAs, undo } from './state/project';
import { PANELS, togglePanel, useSettingsOpen } from './state/layout';
import { closeAgreement, useAgreementOpen, useEulaAccepted } from './state/eula';
import { useThemeSweep } from './state/theme';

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

export default function App() {
  const sweep = useThemeSweep();

  // ⛔ **One listener for the whole application**, attached here because this
  // is the only component that is mounted for the entire session. See
  // `components/status/hints.ts` for why it is delegated rather than a pair of
  // props on every control.
  useStatusHints();

  // ⛔ § F-27: **nothing works until the user chooses Agree.** The frame renders
  // behind the gate — there is nothing in it yet and hiding it would only make
  // the first frame after acceptance a flash of layout — but the gate's scrim
  // covers the window and the shortcut dispatcher below refuses to act.
  const accepted = useEulaAccepted();
  const readingAgreement = useAgreementOpen();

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
  }, [accepted]);

  return (
    <div className="flex h-full flex-col">
      {/* ⛔ The theme swap rides the cut — § F-22's third use of it. The sweep
          sits above everything and passes input straight through; under
          `prefers-reduced-motion` it renders nothing at all and the theme simply
          changes. */}
      {sweep !== null && <CutSweep direction={sweep} />}

      {/* ⚠ § F-21: on a first run the splash completes and hands off to the
          agreement, not to the arrangement. */}
      {!accepted && <Eula />}
      {accepted && readingAgreement && <Eula review onClose={closeAgreement} />}

      <Titlebar />

      <Settings />

      <AppFrame />

      {/* ⛔ **Outside `AppFrame`, and last.** The frame is `flex: 1` and takes
          everything above; this is `flex: none` at `--statusbar-height` and
          runs the full width of the window. Inside the frame it would be
          squeezed by a splitter drag and would stop short of both edges. */}
      <StatusBar />
    </div>
  );
}
