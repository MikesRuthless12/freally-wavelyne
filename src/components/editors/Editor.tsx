/**
 * ⛔ **The Editor region's contents** — TASK-055.
 *
 * ⛔ **One place decides which editor opens.** Double-clicking a clip opens
 * *its* kind: MIDI → the piano roll, audio → the waveform editor (TASK-055A).
 * That rule is FR-021's and it lives here rather than in the arrangement,
 * because the arrangement's job is to say *which clip* — not to know what is
 * inside it.
 *
 * ⚠ Until the audio editor exists, an audio clip is refused by the seam with a
 * sentence that names it, and the sentence is shown rather than swallowed.
 */

import { useTranslation } from 'react-i18next';

import {
  dismissEditorProblem,
  setFolded,
  setSnap,
  setTool,
  setVelocityLane,
  useEditor,
  type RollSnap,
  type RollTool,
} from '../../state/editor';
import { edit as editNote } from '../../state/editor';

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

/** The roots a scale can have, as pitch classes. */
const ROOTS = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];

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

export function Editor() {
  const { t } = useTranslation();
  const view = useEditor((state) => state.view);
  const problem = useEditor((state) => state.problem);
  const tool = useEditor((state) => state.tool);
  const snap = useEditor((state) => state.snap);
  const folded = useEditor((state) => state.folded);
  const velocityLane = useEditor((state) => state.velocityLane);

  if (view === undefined) {
    return (
      <div className="ronin-editor">
        {problem !== undefined && (
          <p className="ronin-editor-problem" role="status" data-testid="editor-problem">
            {problem}
            <button type="button" onClick={dismissEditorProblem}>
              {t('project.dismiss')}
            </button>
          </p>
        )}
        <p className="ronin-region-empty" data-testid="editor-empty">
          {t('editor.nothingOpen')}
        </p>
      </div>
    );
  }

  return (
    <div className="ronin-editor" data-testid="editor">
      {/* ⛔ `data-fluid-row` — the no-gutter gate sweeps every row carrying it
          at eight widths, so this toolbar joins by existing. */}
      <div data-fluid-row className="ronin-roll-tools">
        <span className="ronin-roll-name" data-testid="editor-name">
          {view.name}
        </span>

        <div className="ronin-roll-group" role="group" aria-label={t('editor.tool')}>
          {TOOLS.map((each) => (
            <button
              key={each}
              type="button"
              className="ronin-roll-button"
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

        <label className="ronin-roll-field">
          <span className="ronin-strip-input-label">{t('editor.snap')}</span>
          <select
            className="ronin-roll-select"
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
        <label className="ronin-roll-field">
          <span className="ronin-strip-input-label">{t('editor.scale')}</span>
          <select
            className="ronin-roll-select"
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
            {ROOTS.map((name, at) => (
              <option key={name} value={String(at)}>
                {name}
              </option>
            ))}
          </select>
        </label>

        <select
          className="ronin-roll-select"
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
          className="ronin-roll-button"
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
          className="ronin-roll-button"
          aria-pressed={velocityLane}
          data-testid="roll-velocity"
          title={t('editor.velocity')}
          onClick={() => {
            setVelocityLane(!velocityLane);
          }}
        >
          {t('editor.velocity')}
        </button>

        <span className="ronin-region-fill" aria-hidden="true" />
      </div>

      {problem !== undefined && (
        <p className="ronin-editor-problem" role="status" data-testid="editor-problem">
          {problem}
          <button type="button" onClick={dismissEditorProblem}>
            {t('project.dismiss')}
          </button>
        </p>
      )}

      {view.truncated && (
        <p className="ronin-editor-problem" role="status" data-testid="editor-truncated">
          {t('editor.truncated')}
        </p>
      )}

      <div className="ronin-roll-body">
        <PianoRoll />
        {velocityLane && <VelocityLane />}
      </div>
    </div>
  );
}
