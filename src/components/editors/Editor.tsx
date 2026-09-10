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
  setFolded,
  setSnap,
  setTool,
  togglePencil,
  openCcLane,
  setVelocityLane,
  shownCcLanes,
  useEditor,
  type RollSnap,
  type RollTool,
} from '../../state/editor';
import { edit as editNote, runTransform } from '../../state/editor';

import {
  dismissEditorProblem as dismissAudioProblem,
  useAudioEditor,
} from '../../state/audioEditor';

import { PITCH_NAMES } from '../../lib/notes';
import { useChords } from '../../lib/shortcuts';
import { showEditorFace, useEditorFace, type EditorFace } from '../../state/layout';

import { DeviceRack } from '../devices/DeviceRack';
import { Glyph } from '../glyphs/Glyph';

import { AudioClipEditor } from './audio/AudioClipEditor';
import { AutomationPanel } from './automation/AutomationPanel';
import { CompLanes } from './comp/CompLanes';
import { DrumGrid } from './drumgrid/DrumGrid';
import { CcLane } from './pianoroll/CcLane';
import { Keyboard } from './keyboard/Keyboard';
import { PianoRoll } from './pianoroll/PianoRoll';
import { VelocityLane } from './pianoroll/VelocityLane';

/** The tools a pointer can be, in the order they are shown. */
const TOOLS: readonly RollTool[] = ['select', 'draw', 'erase'];

/** What a gesture can snap to. */
const SNAPS: readonly RollSnap[] = [
  'bar',
  'half',
  'quarter',
  'eighth',
  'sixteenth',
  'triplet',
  'off',
];

/**
 * The controllers the picker offers.
 *
 * ⚠ The ones a producer reaches for, not all 128: modwheel, breath, foot,
 * portamento, volume, pan, expression, and the four general-purpose ones. Any
 * other lane a project already carries is still drawn — see `shownCcLanes`.
 */
const COMMON_CC = [1, 2, 4, 5, 7, 10, 11, 71, 74, 91, 93] as const;

/**
 * The transforms with a button, in the order they are shown.
 *
 * ⚠ *Invert* is here without an axis: it folds about the lowest note of the
 * selection, which is the axis a producer can see. A dialog asking for a pitch
 * would make a one-press transform a three-press one.
 */
const TRANSFORMS = ['quantize', 'humanize', 'legato', 'reverse', 'toScale', 'invert'] as const;

/** The stretch factors the picker offers. ⚠ Halves and doubles, both ways. */
const STRETCHES = [0.25, 0.5, 0.75, 1.5, 2, 4] as const;

/** The scale kinds the picker offers. ⚠ Mirrors `ScaleKind`. */
const KINDS = [
  'major',
  'minor',
  'harmonicMinor',
  'melodicMinor',
  'dorian',
  'phrygian',
  'lydian',
  'mixolydian',
  'locrian',
  'pentatonicMajor',
  'pentatonicMinor',
  'blues',
  'chromatic',
] as const;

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
  const tool = useEditor((state) => state.tool);
  // ⚠ Through `useChords`, so a producer who rebound the pencil sees what they
  // bound rather than what it shipped with. Two readers of one binding is how a
  // shortcut starts lying — see `lib/shortcuts`.
  const pencilChord = useChords()['editor.pencil'];
  const snap = useEditor((state) => state.snap);
  const folded = useEditor((state) => state.folded);
  const velocityLane = useEditor((state) => state.velocityLane);
  // ⚠ Subscribed to both, so a lane a note edit created appears without a
  // second gesture.
  const held = useEditor((state) => state.view?.ccLanes);
  const opened = useEditor((state) => state.openCcLanes);
  const lanes = useMemo(() => shownCcLanes(held, opened), [held, opened]);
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
    <div className="wavelyne-editor-tabs" role="tablist">
      {EDITOR_TABS.map((each) => (
        <button
          key={each}
          type="button"
          role="tab"
          className="wavelyne-roll-button"
          aria-selected={tab === each}
          data-testid={`editor-tab-${each}`}
          onClick={() => setTab(each)}
        >
          {t(`editor.tabs.${each}`)}
        </button>
      ))}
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
        <AutomationPanel />
        <CompLanes />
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

  return (
    <div className="wavelyne-editor" data-testid="editor">
      {tabs}
      {/* ⛔ `data-fluid-row` — the no-gutter gate sweeps every row carrying it
          at eight widths, so this toolbar joins by existing. */}
      <div data-fluid-row className="wavelyne-roll-tools">
        <span className="wavelyne-roll-name" data-testid="editor-name">
          {view.name}
        </span>

        {/* ⛔ **The pencil, and it is a TOGGLE rather than a third of a
            radio group.** Owner instruction, 2026-08-29: *"a 'Pencil' glyph
            button that can be enabled/disabled like ableton, where enabled
            allows me to draw in midi clips and disabled allows me to click to
            select and then press the 'Delete'/'Backspace' key to delete"*.
            ⚠ It sits BESIDE the three tools rather than replacing them: the
            eraser is a real tool a producer uses and taking it away was not
            what was asked for. Pressing the pencil lands on `draw`; releasing
            it lands on `select`, which is the mode where Delete deletes. */}
        <button
          type="button"
          className="wavelyne-roll-button wavelyne-roll-pencil"
          aria-pressed={tool === 'draw'}
          data-testid="roll-pencil"
          title={`${t('editor.tools.pencil')} (${pencilChord})`}
          aria-keyshortcuts={pencilChord}
          onClick={() => {
            togglePencil();
          }}
        >
          <Glyph name="pencil" />
          <span className="wavelyne-visually-hidden">{t('editor.tools.pencil')}</span>
        </button>

        <div className="wavelyne-roll-group" role="group" aria-label={t('editor.tool')}>
          {TOOLS.map((each) => (
            <button
              key={each}
              type="button"
              className="wavelyne-roll-button"
              aria-pressed={tool === each}
              data-testid={`roll-tool-${each}`}
              title={t(`editor.tools.${each}`)}
              onClick={() => {
                setTool(each);
              }}
            >
              {t(`editor.tools.${each}`)}
            </button>
          ))}
        </div>

        {/* ⛔ **The repeat a producer could never ask for.** `loop_enabled`
            has existed since Phase 3 and nothing in the interface could set it,
            while the arrangement drew its repeat marks — trap 10. ⚠ The same
            button as the audio editor's, on the same operation: a pattern
            repeats exactly as a sample does. */}
        <button
          type="button"
          className="wavelyne-roll-button"
          aria-pressed={view.looping}
          data-testid="roll-loop"
          title={t('editor.repeat')}
          onClick={() => {
            void editNote({ do: 'setRepeat', clip: view.clip, on: !view.looping });
          }}
        >
          {t('editor.repeat')}
        </button>

        <label className="wavelyne-roll-field">
          <span className="wavelyne-strip-input-label">{t('editor.snap')}</span>
          <select
            className="wavelyne-roll-select"
            value={snap}
            data-testid="roll-snap"
            onChange={(event) => {
              setSnap(event.target.value as RollSnap);
            }}
          >
            {SNAPS.map((each) => (
              <option key={each} value={each}>
                {t(`editor.snaps.${each}`)}
              </option>
            ))}
          </select>
        </label>

        {/* ⛔ **The scale picker writes through to the PROJECT** — FR-021, and
            Build Philosophy § 5. It is not the panel's opinion. */}
        <label className="wavelyne-roll-field">
          <span className="wavelyne-strip-input-label">{t('editor.scale')}</span>
          <select
            className="wavelyne-roll-select"
            value={String(view.scale.root)}
            data-testid="roll-scale-root"
            onChange={(event) => {
              void editNote({
                do: 'setScale',
                root: Number(event.target.value),
                kind: view.scale.kind,
              });
            }}
          >
            {PITCH_NAMES.map((name, at) => (
              <option key={name} value={String(at)}>
                {name}
              </option>
            ))}
          </select>
        </label>

        <select
          className="wavelyne-roll-select"
          value={view.scale.kind}
          aria-label={t('editor.scaleKind')}
          data-testid="roll-scale-kind"
          onChange={(event) => {
            void editNote({
              do: 'setScale',
              root: view.scale.root,
              kind: event.target.value as (typeof KINDS)[number],
            });
          }}
        >
          {KINDS.map((kind) => (
            <option key={kind} value={kind}>
              {t(`editor.kinds.${kind}`)}
            </option>
          ))}
        </select>

        {/* ⛔ Scale FOLDING — FR-021. Hides every row that is out of key. */}
        <button
          type="button"
          className="wavelyne-roll-button"
          aria-pressed={folded}
          data-testid="roll-fold"
          title={t('editor.fold')}
          onClick={() => {
            setFolded(!folded);
          }}
        >
          {t('editor.fold')}
        </button>

        <button
          type="button"
          className="wavelyne-roll-button"
          aria-pressed={velocityLane}
          data-testid="roll-velocity"
          title={t('editor.velocity')}
          onClick={() => {
            setVelocityLane(!velocityLane);
          }}
        >
          {t('editor.velocity')}
        </button>

        {/* ⛔ **CC lanes** — FR-021. ⚠ The picker only OPENS one; a lane the
            pattern already has is always showing, because a curve a producer
            cannot see is a curve they cannot find out is there. */}
        <label className="wavelyne-roll-field">
          <span className="wavelyne-strip-input-label">{t('editor.addCcLane')}</span>
          <select
            className="wavelyne-roll-select"
            value=""
            data-testid="roll-cc-picker"
            onChange={(event) => {
              const controller = Number(event.target.value);
              if (Number.isFinite(controller)) openCcLane(controller);
            }}
          >
            <option value="">…</option>
            {COMMON_CC.map((controller) => (
              <option key={controller} value={String(controller)}>
                {controller === 1
                  ? t('editor.cc.modWheel')
                  : controller === 11
                    ? t('editor.cc.expression')
                    : t('editor.ccNumbered', { controller })}
              </option>
            ))}
          </select>
        </label>

        {/* ⛔ **The way INTO the drum grid** — TASK-057. The grid can turn the
            kit off; without this nothing could turn it on, and the whole editor
            would be reachable only by editing a project file. ⚠ It writes to
            the TRACK, because the kit is the track's — see `Track::drum_kit`. */}
        <button
          type="button"
          className="wavelyne-roll-button"
          data-testid="roll-as-drums"
          title={t('editor.drumKit')}
          onClick={() => {
            void editNote({ do: 'setDrumKit', track: view.track, on: true });
          }}
        >
          {t('editor.drumKit')}
        </button>

        {/* ⛔ **The seven note transforms** — TASK-056, FR-021. Each is ONE
            press and ONE press of undo. ⚠ An empty selection means the whole
            pattern, decided at the seam so no surface can disagree. */}
        <div className="wavelyne-roll-group" role="group" aria-label={t('editor.transform')}>
          {TRANSFORMS.map((each) => (
            <button
              key={each}
              type="button"
              className="wavelyne-roll-button"
              data-testid={`roll-transform-${each}`}
              title={t(`editor.transforms.${each}`)}
              onClick={() => {
                void runTransform(each);
              }}
            >
              {t(`editor.transforms.${each}`)}
            </button>
          ))}
        </div>

        {/* ⛔ **Stretch needs a number, so it gets a control rather than a
            key.** A shortcut that guessed the factor would be one that did the
            wrong thing quickly — which is why these two are here and not in
            `shortcuts.ts`. */}
        <label className="wavelyne-roll-field">
          <span className="wavelyne-strip-input-label">{t('editor.transforms.stretch')}</span>
          <select
            className="wavelyne-roll-select"
            value=""
            data-testid="roll-stretch"
            onChange={(event) => {
              const factor = Number(event.target.value);
              if (Number.isFinite(factor) && factor > 0) void runTransform('stretch', factor);
            }}
          >
            <option value="">…</option>
            {STRETCHES.map((factor) => (
              <option key={factor} value={String(factor)}>
                {factor}×
              </option>
            ))}
          </select>
        </label>

        <span className="wavelyne-region-fill" aria-hidden="true" />
      </div>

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
        <PianoRoll />
        {/* ⛔ **Automation, under whichever editor is open** — TASK-058. A
            parameter belongs to a TRACK, and the clip a producer has open is
            the one they are automating around. */}
        <AutomationPanel />
        <CompLanes />
        {velocityLane && <VelocityLane />}
        {lanes.map((controller) => (
          <CcLane key={controller} controller={controller} />
        ))}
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
    </div>
  );
}
