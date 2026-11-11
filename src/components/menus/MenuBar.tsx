/**
 * ⛔⛔ **THE TITLEBAR'S MENU BAR** — File, Edit, View, Track, Transport, Help.
 *
 * ▶ Owner, 2026-09-09: *"i need to have more menus than just a File menu for how
 * many options my app has"*, and *"center the menus, along with the session's
 * name"*. There are 170 commands behind this application and one menu reached
 * six of them.
 *
 * # ⛔ EVERY ITEM REACHES SOMETHING THAT ALREADY EXISTS
 *
 * ⚠ **No item was invented.** Each one calls a function the keyboard already
 * calls — `PROJECT_ACTIONS` in `useShortcuts`, the editor gesture set through
 * [`runFromMenu`], `scrollToStart`/`scrollToEnd`/`setTool`, `togglePanel`,
 * `openAt`. This project's signature defect is a
 * mechanism with no caller; a menu is the easiest place in a product to ship its
 * mirror image, **a caller with no mechanism**, and it looks identical to a
 * working feature until somebody presses it.
 *
 * # ⚠ THE LABELS ARE THE SHORTCUT SHEET'S LABELS
 *
 * `shortcuts.editor.*` and `shortcuts.project.*` are already translated into all
 * eighteen catalogues and already name exactly these actions. Reusing them means
 * the menu and the shortcut sheet **cannot disagree about what a gesture is
 * called**, and it adds no new strings to translate beyond the six titles.
 */
import { useTranslation } from 'react-i18next';

import { scrollToEnd, scrollToStart, setTool } from '../../state/arrangement';
import { PANELS, useSettingsOpen, togglePanel } from '../../state/layout';
import { addTrack } from '../../state/mixer';
import { usePreferences } from '../../state/preferences';
import { redo, undo, useProject } from '../../state/project';
import { useMixer } from '../../state/seam';
import { openTutorial } from '../../state/tutorial';
import { toggleGrade } from '../../score/state/grade';
import { openRetro, saveRetroByKey } from '../../retro/state';
import { freshTrackName } from '../mixer/trackName';
import { Tutorial } from '../tutorial/Tutorial';
import { Menu, MenuItem } from './Menu';
import { useGesture } from './useGesture';
import { runFromMenu } from './menuFocus';

import { FileMenu } from './FileMenu';

/**
 * The project's name, with its unsaved marker.
 *
 * ⛔ **Moved out of `FileMenu` on 2026-09-09.** It was rendered immediately
 * after the File button, so with six menus it would have sat between *File* and
 * *Edit*. It belongs to the window, not to the File menu.
 */
function ProjectName() {
  const { t } = useTranslation();
  const summary = useProject((state) => state.summary);
  const dirty = summary?.dirty === true;
  const readOnly = summary?.readOnly === true;

  return (
    <span className="wavelyne-project-name" data-testid="project-name">
      {summary?.name ?? t('project.untitled')}
      {/* ⛔ **The dirty marker is a shape as well as a colour** — Part D: no
          colour-only meaning. */}
      {dirty && (
        <span
          className="wavelyne-dirty"
          aria-label={t('project.unsaved')}
          data-testid="project-dirty"
        >
          {'•'}
        </span>
      )}
      {readOnly && (
        <span className="wavelyne-read-only" data-testid="project-read-only">
          {t('project.readOnly')}
        </span>
      )}
    </span>
  );
}

export function MenuBar() {
  const { t } = useTranslation();
  const openSettingsAt = useSettingsOpen((state) => state.openAt);
  const summary = useProject((state) => state.summary);
  const gesture = useGesture();
  const tutorialFinished = usePreferences((state) => state.tutorialFinished);

  // ⚠ Named by the same rule as `MixerRack`'s own button — a track added from
  // the menu must be indistinguishable from one added from the rack.
  // ⛔ **Past the highest number in use, not the count.** By count, deleting
  // Track 2 of three made the next one a second "Track 3". See `freshTrackName`.
  // ⛔ The master strip is not a track, so its name is not a candidate.
  // ⚠ Read at the press rather than subscribed: nothing in the bar draws the
  // strips, so a subscription re-rendered all six menus on every mixer change.
  const addTrackNamed = (kind: 'audio' | 'midi' | 'group') => {
    const names = useMixer
      .getState()
      .strips.filter((strip) => strip.trackId !== null)
      .map((strip) => strip.name);
    void addTrack(kind, freshTrackName(t, names));
  };

  return (
    <div className="wavelyne-menu-bar" data-testid="menu-bar">
      {/* ⚠ `FileMenu` keeps its own component: it also owns the crash-recovery
          offer and the open-problem notice, which are not menu concerns and
          must render whether or not the menu is open. */}
      <FileMenu />

      <Menu id="edit" label={t('menu.edit')} hint={t('hints.editMenu')}>
        {(act) => (
          <>
            {/* ⛔⛔ **THE SAME LABEL AND THE SAME GUARD THE FILE MENU HAD.**
                These moved here from File on 2026-09-09, where Undo and Redo do
                not belong. ⚠ The label NAMES the gesture — *"Undo Add track"* —
                and `useGesture` owns the empty case, which is its own string in
                every language rather than an interpolation with nothing in it.
                Copying the items without the guard would have shipped two
                answers to *"can I undo?"*, one of them always yes. */}
            <MenuItem
              onSelect={act(() => void undo())}
              testId="menu-undo"
              disabled={summary?.canUndo !== true}
            >
              {gesture(summary?.undoLabelKey, 'project.undo')}
            </MenuItem>
            <MenuItem
              onSelect={act(() => void redo())}
              testId="menu-redo"
              disabled={summary?.canRedo !== true}
            >
              {gesture(summary?.redoLabelKey, 'project.redo')}
            </MenuItem>
            <hr className="wavelyne-menu-rule" />
            <MenuItem
              onSelect={act(() => runFromMenu('editor.selectAll'))}
              testId="menu-select-all"
            >
              {t('shortcuts.editor.selectAll')}
            </MenuItem>
            <MenuItem onSelect={act(() => runFromMenu('editor.delete'))} testId="menu-delete">
              {t('shortcuts.editor.delete')}
            </MenuItem>
            <MenuItem
              onSelect={act(() => runFromMenu('editor.duplicateInPlace'))}
              testId="menu-duplicate"
            >
              {t('shortcuts.editor.duplicateInPlace')}
            </MenuItem>
            <hr className="wavelyne-menu-rule" />
            <MenuItem onSelect={act(() => runFromMenu('editor.quantize'))} testId="menu-quantize">
              {t('shortcuts.editor.quantize')}
            </MenuItem>
            <MenuItem onSelect={act(() => runFromMenu('editor.humanize'))} testId="menu-humanize">
              {t('shortcuts.editor.humanize')}
            </MenuItem>
            <MenuItem onSelect={act(() => runFromMenu('editor.legato'))} testId="menu-legato">
              {t('shortcuts.editor.legato')}
            </MenuItem>
            <MenuItem
              onSelect={act(() => runFromMenu('editor.reverseNotes'))}
              testId="menu-reverse"
            >
              {t('shortcuts.editor.reverseNotes')}
            </MenuItem>
            <MenuItem onSelect={act(() => runFromMenu('editor.toScale'))} testId="menu-to-scale">
              {t('shortcuts.editor.toScale')}
            </MenuItem>
          </>
        )}
      </Menu>

      <Menu id="view" label={t('menu.view')} hint={t('hints.viewMenu')}>
        {(act) => (
          <>
            {/* ⚠ From `PANELS`, the table `PanelButtons` draws from, so the
                menu and the titlebar row cannot disagree about which regions
                there are. ⛔ The rack is a toggle again (TASK-398B: it docks
                above the arrangement), the Sheets are the seventh (TASK-390)
                and the Lessons the eighth (TASK-401). A panel that lives in a
                window of its own opens and hides that window, as its titlebar
                button does. */}
            {PANELS.map((panel) => (
              <MenuItem
                key={panel.id}
                onSelect={act(() => togglePanel(panel.id))}
                testId={`menu-view-${panel.id}`}
              >
                {t(panel.labelKey)}
              </MenuItem>
            ))}
            {/* ⛔ **The hit-readiness grade** — TASK-364. A layer over the
                arrangement it reads (`FloatingGrade`, mounted by `AppFrame`),
                as the floating prompter is, not a sixth titlebar region: so it
                is opened here, and closed by its own ✕ or `Esc`. */}
            <MenuItem onSelect={act(toggleGrade)} testId="menu-view-grade">
              {t('gradePanel.menu')}
            </MenuItem>
            <hr className="wavelyne-menu-rule" />
            <MenuItem
              onSelect={act(() => openSettingsAt('appearance'))}
              testId="menu-view-appearance"
            >
              {t('settings.appearance')}
            </MenuItem>
            <MenuItem onSelect={act(() => openSettingsAt('language'))} testId="menu-view-language">
              {t('settings.language')}
            </MenuItem>
          </>
        )}
      </Menu>

      {/* ⛔ **Adds a track by KIND, which is the only thing the menu can know.**
          ⚠ The mixer's own button reads its `Kind` picker; a menu has no picker,
          so it names the kind in the item instead of guessing one. Both call the
          same `addTrack`, and both name the new strip through `freshTrackName`
          — so a track added from either place is indistinguishable from the other. */}
      <Menu id="track" label={t('menu.track')} hint={t('hints.trackMenu')}>
        {(act) => (
          <>
            <MenuItem onSelect={act(() => addTrackNamed('audio'))} testId="menu-track-add-audio">
              {t('mixer.kind.audio')}
            </MenuItem>
            <MenuItem onSelect={act(() => addTrackNamed('midi'))} testId="menu-track-add-midi">
              {t('mixer.kind.midi')}
            </MenuItem>
            <MenuItem onSelect={act(() => addTrackNamed('group'))} testId="menu-track-add-group">
              {t('mixer.kind.group')}
            </MenuItem>
            <hr className="wavelyne-menu-rule" />
            <MenuItem onSelect={act(() => togglePanel('mixer'))} testId="menu-track-mixer">
              {t('panels.mixer')}
            </MenuItem>
          </>
        )}
      </Menu>

      {/* ⛔⛔ **THE FUNCTIONS THE KEYS CALL, NOT `runFromMenu`.** ▶ CRB2: all four
          went through `runFromMenu('arrangement.*')`, and `commandFor` knows only
          the `editor.*` EDIT set — so each answered `undefined` and did nothing,
          while the menu drew four working items. ⚠ `useShortcuts` handles these
          chords outside the edit set for the same reason: moving the view and
          choosing a tool are not edits over a selection. */}
      <Menu id="transport" label={t('menu.transport')} hint={t('hints.transportMenu')}>
        {(act) => (
          <>
            <MenuItem onSelect={act(scrollToStart)} testId="menu-home">
              {t('shortcuts.arrangement.home')}
            </MenuItem>
            <MenuItem onSelect={act(scrollToEnd)} testId="menu-end">
              {t('shortcuts.arrangement.end')}
            </MenuItem>
            <hr className="wavelyne-menu-rule" />
            <MenuItem onSelect={act(() => setTool('pointer'))} testId="menu-pointer">
              {t('shortcuts.arrangement.pointer')}
            </MenuItem>
            <MenuItem onSelect={act(() => setTool('blade'))} testId="menu-blade">
              {t('shortcuts.arrangement.blade')}
            </MenuItem>
            {/* ⛔ Wavelyne Retro Record — TASK-481, TASK-483: the panel, and the key's save. */}
            <hr className="wavelyne-menu-rule" />
            <MenuItem onSelect={act(openRetro)} testId="menu-retro">
              {t('retro.open')}
            </MenuItem>
            <MenuItem onSelect={act(() => void saveRetroByKey())} testId="menu-retro-save">
              {t('shortcuts.transport.retroSave')}
            </MenuItem>
          </>
        )}
      </Menu>

      <Menu id="help" label={t('menu.help')} hint={t('hints.helpMenu')}>
        {(act) => (
          <>
            <MenuItem
              onSelect={act(() => openSettingsAt('shortcuts'))}
              testId="menu-help-shortcuts"
            >
              {t('settings.shortcuts')}
            </MenuItem>
            <MenuItem onSelect={act(() => openSettingsAt('credits'))} testId="menu-help-credits">
              {t('settings.credits')}
            </MenuItem>
            <MenuItem onSelect={act(() => openSettingsAt('about'))} testId="menu-help-about">
              {t('settings.about')}
            </MenuItem>
            <hr className="wavelyne-menu-rule" />
            {/* ⛔⛔ **THE WALKTHROUGH** — TASK-361G: MIDI Master, Flipcopy and
                Takelight within Wavelyne, step by step over the real
                controls. ⚠ It always opens, finished or not; finishing it
                only puts a ✓ here (`Preferences.tutorialFinished`). */}
            <MenuItem onSelect={act(openTutorial)} testId="menu-help-tutorial">
              {t('tutorial.menu')}
              {tutorialFinished && (
                <span
                  className="wavelyne-tutorial-done"
                  role="img"
                  aria-label={t('tutorial.finished')}
                  data-testid="menu-help-tutorial-done"
                >
                  ✓
                </span>
              )}
            </MenuItem>
          </>
        )}
      </Menu>

      {/* ⛔ **The walkthrough's layer**, beside the menu that opens it. It draws
          nothing until Help ▸ *Tutorial*, and then on `document.body`, not in
          this bar (`Tutorial.tsx`). ⚠ Here because the menu bar is the one
          surface of the window that is always mounted and owns Help. */}
      <Tutorial />
      {/* ⛔ Owner, 2026-09-09: *"can we put a `|` before the session's name … so
          that way we know exactly where the name is separated from the menus"*.
          ⚠ Drawn as a rule rather than typed as a character: a literal `|`
          would land in the accessibility tree and in every screen reader's
          reading of the titlebar. */}
      <span className="wavelyne-menu-separator" aria-hidden="true" />

      <ProjectName />
    </div>
  );
}
