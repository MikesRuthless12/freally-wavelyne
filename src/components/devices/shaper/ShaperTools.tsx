/**
 * ⛔⛔ **THE CURVE EDITOR'S TOOLS** — TASK-654, as THE LAYOUT PASS draws a toolbar: icons in caps,
 * each named in its tooltip, groups split by rules (`MASTER.md` § 3, rules 2, 3 and 5).
 *
 * - **Draw**: what a press does (move points, select a stretch, the three pens), the grid and its
 *   snap, and how often a pen repeats.
 * - **Shape**: each one of the device's own edits (`shaper_curve_edit`) — flipped, doubled and
 *   tripled, nudged, moved to the grid, taller and flatter, filling the graph, eased, the jumps
 *   softened, thinned and randomised.
 * - **The point** chosen: its segment's shape, its bend and its removal.
 * - **The selection**: moved, raised, made taller or flatter, tilted.
 * - **The curve**: copied, pasted, given back to the band below or the default, read off the
 *   previewed recording; and undo and redo — every edit above is one step.
 */

import { useTranslation } from 'react-i18next';

import type { ShaperEdit } from '../../../bindings/ShaperEdit';
import type { ShaperPoint } from '../../../bindings/ShaperPoint';
import type { ShaperSegment } from '../../../bindings/ShaperSegment';
import type { ShaperTransform } from '../../../bindings/ShaperTransform';
import { Knob } from '../../controls/Knob';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton, IconToggle } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { Group, VRule } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';
import type { EditorMode, Span } from './CurveEditor';
import { GRIDS, SEGMENTS } from './curveMath';
import { ShaperIcon } from './icons';
import { QUICK_SHAPE_IDS, type QuickShape } from './shapes';

interface Props {
  readonly mode: EditorMode;
  readonly onMode: (mode: EditorMode) => void;
  readonly grid: number;
  readonly onGrid: (grid: number) => void;
  readonly snap: boolean;
  readonly onSnap: (snap: boolean) => void;
  readonly repeats: number;
  readonly onRepeats: (repeats: number) => void;
  /** The device's own edits, on the shown curve. */
  readonly onTool: (edit: ShaperEdit) => void;
  /** The point chosen, and where it is in the curve. */
  readonly point: ShaperPoint | null;
  readonly pointIndex: number | null;
  readonly onSegment: (segment: ShaperSegment) => void;
  readonly onTension: (tension: number) => void;
  readonly onRemovePoint: () => void;
  readonly canRemovePoint: boolean;
  readonly selection: Span | null;
  readonly onTransform: (transform: ShaperTransform) => void;
  readonly onClearSelection: () => void;
  /** ⛔ A quick shape put on the shown curve. */
  readonly onQuickShape: (shape: QuickShape) => void;
  readonly onCopy: () => void;
  readonly onPaste: () => void;
  readonly canPaste: boolean;
  /** Gives the curve back: to the band below, the kind's default, or (a slot) empties it. */
  readonly onClear: () => void;
  readonly canClear: boolean;
  readonly clearLabel: string;
  readonly onFromRecording: () => void;
  readonly hasRecording: boolean;
  readonly onUndo: () => void;
  readonly onRedo: () => void;
  readonly canUndo: boolean;
  readonly canRedo: boolean;
}

/** ⛔ A seed for the randomiser: the edit itself is the same for the same seed on every machine. */
function freshSeed(): number {
  return Math.floor(Math.random() * 0xffff_ffff);
}

export function ShaperTools(props: Props) {
  const { t } = useTranslation();
  const { mode, grid, snap, repeats, point, pointIndex, selection, onTool, onTransform } = props;
  const pen = mode === 'line' || mode === 'arc' || mode === 'sCurve';
  const step = 1 / Math.max(1, grid);
  const mid = selection === null ? 0.5 : (selection.from + selection.to) / 2;
  return (
    <div className="wavelyne-shaper-tools" data-testid="shaper-tools">
      <div
        className="wavelyne-shaper-toolrow"
        role="toolbar"
        aria-label={t('shaperFace.tools.draw')}
      >
        <Segmented
          label={t('shaperFace.tools.mode')}
          testId="shaper-mode"
          value={mode}
          onChange={props.onMode}
          options={[
            { value: 'edit', label: t('shaperFace.tools.edit'), glyph: 'pencil' },
            { value: 'select', label: t('shaperFace.tools.select'), glyph: 'select' },
            {
              value: 'line',
              label: t('shaperFace.tools.linePen'),
              icon: <ShaperIcon name="linePen" size={16} />,
            },
            {
              value: 'arc',
              label: t('shaperFace.tools.arcPen'),
              icon: <ShaperIcon name="arcPen" size={16} />,
            },
            {
              value: 'sCurve',
              label: t('shaperFace.tools.sPen'),
              icon: <ShaperIcon name="sPen" size={16} />,
            },
          ]}
        />
        {pen ? (
          <NumberField
            label={t('shaperFace.tools.repeats')}
            value={repeats}
            min={1}
            max={16}
            onCommit={props.onRepeats}
            width="4em"
            testId="shaper-repeats"
          />
        ) : null}
        <VRule />
        <Dropdown
          label={t('shaperFace.tools.grid')}
          testId="shaper-grid"
          value={String(grid)}
          options={GRIDS.map((lines) => ({ value: String(lines), label: String(lines) }))}
          onChange={(next) => {
            props.onGrid(Number(next));
          }}
        />
        <IconToggle
          icon={<ShaperIcon name="snap" />}
          label={t('shaperFace.tools.snap')}
          on={snap}
          onChange={props.onSnap}
          testId="shaper-snap"
        />
        <VRule />
        <IconButton
          glyph="undo"
          label={t('shaperFace.tools.undo')}
          disabled={!props.canUndo}
          onClick={props.onUndo}
          testId="shaper-undo"
        />
        <IconButton
          icon={<ShaperIcon name="redo" />}
          label={t('shaperFace.tools.redo')}
          disabled={!props.canRedo}
          onClick={props.onRedo}
          testId="shaper-redo"
        />
      </div>
      <div
        className="wavelyne-shaper-toolrow"
        role="toolbar"
        aria-label={t('shaperFace.tools.shape')}
      >
        <IconButton
          glyph="invert"
          label={t('shaperFace.tools.flipLevel')}
          onClick={() => {
            onTool({ tool: 'flipLevel' });
          }}
          testId="shaper-tool-flip-level"
        />
        <IconButton
          glyph="reverse"
          label={t('shaperFace.tools.flipTime')}
          onClick={() => {
            onTool({ tool: 'flipTime' });
          }}
          testId="shaper-tool-flip-time"
        />
        <IconButton
          glyph="repeat"
          label={t('shaperFace.tools.double')}
          onClick={() => {
            onTool({ tool: 'repeat', times: 2 });
          }}
          testId="shaper-tool-double"
        />
        <IconButton
          icon={<ShaperIcon name="triple" />}
          label={t('shaperFace.tools.triple')}
          onClick={() => {
            onTool({ tool: 'repeat', times: 3 });
          }}
          testId="shaper-tool-triple"
        />
        <IconButton
          glyph="nudgeEarlier"
          label={t('shaperFace.tools.nudgeEarlier')}
          onClick={() => {
            onTool({ tool: 'shift', dx: -step });
          }}
          testId="shaper-tool-earlier"
        />
        <IconButton
          glyph="nudgeLater"
          label={t('shaperFace.tools.nudgeLater')}
          onClick={() => {
            onTool({ tool: 'shift', dx: step });
          }}
          testId="shaper-tool-later"
        />
        <IconButton
          glyph="quantize"
          label={t('shaperFace.tools.quantise')}
          onClick={() => {
            onTool({ tool: 'quantise', grid });
          }}
          testId="shaper-tool-quantise"
        />
        <VRule />
        <IconButton
          icon={<ShaperIcon name="taller" />}
          label={t('shaperFace.tools.taller')}
          onClick={() => {
            onTool({ tool: 'scale', factor: 1.25, about: 0.5 });
          }}
          testId="shaper-tool-taller"
        />
        <IconButton
          icon={<ShaperIcon name="flatter" />}
          label={t('shaperFace.tools.flatter')}
          onClick={() => {
            onTool({ tool: 'scale', factor: 0.8, about: 0.5 });
          }}
          testId="shaper-tool-flatter"
        />
        <IconButton
          icon={<ShaperIcon name="fill" />}
          label={t('shaperFace.tools.normalise')}
          onClick={() => {
            onTool({ tool: 'normalise' });
          }}
          testId="shaper-tool-normalise"
        />
        <IconButton
          icon={<ShaperIcon name="ease" />}
          label={t('shaperFace.tools.smooth')}
          onClick={() => {
            onTool({ tool: 'smooth' });
          }}
          testId="shaper-tool-smooth"
        />
        <IconButton
          icon={<ShaperIcon name="soften" />}
          label={t('shaperFace.tools.soften')}
          onClick={() => {
            onTool({ tool: 'soften', width: step / 2 });
          }}
          testId="shaper-tool-soften"
        />
        <IconButton
          glyph="stepLess"
          label={t('shaperFace.tools.thin')}
          onClick={() => {
            onTool({ tool: 'thin', tolerance: 0.02 });
          }}
          testId="shaper-tool-thin"
        />
        <IconButton
          glyph="reroll"
          label={t('shaperFace.tools.randomise')}
          onClick={() => {
            onTool({ tool: 'randomise', seed: freshSeed(), amount: 0.15, heightsOnly: false });
          }}
          testId="shaper-tool-randomise"
        />
        <VRule />
        <Dropdown<QuickShape | ''>
          label={t('shaperFace.quick.label')}
          hideLabel
          testId="shaper-quick"
          value=""
          options={[
            { value: '', label: t('shaperFace.quick.start'), disabled: true },
            ...QUICK_SHAPE_IDS.map((shape) => ({
              value: shape,
              label: t(`shaperFace.shapes.${shape}`),
            })),
          ]}
          onChange={(shape) => {
            if (shape !== '') props.onQuickShape(shape);
          }}
        />
        <IconButton
          glyph="copy"
          label={t('shaperFace.tools.copy')}
          onClick={props.onCopy}
          testId="shaper-copy"
        />
        <IconButton
          glyph="place"
          label={t('shaperFace.tools.paste')}
          disabled={!props.canPaste}
          disabledReason={t('shaperFace.tools.nothingCopied')}
          onClick={props.onPaste}
          testId="shaper-paste"
        />
        <IconButton
          glyph="trash"
          label={props.clearLabel}
          disabled={!props.canClear}
          disabledReason={t('shaperFace.tools.nothingDrawn')}
          onClick={props.onClear}
          testId="shaper-clear"
        />
        <IconButton
          glyph="importAudio"
          label={t('shaperFace.tools.fromRecording')}
          disabled={!props.hasRecording}
          disabledReason={t('shaperFace.tools.noRecording')}
          onClick={props.onFromRecording}
          testId="shaper-from-recording"
        />
      </div>
      {point !== null && pointIndex !== null && mode === 'edit' ? (
        <Group label={t('shaperFace.tools.point', { n: pointIndex + 1 })} testId="shaper-point">
          <div className="wavelyne-shaper-toolrow">
            <Dropdown
              label={t('shaperFace.tools.segment')}
              testId="shaper-segment"
              value={point.segment}
              disabled={pointIndex === 0}
              disabledReason={t('shaperFace.tools.firstPoint')}
              options={SEGMENTS.map((segment) => ({
                value: segment,
                label: t(`shaperFace.segments.${segment}`),
              }))}
              onChange={props.onSegment}
            />
            <span className="wavelyne-shaper-knob">
              <span className="wavelyne-kit-eng wavelyne-shaper-knob-name" aria-hidden="true">
                {t('shaperFace.tools.tension')}
              </span>
              <Knob
                label={t('shaperFace.tools.tension')}
                value={point.tension}
                min={-1}
                max={1}
                defaultValue={0}
                step={0.01}
                format={(value) => value.toFixed(2)}
                onChange={props.onTension}
                testId="shaper-tension"
              />
            </span>
            <IconButton
              glyph="trash"
              label={t('shaperFace.tools.removePoint')}
              disabled={!props.canRemovePoint}
              disabledReason={t('shaperFace.tools.twoPoints')}
              onClick={props.onRemovePoint}
              testId="shaper-remove-point"
            />
          </div>
        </Group>
      ) : null}
      {selection !== null && mode === 'select' ? (
        <div
          className="wavelyne-shaper-toolrow"
          role="toolbar"
          aria-label={t('shaperFace.tools.selection')}
          data-testid="shaper-selection-tools"
        >
          <IconButton
            glyph="nudgeEarlier"
            label={t('shaperFace.tools.selectionEarlier')}
            onClick={() => {
              onTransform({ how: 'move', dx: -step, dy: 0 });
            }}
            testId="shaper-selection-earlier"
          />
          <IconButton
            glyph="nudgeLater"
            label={t('shaperFace.tools.selectionLater')}
            onClick={() => {
              onTransform({ how: 'move', dx: step, dy: 0 });
            }}
            testId="shaper-selection-later"
          />
          <IconButton
            icon={<ShaperIcon name="earlier" />}
            label={t('shaperFace.tools.selectionRaise')}
            onClick={() => {
              onTransform({ how: 'move', dx: 0, dy: 1 / 16 });
            }}
            testId="shaper-selection-raise"
          />
          <IconButton
            icon={<ShaperIcon name="later" />}
            label={t('shaperFace.tools.selectionLower')}
            onClick={() => {
              onTransform({ how: 'move', dx: 0, dy: -1 / 16 });
            }}
            testId="shaper-selection-lower"
          />
          <IconButton
            icon={<ShaperIcon name="taller" />}
            label={t('shaperFace.tools.selectionTaller')}
            onClick={() => {
              onTransform({ how: 'scale', sx: 1, sy: 1.25, aboutX: mid, aboutY: 0.5 });
            }}
            testId="shaper-selection-taller"
          />
          <IconButton
            icon={<ShaperIcon name="flatter" />}
            label={t('shaperFace.tools.selectionFlatter')}
            onClick={() => {
              onTransform({ how: 'scale', sx: 1, sy: 0.8, aboutX: mid, aboutY: 0.5 });
            }}
            testId="shaper-selection-flatter"
          />
          <IconButton
            icon={<ShaperIcon name="tiltUp" />}
            label={t('shaperFace.tools.tiltUp')}
            onClick={() => {
              onTransform({ how: 'skew', dy: 0.125, aboutX: selection.from });
            }}
            testId="shaper-selection-tilt-up"
          />
          <IconButton
            icon={<ShaperIcon name="tiltDown" />}
            label={t('shaperFace.tools.tiltDown')}
            onClick={() => {
              onTransform({ how: 'skew', dy: -0.125, aboutX: selection.from });
            }}
            testId="shaper-selection-tilt-down"
          />
          <IconButton
            glyph="cancel"
            label={t('shaperFace.tools.selectNone')}
            onClick={props.onClearSelection}
            testId="shaper-selection-none"
          />
        </div>
      ) : null}
    </div>
  );
}
