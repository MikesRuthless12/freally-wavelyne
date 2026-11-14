/**
 * ⛔⛔ **THE WAVETABLE EDITOR** — TASK-663's editor, driven by Wavelyne Wavetable's face
 * (TASK-674): one oscillator's table, opened on what it plays now (or as its recipe left it).
 *
 * - **The frames** along a strip, each drawn from its own samples; one chosen; keyframes marked
 *   (a shape, a diamond, as well as a colour); insert, duplicate, take out, copy and paste, the
 *   table reversed, sorted or shuffled.
 * - **Draw** (freehand, a crosshair: the cursor that means something stays the system's), or a
 *   tool painted across a span (flat, sines, slopes, noise) on a grid, mirrored as asked.
 * - **Formula**: a pure math expression over a frame or the whole table, in samples or harmonics,
 *   the factory's to start from (never a script: the engine refuses one).
 * - **Harmonics**: the frame's first sixty-four, each bar dragged to its level.
 * - **Morph** between keyframes five ways; **Process** (normalise, filter, blur …); **Import**
 *   audio (cycles, resynthesis, a spectral split, a fixed size, a single cycle) or a picture
 *   (its rows as waveforms or as spectra) through the system's dialog.
 * - **Use this table** — the panel's one main key: written into the project, put on the
 *   oscillator's slot and chosen, its recipe kept, as ONE undo step.
 *
 * ⛔ A refused command says why in the producer's language (`wavetableEditor.<area>.<key>`) and
 * the table stays as it was.
 */

import { useCallback, useEffect, useRef, useState, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';

import type { TableEditorView } from '../../../bindings/TableEditorView';
import type { ParamChanged } from '../../../bindings/ParamChanged';
import type { FormulaEntry } from '../../../bindings/FormulaEntry';
import { callBackendResult } from '../../../lib/backend';
import { landParamChanged } from '../../../state/plugins';
import { HardButton } from '../../hardware/HardButton';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton, IconToggle } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { Group, PanelHeader } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';
import { Tabs } from '../../kit/Tabs';
import { useFace } from './controls';
import {
  strokeOver,
  type EditorCommand,
  type ImportBy,
  type MirrorBy,
  type MorphBy,
  type ProcessBy,
  type SortBy,
  type ToolBy,
} from './editorCommands';
import { useCatalogue } from './patch';

/** The drawing's own units. */
const DRAW_WIDTH = 512;
const DRAW_HEIGHT = 200;
/** A strip frame's. */
const THUMB_WIDTH = 48;
const THUMB_HEIGHT = 28;
/** How many harmonics the bars draw. */
const BARS = 64;

type Tool = 'draw' | 'formula' | 'harmonics' | 'morph' | 'process' | 'import';

/** The processes the menu offers, and what each takes. */
const PROCESSES = [
  'normaliseEach',
  'normaliseTogether',
  'removeDc',
  'reverse',
  'invert',
  'zeroCrossing',
  'fadeEdges',
  'smoothWrap',
  'lowPass',
  'reduceRate',
  'removeFundamental',
  'removeBelow',
  'zeroPhasesBelow',
  'halveFrames',
  'doubleFrames',
  'pulseWidth',
  'copySpectrum',
  'copyPhases',
  'blurPartials',
  'blurFrames',
  'blurPhases',
  'blurPhaseFrames',
] as const;
type ProcessKind = (typeof PROCESSES)[number];

/** A process's name — one literal key each, so the locales' gate reads every one. */
function processName(t: TFunction, kind: ProcessKind): string {
  switch (kind) {
    case 'normaliseEach':
      return t('wavetable.editor.processes.normaliseEach');
    case 'normaliseTogether':
      return t('wavetable.editor.processes.normaliseTogether');
    case 'removeDc':
      return t('wavetable.editor.processes.removeDc');
    case 'reverse':
      return t('wavetable.editor.processes.reverse');
    case 'invert':
      return t('wavetable.editor.processes.invert');
    case 'zeroCrossing':
      return t('wavetable.editor.processes.zeroCrossing');
    case 'fadeEdges':
      return t('wavetable.editor.processes.fadeEdges');
    case 'smoothWrap':
      return t('wavetable.editor.processes.smoothWrap');
    case 'lowPass':
      return t('wavetable.editor.processes.lowPass');
    case 'reduceRate':
      return t('wavetable.editor.processes.reduceRate');
    case 'removeFundamental':
      return t('wavetable.editor.processes.removeFundamental');
    case 'removeBelow':
      return t('wavetable.editor.processes.removeBelow');
    case 'zeroPhasesBelow':
      return t('wavetable.editor.processes.zeroPhasesBelow');
    case 'halveFrames':
      return t('wavetable.editor.processes.halveFrames');
    case 'doubleFrames':
      return t('wavetable.editor.processes.doubleFrames');
    case 'pulseWidth':
      return t('wavetable.editor.processes.pulseWidth');
    case 'copySpectrum':
      return t('wavetable.editor.processes.copySpectrum');
    case 'copyPhases':
      return t('wavetable.editor.processes.copyPhases');
    case 'blurPartials':
      return t('wavetable.editor.processes.blurPartials');
    case 'blurFrames':
      return t('wavetable.editor.processes.blurFrames');
    case 'blurPhases':
      return t('wavetable.editor.processes.blurPhases');
    default:
      return t('wavetable.editor.processes.blurPhaseFrames');
  }
}

/** ⛔ A process's command from its kind and its one number. */
export function processOf(kind: ProcessKind, amount: number): ProcessBy {
  const whole = Math.max(0, Math.round(amount));
  switch (kind) {
    case 'fadeEdges':
    case 'smoothWrap':
      return { kind, width: Math.max(0, Math.min(1, amount / 100)) };
    case 'lowPass':
      return { kind, keep: whole };
    case 'reduceRate':
      return { kind, factor: Math.max(1, whole) };
    case 'removeBelow':
    case 'zeroPhasesBelow':
      return { kind, harmonic: whole };
    case 'pulseWidth':
      return { kind, frames: Math.max(1, whole) };
    case 'copySpectrum':
    case 'copyPhases':
      return { kind, from: Math.max(0, whole - 1) };
    case 'blurPartials':
    case 'blurFrames':
    case 'blurPhases':
    case 'blurPhaseFrames':
      return { kind, radius: Math.max(1, whole) };
    default:
      return { kind };
  }
}

/** Whether a process takes a number, and its range. */
function amountOf(
  kind: ProcessKind,
): { readonly min: number; readonly max: number; readonly start: number } | null {
  switch (kind) {
    case 'fadeEdges':
    case 'smoothWrap':
      return { min: 0, max: 100, start: 10 };
    case 'lowPass':
      return { min: 1, max: 1023, start: 32 };
    case 'reduceRate':
      return { min: 1, max: 64, start: 4 };
    case 'removeBelow':
    case 'zeroPhasesBelow':
      return { min: 1, max: 1023, start: 4 };
    case 'pulseWidth':
      return { min: 1, max: 256, start: 32 };
    case 'copySpectrum':
    case 'copyPhases':
      return { min: 1, max: 256, start: 1 };
    case 'blurPartials':
    case 'blurFrames':
    case 'blurPhases':
    case 'blurPhaseFrames':
      return { min: 1, max: 64, start: 2 };
    default:
      return null;
  }
}

/** A line through `samples` across a box. */
function linePath(samples: readonly number[], width: number, height: number): string {
  if (samples.length < 2) return '';
  const middle = height / 2;
  return `M${samples
    .map(
      (value, at) =>
        `${((at / (samples.length - 1)) * width).toFixed(1)},${(middle - Math.max(-1, Math.min(1, value)) * (middle - 2)).toFixed(1)}`,
    )
    .join(' L')}`;
}

/** ⛔ A refusal in the producer's language: the editor's keys said, anything else as it came. */
export function useEditorError(): (error: string) => string {
  const { t } = useTranslation();
  // ⚠ One function a language: the editor's reader depends on it, and a new one each render
  // would open the editor again each render.
  return useCallback(
    (error: string) =>
      error.startsWith('wavetableEditor.') ? t(error, { defaultValue: error }) : error,
    [t],
  );
}

/** ⛔⛔ **The editor.** */
export function TableEditor({
  oscillator,
  onClose,
}: {
  readonly oscillator: number;
  readonly onClose: () => void;
}) {
  const { t } = useTranslation();
  const say = useEditorError();
  const { track, device } = useFace();
  const catalogue = useCatalogue();
  const [view, setView] = useState<TableEditorView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [kept, setKept] = useState<string | null>(null);
  const [tool, setTool] = useState<Tool>('draw');
  const [name, setName] = useState('');
  const frame = view?.frame ?? 0;
  const n = oscillator + 1;
  const panelId = `wt-editor-${String(n)}-tool`;

  /** ⛔ One answer from the editor: its view, or why not. */
  const answer = useCallback(
    async (command: string, args: Record<string, unknown>) => {
      const { value, error: refused } = await callBackendResult<TableEditorView | null>(command, {
        device,
        oscillator,
        ...args,
      });
      setError(refused === undefined ? null : say(refused));
      if (value !== undefined && value !== null) setView(value);
    },
    [device, oscillator, say],
  );

  useEffect(() => {
    void answer('wavetable_editor_open', { track, frame: 0 });
  }, [answer, track]);

  const run = (command: EditorCommand, at = frame) => {
    setKept(null);
    void answer('wavetable_editor_apply', { command, frame: at });
  };
  const show = (at: number) => void answer('wavetable_editor_show', { frame: at });

  const close = () => {
    void callBackendResult('wavetable_editor_close', { device, oscillator });
    onClose();
  };

  const save = async () => {
    const { value, error: refused } = await callBackendResult<ParamChanged>(
      'wavetable_editor_save',
      {
        track,
        device,
        oscillator,
        name: name.trim() === '' ? t('wavetable.editor.defaultName', { n }) : name,
      },
    );
    setError(refused === undefined ? null : say(refused));
    if (value !== undefined) {
      landParamChanged(device, value);
      setKept(t('wavetable.editor.kept'));
    }
  };

  const keys = new Set(view?.keys ?? []);
  const isKey = keys.has(frame);

  return (
    <section
      className="wavelyne-wt-editor"
      role="region"
      aria-label={t('wavetable.editor.label', { n })}
      data-testid={`wt-editor-${String(n)}`}
    >
      <PanelHeader
        title={t('wavetable.editor.title', { n })}
        actions={
          <>
            <IconButton
              glyph="undo"
              label={t('wavetable.editor.undo')}
              testId="wt-editor-undo"
              disabled={view?.canUndo !== true}
              onClick={() => run({ op: 'undo' })}
            />
            <IconButton
              glyph="refresh"
              label={t('wavetable.editor.redo')}
              testId="wt-editor-redo"
              disabled={view?.canRedo !== true}
              onClick={() => run({ op: 'redo' })}
            />
            <IconButton
              glyph="cancel"
              label={t('wavetable.editor.close')}
              testId="wt-editor-close"
              onClick={close}
            />
          </>
        }
      >
        <Tabs
          label={t('wavetable.editor.toolsLabel')}
          value={tool}
          onChange={setTool}
          testId="wt-editor-tools"
          tabs={(
            [
              ['draw', t('wavetable.editor.draw')],
              ['formula', t('wavetable.editor.formula')],
              ['harmonics', t('wavetable.editor.harmonics')],
              ['morph', t('wavetable.editor.morph')],
              ['process', t('wavetable.editor.process')],
              ['import', t('wavetable.editor.import')],
            ] as const
          ).map(([value, label]) => ({ value, label, panelId, id: `${panelId}-${value}` }))}
        />
      </PanelHeader>

      <FrameStrip view={view} onShow={show} />

      <div
        className="wavelyne-wt-editor-frame-actions"
        role="group"
        aria-label={t('wavetable.editor.frameActions')}
      >
        <IconToggle
          glyph="marker"
          size="sm"
          label={t('wavetable.editor.keyframe')}
          testId="wt-editor-key"
          on={isKey}
          onChange={(key) => run({ op: 'setKey', frame, key })}
        />
        <IconButton
          glyph="add"
          size="sm"
          label={t('wavetable.editor.insert')}
          testId="wt-editor-insert"
          onClick={() => run({ op: 'insertFrame', at: frame + 1 }, frame + 1)}
        />
        <IconButton
          glyph="copy"
          size="sm"
          label={t('wavetable.editor.duplicate')}
          testId="wt-editor-duplicate"
          onClick={() => run({ op: 'duplicateFrame', frame }, frame + 1)}
        />
        <IconButton
          glyph="trash"
          size="sm"
          label={t('wavetable.editor.remove')}
          testId="wt-editor-remove"
          disabled={(view?.frames ?? 0) <= 1}
          onClick={() => run({ op: 'removeFrame', frame }, Math.max(0, frame - 1))}
        />
        <IconButton
          glyph="savePreset"
          size="sm"
          label={t('wavetable.editor.copyFrame')}
          testId="wt-editor-copy"
          onClick={() => run({ op: 'copyFrame', frame })}
        />
        <IconButton
          glyph="place"
          size="sm"
          label={t('wavetable.editor.pasteFrame')}
          testId="wt-editor-paste"
          onClick={() => run({ op: 'pasteFrame', frame })}
        />
        <IconButton
          glyph="reverse"
          size="sm"
          label={t('wavetable.editor.reverseTable')}
          testId="wt-editor-reverse"
          onClick={() => run({ op: 'reverseTable' })}
        />
        <IconButton
          glyph="reroll"
          size="sm"
          label={t('wavetable.editor.shuffle')}
          testId="wt-editor-shuffle"
          onClick={() => run({ op: 'shuffleFrames', seed: Date.now() % 1_000_000 })}
        />
        <Dropdown
          label={t('wavetable.editor.sort')}
          testId="wt-editor-sort"
          value=""
          options={[
            { value: '', label: t('wavetable.editor.sortBy'), disabled: true },
            { value: 'brightness', label: t('wavetable.editor.byBrightness') },
            { value: 'loudness', label: t('wavetable.editor.byLoudness') },
            { value: 'fundamental', label: t('wavetable.editor.byFundamental') },
            { value: 'richness', label: t('wavetable.editor.byRichness') },
          ]}
          onChange={(by) => run({ op: 'sortFrames', by: by as SortBy })}
        />
      </div>

      <div
        id={panelId}
        role="tabpanel"
        className="wavelyne-wt-editor-tool"
        data-testid={`wt-editor-${tool}`}
      >
        {tool === 'draw' && <DrawTool view={view} frame={frame} run={run} />}
        {tool === 'formula' && (
          <FormulaTool
            frame={frame}
            run={run}
            formulas={catalogue?.formulas ?? []}
            held={view?.formula ?? null}
          />
        )}
        {tool === 'harmonics' && <HarmonicsTool view={view} frame={frame} run={run} />}
        {tool === 'morph' && <MorphTool frames={view?.frames ?? 0} run={run} />}
        {tool === 'process' && <ProcessTool frame={frame} run={run} />}
        {tool === 'import' && (
          <ImportTool
            onAudio={(method) => void answer('wavetable_editor_audio', { method })}
            onImage={(spectrum) => void answer('wavetable_editor_image', { spectrum })}
            onNew={(frames) => run({ op: 'new', frames }, 0)}
          />
        )}
      </div>

      {error !== null && (
        <p className="wavelyne-field-warning" role="alert" data-testid="wt-editor-error">
          {error}
        </p>
      )}
      {kept !== null && (
        <p className="wavelyne-wt-note" role="status" data-testid="wt-editor-kept">
          {kept}
        </p>
      )}
      <div className="wavelyne-wt-editor-foot">
        <label className="wavelyne-wt-editor-name">
          <span className="wavelyne-kit-eng">{t('wavetable.editor.name')}</span>
          <input
            type="text"
            className="wavelyne-wt-editor-input"
            value={name}
            maxLength={48}
            placeholder={t('wavetable.editor.defaultName', { n })}
            data-testid="wt-editor-name"
            onChange={(event) => setName(event.target.value)}
          />
        </label>
        <HardButton
          primary
          data-testid="wt-editor-use"
          disabled={view === null}
          onClick={() => void save()}
        >
          {t('wavetable.editor.use')}
        </HardButton>
      </div>
    </section>
  );
}

/** ⛔ The frames along a strip: each its own line; the chosen one marked; keyframes diamonds. */
function FrameStrip({
  view,
  onShow,
}: {
  readonly view: TableEditorView | null;
  readonly onShow: (frame: number) => void;
}) {
  const { t } = useTranslation();
  if (view === null) return null;
  const points = view.frames > 0 ? view.strip.length / view.frames : 0;
  const keys = new Set(view.keys);
  return (
    <ol
      className="wavelyne-wt-strip"
      aria-label={t('wavetable.editor.frames')}
      data-testid="wt-editor-strip"
    >
      {Array.from({ length: view.frames }, (_, at) => (
        <li key={at}>
          <button
            type="button"
            className="wavelyne-wt-strip-frame"
            aria-current={at === view.frame ? 'true' : undefined}
            aria-label={t('wavetable.editor.frameN', { n: at + 1 })}
            data-key={keys.has(at) ? 'true' : undefined}
            data-testid={`wt-editor-frame-${String(at + 1)}`}
            onClick={() => onShow(at)}
          >
            <svg viewBox={`0 0 ${String(THUMB_WIDTH)} ${String(THUMB_HEIGHT)}`} aria-hidden="true">
              <path
                className="wavelyne-wt-strip-line"
                d={linePath(
                  view.strip.slice(at * points, (at + 1) * points),
                  THUMB_WIDTH,
                  THUMB_HEIGHT,
                )}
              />
              {keys.has(at) && (
                <path className="wavelyne-wt-strip-key" d="M4,2 L7,5 L4,8 L1,5 Z" />
              )}
            </svg>
          </button>
        </li>
      ))}
    </ol>
  );
}

/** ⛔ Freehand drawing, or a tool painted across a span. */
function DrawTool({
  view,
  frame,
  run,
}: {
  readonly view: TableEditorView | null;
  readonly frame: number;
  readonly run: (command: EditorCommand) => void;
}) {
  const { t } = useTranslation();
  const [how, setHow] = useState<'freehand' | 'tool'>('freehand');
  const [paint, setPaint] = useState<ToolBy>('sine');
  const [height, setHeight] = useState(100);
  const [grid, setGrid] = useState('0');
  const [mirror, setMirror] = useState<MirrorBy>('none');
  const stroke = useRef<[number, number][]>([]);
  const [drawn, setDrawn] = useState<string>('');
  const at = (event: PointerEvent<SVGSVGElement>): [number, number] => {
    const box = event.currentTarget.getBoundingClientRect();
    const x = box.width > 0 ? (event.clientX - box.left) / box.width : 0;
    const y = box.height > 0 ? 1 - ((event.clientY - box.top) / box.height) * 2 : 0;
    return [Math.max(0, Math.min(1, x)), Math.max(-1, Math.min(1, y))];
  };
  const onDown = (event: PointerEvent<SVGSVGElement>) => {
    if (event.button !== 0 || view === null) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    stroke.current = [at(event)];
    setDrawn('');
  };
  const onMove = (event: PointerEvent<SVGSVGElement>) => {
    if (stroke.current.length === 0) return;
    stroke.current.push(at(event));
    setDrawn(
      `M${stroke.current
        .map(
          ([x, y]) => `${(x * DRAW_WIDTH).toFixed(1)},${(((1 - y) / 2) * DRAW_HEIGHT).toFixed(1)}`,
        )
        .join(' L')}`,
    );
  };
  const onUp = () => {
    const points = stroke.current;
    stroke.current = [];
    setDrawn('');
    if (points.length === 0 || view === null) return;
    if (how === 'freehand') {
      run({ op: 'freehand', frame, samples: strokeOver(view.samples, points) });
      return;
    }
    const xs = points.map(([x]) => x);
    const columns = Number(grid);
    run({
      op: 'paint',
      frame,
      from: Math.min(...xs),
      to: Math.max(...xs),
      tool: paint,
      height: height / 100,
      ...(columns > 0 ? { grid: [columns, columns] as const } : {}),
      mirror,
      seed: Date.now() % 1_000_000,
    });
  };
  return (
    <div className="wavelyne-wt-draw">
      <div className="wavelyne-wt-controls">
        <Segmented
          label={t('wavetable.editor.drawHow')}
          showLabel
          testId="wt-editor-draw-how"
          value={how}
          options={[
            { value: 'freehand', label: t('wavetable.editor.freehand') },
            { value: 'tool', label: t('wavetable.editor.paintTool') },
          ]}
          onChange={setHow}
        />
        {how === 'tool' && (
          <>
            <Dropdown
              label={t('wavetable.editor.shape')}
              testId="wt-editor-paint-shape"
              value={paint}
              options={(
                [
                  ['flat', t('wavetable.editor.paint.flat')],
                  ['sine', t('wavetable.editor.paint.sine')],
                  ['halfSine', t('wavetable.editor.paint.halfSine')],
                  ['quarterRise', t('wavetable.editor.paint.quarterRise')],
                  ['quarterFall', t('wavetable.editor.paint.quarterFall')],
                  ['slopeUp', t('wavetable.editor.paint.slopeUp')],
                  ['slopeDown', t('wavetable.editor.paint.slopeDown')],
                  ['noise', t('wavetable.editor.paint.noise')],
                ] as const
              ).map(([value, label]) => ({ value, label }))}
              onChange={setPaint}
            />
            <NumberField
              label={t('wavetable.editor.height')}
              value={height}
              min={-100}
              max={100}
              unit="%"
              width="6em"
              onCommit={setHeight}
            />
            <Dropdown
              label={t('wavetable.editor.grid')}
              testId="wt-editor-grid"
              value={grid}
              options={[
                { value: '0', label: t('wavetable.editor.noGrid') },
                ...[4, 8, 16, 32].map((cells) => ({ value: String(cells), label: String(cells) })),
              ]}
              onChange={setGrid}
            />
            <Segmented
              label={t('wavetable.editor.mirror')}
              showLabel
              value={mirror}
              options={[
                { value: 'none', label: t('wavetable.editor.asDrawn') },
                { value: 'mirrored', label: t('wavetable.editor.mirrored') },
                { value: 'inverted', label: t('wavetable.editor.inverted') },
              ]}
              onChange={setMirror}
            />
          </>
        )}
      </div>
      <svg
        className="wavelyne-wt-draw-pad"
        viewBox={`0 0 ${String(DRAW_WIDTH)} ${String(DRAW_HEIGHT)}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={t('wavetable.editor.drawLabel', { n: frame + 1 })}
        data-testid="wt-editor-pad"
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
        onPointerCancel={onUp}
      >
        <line
          className="wavelyne-wt-view-zero"
          x1={0}
          x2={DRAW_WIDTH}
          y1={DRAW_HEIGHT / 2}
          y2={DRAW_HEIGHT / 2}
        />
        {view !== null && (
          <path
            className="wavelyne-wt-view-line"
            data-lit="true"
            d={linePath(view.samples, DRAW_WIDTH, DRAW_HEIGHT)}
          />
        )}
        {drawn !== '' && <path className="wavelyne-wt-draw-stroke" d={drawn} />}
      </svg>
    </div>
  );
}

/** ⛔ A formula over a frame or the whole table. */
function FormulaTool({
  frame,
  run,
  formulas,
  held,
}: {
  readonly frame: number;
  readonly run: (command: EditorCommand) => void;
  readonly formulas: readonly FormulaEntry[];
  readonly held: string | null;
}) {
  const { t } = useTranslation();
  const [text, setText] = useState(held ?? 'sin(2*pi*x)');
  const [harmonics, setHarmonics] = useState(false);
  const [whole, setWhole] = useState(true);
  return (
    <div className="wavelyne-wt-formula">
      <label className="wavelyne-wt-editor-name">
        <span className="wavelyne-kit-eng">{t('wavetable.editor.expression')}</span>
        <input
          type="text"
          className="wavelyne-wt-editor-input wavelyne-wt-formula-input"
          spellCheck={false}
          value={text}
          maxLength={1000}
          data-testid="wt-editor-formula-text"
          onChange={(event) => setText(event.target.value)}
        />
      </label>
      <div className="wavelyne-wt-controls">
        <Dropdown
          label={t('wavetable.editor.startFrom')}
          testId="wt-editor-formula-factory"
          value=""
          options={[
            { value: '', label: t('wavetable.editor.chooseFormula'), disabled: true },
            ...formulas.map((formula, at) => ({ value: String(at), label: formula.name })),
          ]}
          onChange={(at) => {
            const chosen = formulas[Number(at)];
            if (chosen !== undefined) {
              setText(chosen.text);
              setHarmonics(chosen.harmonics);
            }
          }}
        />
        <Segmented
          label={t('wavetable.editor.domain')}
          showLabel
          testId="wt-editor-formula-domain"
          value={harmonics ? 'harmonics' : 'samples'}
          options={[
            { value: 'samples', label: t('wavetable.editor.samples') },
            { value: 'harmonics', label: t('wavetable.editor.inHarmonics') },
          ]}
          onChange={(value) => setHarmonics(value === 'harmonics')}
        />
        <Segmented
          label={t('wavetable.editor.over')}
          showLabel
          testId="wt-editor-formula-over"
          value={whole ? 'table' : 'frame'}
          options={[
            { value: 'frame', label: t('wavetable.editor.thisFrame') },
            { value: 'table', label: t('wavetable.editor.wholeTable') },
          ]}
          onChange={(value) => setWhole(value === 'table')}
        />
        <IconButton
          glyph="confirm"
          label={t('wavetable.editor.applyFormula')}
          testId="wt-editor-formula-apply"
          disabled={text.trim() === ''}
          onClick={() => run({ op: 'formula', text, harmonics, ...(whole ? {} : { frame }) })}
        />
      </div>
      <p className="wavelyne-wt-note">{t('wavetable.editor.formulaHelp')}</p>
    </div>
  );
}

/** ⛔ The frame's harmonics as bars, each dragged to its level. */
function HarmonicsTool({
  view,
  frame,
  run,
}: {
  readonly view: TableEditorView | null;
  readonly frame: number;
  readonly run: (command: EditorCommand) => void;
}) {
  const { t } = useTranslation();
  const [every, setEvery] = useState(false);
  const peak = Math.max(1e-6, ...(view?.magnitudes ?? [0]));
  const width = 512;
  const height = 160;
  const bar = width / BARS;
  const set = (event: PointerEvent<SVGSVGElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    if (box.width === 0 || box.height === 0) return;
    const harmonic = Math.floor(((event.clientX - box.left) / box.width) * BARS) + 1;
    const level = Math.max(0, Math.min(1, 1 - (event.clientY - box.top) / box.height));
    if (harmonic < 1 || harmonic > BARS) return;
    run({
      op: 'harmonics',
      ...(every ? {} : { frame }),
      edits: [{ harmonic, magnitude: level * Math.max(peak, 0.5) }],
    });
  };
  return (
    <div className="wavelyne-wt-harmonics">
      <Segmented
        label={t('wavetable.editor.over')}
        showLabel
        value={every ? 'table' : 'frame'}
        options={[
          { value: 'frame', label: t('wavetable.editor.thisFrame') },
          { value: 'table', label: t('wavetable.editor.everyFrame') },
        ]}
        onChange={(value) => setEvery(value === 'table')}
      />
      <svg
        className="wavelyne-wt-draw-pad"
        viewBox={`0 0 ${String(width)} ${String(height)}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={t('wavetable.editor.harmonicsLabel', { n: frame + 1 })}
        data-testid="wt-editor-bars"
        onPointerDown={(event) => {
          if (event.button === 0) set(event);
        }}
      >
        {(view?.magnitudes ?? []).slice(0, BARS).map((magnitude, at) => {
          const tall = (magnitude / Math.max(peak, 0.5)) * height;
          return (
            <rect
              key={at}
              className="wavelyne-wt-bar"
              x={at * bar + 1}
              y={height - tall}
              width={Math.max(1, bar - 2)}
              height={tall}
            />
          );
        })}
      </svg>
    </div>
  );
}

/** ⛔ Morphing between keyframes. */
function MorphTool({
  frames,
  run,
}: {
  readonly frames: number;
  readonly run: (command: EditorCommand) => void;
}) {
  const { t } = useTranslation();
  const [by, setBy] = useState<MorphBy>('spectral');
  const [spread, setSpread] = useState(Math.max(frames, 64));
  return (
    <div className="wavelyne-wt-controls">
      <Dropdown
        label={t('wavetable.editor.morphBy')}
        testId="wt-editor-morph-by"
        value={by}
        options={(
          [
            ['crossfade', t('wavetable.editor.morphs.crossfade')],
            ['spectral', t('wavetable.editor.morphs.spectral')],
            ['aligned', t('wavetable.editor.morphs.aligned')],
            ['magnitudes', t('wavetable.editor.morphs.magnitudes')],
            ['harmonic', t('wavetable.editor.morphs.harmonic')],
          ] as const
        ).map(([value, label]) => ({ value, label }))}
        onChange={setBy}
      />
      <IconButton
        glyph="glue"
        label={t('wavetable.editor.fillBetween')}
        testId="wt-editor-morph"
        onClick={() => run({ op: 'morph', by })}
      />
      <IconButton
        glyph="erase"
        label={t('wavetable.editor.keepKeys')}
        testId="wt-editor-unmorph"
        onClick={() => run({ op: 'removeMorph' })}
      />
      <NumberField
        label={t('wavetable.editor.spreadTo')}
        value={spread}
        min={2}
        max={256}
        width="6em"
        onCommit={setSpread}
      />
      <IconButton
        glyph="stretch"
        label={t('wavetable.editor.spreadKeys')}
        testId="wt-editor-spread"
        onClick={() => run({ op: 'spreadKeys', frames: spread })}
      />
    </div>
  );
}

/** ⛔ A process over a frame or every frame. */
function ProcessTool({
  frame,
  run,
}: {
  readonly frame: number;
  readonly run: (command: EditorCommand) => void;
}) {
  const { t } = useTranslation();
  const [kind, setKind] = useState<ProcessKind>('normaliseEach');
  const range = amountOf(kind);
  const [amount, setAmount] = useState(range?.start ?? 0);
  const [every, setEvery] = useState(true);
  useEffect(() => setAmount(amountOf(kind)?.start ?? 0), [kind]);
  return (
    <div className="wavelyne-wt-controls">
      <Dropdown
        label={t('wavetable.editor.process')}
        testId="wt-editor-process-kind"
        value={kind}
        options={PROCESSES.map((value) => ({
          value,
          label: processName(t, value),
        }))}
        onChange={setKind}
      />
      {range !== null && (
        <NumberField
          label={t('wavetable.editor.amount')}
          value={amount}
          min={range.min}
          max={range.max}
          width="6em"
          testId="wt-editor-process-amount"
          onCommit={setAmount}
        />
      )}
      <Segmented
        label={t('wavetable.editor.over')}
        showLabel
        value={every ? 'table' : 'frame'}
        options={[
          { value: 'frame', label: t('wavetable.editor.thisFrame') },
          { value: 'table', label: t('wavetable.editor.everyFrame') },
        ]}
        onChange={(value) => setEvery(value === 'table')}
      />
      <IconButton
        glyph="confirm"
        label={t('wavetable.editor.applyProcess')}
        testId="wt-editor-process-apply"
        onClick={() =>
          run({ op: 'process', process: processOf(kind, amount), ...(every ? {} : { frame }) })
        }
      />
    </div>
  );
}

/** ⛔ Audio or a picture into the table, through the system's dialog; or a new table. */
function ImportTool({
  onAudio,
  onImage,
  onNew,
}: {
  readonly onAudio: (method: ImportBy) => void;
  readonly onImage: (spectrum: boolean) => void;
  readonly onNew: (frames: number) => void;
}) {
  const { t } = useTranslation();
  const [method, setMethod] = useState<ImportBy['kind']>('cycles');
  const [size, setSize] = useState(2048);
  const [spectrum, setSpectrum] = useState(false);
  const [frames, setFrames] = useState(1);
  return (
    <div className="wavelyne-wt-import">
      <Group label={t('wavetable.editor.audio')}>
        <div className="wavelyne-wt-controls">
          <Dropdown
            label={t('wavetable.editor.cutBy')}
            testId="wt-editor-import-method"
            value={method}
            options={(
              [
                ['cycles', t('wavetable.editor.imports.cycles')],
                ['average', t('wavetable.editor.imports.average')],
                ['resynthesis', t('wavetable.editor.imports.resynthesis')],
                ['spectral', t('wavetable.editor.imports.spectral')],
                ['size', t('wavetable.editor.imports.size')],
                ['singleCycle', t('wavetable.editor.imports.singleCycle')],
              ] as const
            ).map(([value, label]) => ({ value, label }))}
            onChange={setMethod}
          />
          {method === 'size' && (
            <NumberField
              label={t('wavetable.editor.frameSize')}
              value={size}
              min={16}
              max={65_536}
              width="7em"
              onCommit={setSize}
            />
          )}
          <IconButton
            glyph="importAudio"
            label={t('wavetable.editor.importAudio')}
            testId="wt-editor-import-audio"
            onClick={() =>
              onAudio(method === 'size' ? { kind: 'size', samples: size } : { kind: method })
            }
          />
        </div>
      </Group>
      <Group label={t('wavetable.editor.picture')}>
        <div className="wavelyne-wt-controls">
          <Segmented
            label={t('wavetable.editor.readAs')}
            showLabel
            value={spectrum ? 'spectrum' : 'wave'}
            options={[
              { value: 'wave', label: t('wavetable.editor.asWaves') },
              { value: 'spectrum', label: t('wavetable.editor.asSpectra') },
            ]}
            onChange={(value) => setSpectrum(value === 'spectrum')}
          />
          <IconButton
            glyph="picker"
            label={t('wavetable.editor.importPicture')}
            testId="wt-editor-import-image"
            onClick={() => onImage(spectrum)}
          />
        </div>
      </Group>
      <Group label={t('wavetable.editor.newTable')}>
        <div className="wavelyne-wt-controls">
          <NumberField
            label={t('wavetable.editor.frameCount')}
            value={frames}
            min={1}
            max={256}
            width="6em"
            onCommit={setFrames}
          />
          <IconButton
            glyph="add"
            label={t('wavetable.editor.startNew')}
            testId="wt-editor-new"
            onClick={() => onNew(frames)}
          />
        </div>
      </Group>
    </div>
  );
}
