/**
 * ⛔ **The Editor region's contents** — TASK-055.
 *
 * ⛔ **One place decides which editor opens, and it is `routing.ts`.** This
 * region draws whichever panel that rule opened: MIDI → the piano roll, audio →
 * the waveform editor (TASK-055A).
 *
 * ⚠ It reads which store holds a view rather than deciding again. Two places
 * that both answered "which editor" could answer differently, and the one that
 * was wrong would be the one a producer was looking at.
 */

import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';

import {
  dismissEditorProblem,
  selectedMidiClips,
  shownCcLanes,
  useEditor,
} from '../../state/editor';
import { useArrangement } from '../../state/arrangement';

import {
  dismissEditorProblem as dismissAudioProblem,
  useAudioEditor,
} from '../../state/audioEditor';

import { showEditorFace, useEditorFace, type EditorFace } from '../../state/layout';
import { usePreferences } from '../../state/preferences';

import { DeviceRack } from '../devices/DeviceRack';
import { Tabs } from '../kit/Tabs';

import { AudioClipEditor } from './audio/AudioClipEditor';
import { AutomationPanel } from './automation/AutomationPanel';
import { CompLanes } from './comp/CompLanes';
import { DrumGrid } from './drumgrid/DrumGrid';
import { CcLane } from './pianoroll/CcLane';
import { LanesSplit } from './pianoroll/LanesSplit';
import { Keyboard } from './keyboard/Keyboard';
import { PianoRoll } from './pianoroll/PianoRoll';
import { RollToolbar } from './pianoroll/RollToolbar';
import { ChanceLane } from './pianoroll/ChanceLane';
import { DeviationLane } from './pianoroll/DeviationLane';
import { FineLane, ModXLane, ModYLane, PanLane, ReleaseLane } from './pianoroll/NoteValueLanes';
import { NoteProperties } from './pianoroll/NoteProperties';
import { RollRuler } from './pianoroll/RollRuler';
import { VelocityLane } from './pianoroll/VelocityLane';

/**
 * ⛔ **The Editor region's two tabs** — TASK-071A.
 *
 * ⚠ A tab rather than a region of its own. `prd.md` § 8.4 names a "device rack"
 * tab *in the editor pane*, and a fifth detachable region would be a fifth
 * window to arrange for something a producer looks at while they are editing
 * the clip beside it.
 */
// ⛔ **Typed as the STORE's own union, so the strip and the store cannot
// drift.** A third face added to `EditorFace` and forgotten here is a compile
// error rather than a tab nothing can reach — the type system as the gate,
// which this codebase prefers to a test that checks the two lists match.
const EDITOR_TABS: readonly EditorFace[] = ['clip', 'rack'];

export function Editor() {
  const { t } = useTranslation();
  // ⛔⛔ **THE FACE COMES FROM THE STORE, NOT FROM `useState` HERE.**
  //
  // ▶ Owner, 2026-09-05: *"when i add a plugin, it should show the device rack,
  // not the clip rack"*. It could not: the tab was local state, so the tab strip
  // was its only possible writer and `addDevice` — three components and a round
  // trip away — had no way to say which face it had just filled.
  // ⚠ See `state/layout.ts`'s `revealDeviceRack` for the whole note.
  const tab = useEditorFace((state) => state.face);
  const setTab = showEditorFace;

  const view = useEditor((state) => state.view);
  const problem = useEditor((state) => state.problem);
  const velocityLane = useEditor((state) => state.velocityLane);
  const chanceLane = useEditor((state) => state.chanceLane);
  // ⛔⛔ **A COUNT, NOT THE CLIP ARRAY.**
  //
  // ▶ Subscribing to `state.clips` re-rendered this whole toolbar every time the
  // arrangement scrolled — `reloadClips` replaces the array on every window
  // move — so every `<select>`, every `t()` and up to 256 ghost `<option>`s were
  // rebuilt while a producer merely scrolled a panel they were not looking at.
  // ⚠ A number changes only when the answer does.
  // ⚠ **Only shown when NO notes are selected**, because that is the only time
  // a transform actually reaches the other clips — see `runNoteTool`. A count
  // shown while notes are selected would promise a gesture the press will not
  // make.
  const across = useArrangement((state) => selectedMidiClips(state.clips, state.selection).length);
  const deviationLane = useEditor((state) => state.deviationLane);
  // ⛔ TASK-437R: the pan and fine-pitch lanes.
  const panLane = useEditor((state) => state.panLane);
  const fineLane = useEditor((state) => state.fineLane);
  // ⛔ TASK-437T: release velocity and the two mods.
  const releaseLane = useEditor((state) => state.releaseLane);
  const modXLane = useEditor((state) => state.modXLane);
  const modYLane = useEditor((state) => state.modYLane);
  // ⚠ Subscribed to both, so a lane a note edit created appears without a
  // second gesture.
  const held = useEditor((state) => state.view?.ccLanes);
  const opened = useEditor((state) => state.openCcLanes);
  const lanes = useMemo(() => shownCcLanes(held, opened), [held, opened]);
  const lanesHeight = usePreferences((state) => state.editorLanes);
  const audio = useAudioEditor((state) => state.view);
  const audioProblem = useAudioEditor((state) => state.problem);

  const tabs = (
    // ⛔ **No `data-fluid-row`.** That attribute enrols a row in § F-35's
    // no-gutter sweep, which asks that the last child reach the trailing edge
    // — right for a toolbar whose last control is a fill, wrong for a tab
    // strip, whose two tabs are as wide as their labels and whose remaining
    // width is the space a tab strip is *supposed* to have. Carrying it made
    // the sweep report a 3 192 px gutter at 3 840 px, which is the attribute
    // being wrong rather than the layout.
    <div className="wavelyne-editor-tabs">
      <Tabs
        label={t('panels.editor')}
        value={tab}
        onChange={setTab}
        testId="editor-tab"
        tabs={EDITOR_TABS.map((each) => ({
          value: each,
          label: t(`editor.tabs.${each}`),
          panelId: 'editor-face',
          id: `editor-tab-${each}`,
        }))}
      />
    </div>
  );

  // ⛔ **The device rack, for whichever track is selected.** It is not about the
  // clip that is open, so it draws whether or not one is — a producer adding a
  // plugin to an empty track must not have to open a clip first.
  if (tab === 'rack') {
    return (
      <div className="wavelyne-editor" data-testid="editor-rack">
        {tabs}
        <DeviceRack />
      </div>
    );
  }

  // ⛔ An audio clip is open — the waveform editor draws, and says its own
  // refusals. ⚠ Checked FIRST: `openEditorFor` closes the roll when it opens
  // this, so both being set is a bug rather than a state to render.
  if (audio !== undefined) {
    return (
      <div className="wavelyne-editor" data-testid="editor-audio">
        {tabs}
        <AudioClipEditor />
      </div>
    );
  }

  // ⛔ **A clip on a drum-kit track draws the GRID** — TASK-057. Same clip,
  // same store, same notes: only the shape on screen is different, which is why
  // the two share every gesture and every shortcut without either knowing about
  // the other.
  if (view?.drumKit === true) {
    return (
      <div className="wavelyne-editor" data-testid="editor-drums">
        {tabs}
        <DrumGrid />
        {/* ⛔ CRA3 — the lane measures the grid's STEPS (where they start,
            their scroll and their span) rather than following the HIDDEN
            roll's scroll or spreading the pattern over its whole width.
            ⛔ TASK-387B: a Pattern Rack row's part is on no timeline, so it has
            no automation and no takes to draw. */}
        {view.clip !== null && <AutomationPanel axis="fit" />}
        {view.clip !== null && <CompLanes />}
      </div>
    );
  }

  if (view === undefined) {
    return (
      <div className="wavelyne-editor">
        {tabs}
        {/* ⚠ EITHER editor's refusal. A clip the waveform editor would not
            open leaves nothing showing, so its sentence has to appear on the
            empty panel or it appears nowhere. */}
        {(problem ?? audioProblem) !== undefined && (
          <p className="wavelyne-editor-problem" role="status" data-testid="editor-problem">
            {problem ?? audioProblem}
            <button
              type="button"
              onClick={() => {
                dismissEditorProblem();
                dismissAudioProblem();
              }}
            >
              {t('project.dismiss')}
            </button>
          </p>
        )}
        <p className="wavelyne-region-empty" data-testid="editor-empty">
          {t('editor.nothingOpen')}
        </p>
        {/* ⛔⛔ **THE KEYBOARD IS HERE TOO, AND THIS IS THE WHOLE OF FIX #16.**

            ▶ Owner report, 2026-09-06: *"i cannot get the virtual keyboard to
            show with the midi instruments."* They were right and it was not a
            bug in the keyboard: it was rendered **only in the piano-roll
            branch**, so it existed only once a producer had a clip OPEN. A
            producer who has just put an instrument on a track has no clip yet —
            playing it is how they decide whether they want one — so the one
            moment they most want a keyboard was the one state that had none.

            ⚠ **This does NOT detach it from the roll**, which is the owner's
            2026-08-29 instruction: *"it should be attached to the piano roll, so
            if the piano roll leaves, or gets detached, then so should the midi
            keyboard."* It is still inside the editor region, so it unmounts when
            the region closes and travels with it when it is detached — which is
            what that instruction is protecting. It is now in **both** of the
            region's faces rather than one.

            ⚠ Its unmount still sends the all-notes-off, so moving between the
            empty state and an open clip cannot leave a note sounding. */}
        <Keyboard />
      </div>
    );
  }

  // ⛔ TASK-437D: any lane at all under the notes — then the splitter and the lanes' box.
  const hasLanes =
    view.clip !== null ||
    velocityLane ||
    deviationLane ||
    chanceLane ||
    panLane ||
    fineLane ||
    releaseLane ||
    modXLane ||
    modYLane ||
    lanes.length > 0;

  return (
    <div className="wavelyne-editor" data-testid="editor">
      {tabs}
      {/* ⛔⛔ THE LAYOUT PASS (TASK-437D/437G): one row of small icons — `RollToolbar`. */}
      <RollToolbar view={view} across={across} />

      {problem !== undefined && (
        <p className="wavelyne-editor-problem" role="status" data-testid="editor-problem">
          {problem}
          <button type="button" onClick={dismissEditorProblem}>
            {t('project.dismiss')}
          </button>
        </p>
      )}

      {view.truncated && (
        <p className="wavelyne-editor-problem" role="status" data-testid="editor-truncated">
          {t('editor.truncated')}
        </p>
      )}

      <div className="wavelyne-roll-body">
        {/* ⛔ TASK-437T: the roll's ruler — bars, the time selection, the scrub, the markers. */}
        <RollRuler />
        <PianoRoll />
        {/* ⛔⛔ TASK-437D (the owner: *"it's piano roll is too small, the Automation lanes are
            great"*): the lanes under the notes sit behind ONE splitter the producer drags,
            remembered per machine (`panelSizes.editorLanes`); the roll takes the rest. */}
        {hasLanes && <LanesSplit />}
        {hasLanes && (
          <div
            className="wavelyne-roll-lanes"
            data-testid="roll-lanes"
            style={{ blockSize: `${String(lanesHeight)}px` }}
          >
            {/* ⛔ **Automation, under whichever editor is open** — TASK-058. A
              parameter belongs to a TRACK, and the clip a producer has open is
              the one they are automating around. */}
            {/* ⛔ TASK-387B: not for a part — see the grid's note above. */}
            {view.clip !== null && <AutomationPanel />}
            {view.clip !== null && <CompLanes />}
            {velocityLane && <VelocityLane />}
            {/* ⛔ B5-2 and B5-3. ⚠ Under the velocity lane, in the order a producer
              reaches for them: how hard, then how varied, then how likely. */}
            {deviationLane && <DeviationLane />}
            {chanceLane && <ChanceLane />}
            {/* ⛔ TASK-437R: then where it sits and how it is tuned. */}
            {panLane && <PanLane />}
            {fineLane && <FineLane />}
            {/* ⛔ TASK-437T: how hard it is let go, and its two mods. */}
            {releaseLane && <ReleaseLane />}
            {modXLane && <ModXLane />}
            {modYLane && <ModYLane />}
            {lanes.map((controller) => (
              <CcLane key={controller} controller={controller} />
            ))}
          </div>
        )}
      </div>

      {/* ⛔⛔ **THE VIRTUAL KEYBOARD BELONGS TO THE ROLL** — owner instruction,
          2026-08-29: *"it should be attached to the piano roll, so if the piano
          roll leaves, or gets detached, then so should the midi keyboard."*
          ▶ So it is rendered here, inside the region, rather than as a panel of
          its own: it unmounts when the roll closes and it travels with the
          region when it is detached to a second window. A keyboard left behind
          in the main window would be playing notes into an editor the producer
          is not looking at. ⚠ Its unmount sends the all-notes-off, so closing
          the roll cannot leave a note sounding. */}
      <Keyboard />
      {/* ⛔ TASK-437T: every number of the chosen notes, typed — over the region, in `<body>`. */}
      <NoteProperties />
    </div>
  );
}
