/**
 * ⛔⛔ **WAVELYNE RESONANCE'S FACE** — TASK-635 (Phase M12; TASK-631 and TASK-632's device). An
 * original layout in THE LAYOUT PASS's look (direction C, Hardware Modern), on the fleet knob,
 * both themes.
 *
 * - **Its head**: the mode (Smooth or Balance), its quality and how often it updates;
 * - **the display**: what went in as a field, what came out as a line, the deepest cut marked,
 *   and **the reduction** under it — the output less the input, point by point across 20 Hz–20
 *   kHz: a cut filled downward, a raise outlined upward. Over the spectrum, **the sensitivity
 *   curve** (dashed) with its nodes as handles: dragged, a node moves across and up; let go, the
 *   curve is written as one undo step (`resonance_set_curve`);
 * - **the strip**: the deepest cut and where (with its note), the largest raise and how much of
 *   the spectrum is raised (Balance), how far the brightness moved, the key, in and out;
 * - **the main knobs** of the mode in force, large;
 * - **the detail behind tabs**: the nodes (each node's shape, place, depth, width, slope, lean,
 *   listen), the shape of the detection, stereo, the side chain, and the output.
 *
 * ⛔ Every picture is a measurement (`flagview.rs`'s `resonance_view`); the sensitivity curve is
 * drawn by the device's own shapes (`resonance_curve`, `resonance_preview`), never redrawn here.
 */

import { useCallback, useEffect, useRef, useState, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';

import type { ParamChanged } from '../../../bindings/ParamChanged';
import type { ResonanceView } from '../../../bindings/ResonanceView';
import type { Sensitivity } from '../../../bindings/Sensitivity';
import type { SensitivityNode } from '../../../bindings/SensitivityNode';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { useLiveFace } from '../../../state/faces';
import { landParamChanged } from '../../../state/plugins';
import type { GlyphName } from '../../glyphs/geometry';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton, IconToggle } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { Display } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';
import { Tabs } from '../../kit/Tabs';
import { xOfHz } from '../liveReadings';
import { usePlotInks } from '../look/parts';
import { PlotInks } from '../look/Pictures';
import { whenOpenPanelFollows } from '../openPanel';

import type { FlagshipFaceProps } from './CompressorFaces';
import { MAIN_KNOB, useControls } from './controls';
import { FaceFull } from './FaceFull';
import {
  areaPath,
  dbAt,
  dbText,
  hzAt,
  hzNoteText,
  linePath,
  smoothArea,
  smoothLine,
  usePolled,
  yAt,
} from './live';

import './flagship.css';

/** The glyph of each of Resonance's switches. */
const RESONANCE_GLYPHS: Readonly<Record<string, GlyphName>> = {
  sidechain: 'send',
  listen: 'radar',
  delta: 'compare',
  bypass: 'pause',
};

/** The display's box. */
const W = 480;
const H = 180;
/** The reduction lane's box, and its reach: a raise to +12, a cut to −24 dB. */
const LANE_H = 64;
const LANE_TOP = 12;
const LANE_BOTTOM = -24;
/** The sensitivity curve's own scale on the display, dB. */
const SENS_TOP = 24;
const SENS_BOTTOM = -48;

/** The most nodes the curve holds (`curve::MAX_NODES`). */
const MAX_NODES = 8;

/** The shapes a node can take, as the device's block names them, in its order. */
const SHAPES = [
  'low_cut',
  'low_shelf',
  'high_shelf',
  'high_cut',
  'bell',
  'band_pass',
  'band_reject',
  'tilt',
] as const;

/** A fresh node: a bell at 3 kHz, a little keener there. */
function freshNode(): SensitivityNode {
  return {
    on: true,
    shape: 'bell',
    hz: 3_000,
    db: 6,
    q: 1,
    slope: 24,
    focus: 0,
    listen: 'off',
  };
}

/** The shapes' words, in the producer's language. */
function useShapeWords(): Record<string, string> {
  const { t } = useTranslation();
  return {
    low_cut: t('flagship.resonance.lowCut'),
    low_shelf: t('flagship.resonance.lowShelf'),
    high_shelf: t('flagship.resonance.highShelf'),
    high_cut: t('flagship.resonance.highCut'),
    bell: t('flagship.resonance.bell'),
    band_pass: t('flagship.resonance.bandPass'),
    band_reject: t('flagship.resonance.bandReject'),
    tilt: t('flagship.resonance.tilt'),
  };
}

/**
 * ⛔ **The curve this Resonance holds** — read as the face opens and whenever the open panel is
 * read again (an undo, a peer's edit); `preview` redraws it for nodes being dragged; `write`
 * keeps it (one undo step). Only the newest answer lands.
 */
function useSensitivity(track: string, device: string, say: (said: string | null) => void) {
  const [held, setHeld] = useState<Sensitivity | null>(null);
  const ticket = useRef(0);
  const read = useCallback(async () => {
    ticket.current += 1;
    const asked = ticket.current;
    const answer = await callBackend<Sensitivity>('resonance_curve', { track, device });
    if (asked === ticket.current && answer !== undefined) setHeld(answer);
  }, [track, device]);
  useEffect(() => {
    void read();
    return whenOpenPanelFollows(read);
  }, [read]);
  const preview = useCallback(async (nodes: readonly SensitivityNode[]) => {
    ticket.current += 1;
    const asked = ticket.current;
    const answer = await callBackend<Sensitivity>('resonance_preview', { nodes });
    if (asked === ticket.current && answer !== undefined) setHeld(answer);
  }, []);
  const write = useCallback(
    async (nodes: readonly SensitivityNode[]) => {
      const { value, error } = await callBackendResult<ParamChanged>('resonance_set_curve', {
        track,
        device,
        nodes,
      });
      if (value === undefined) {
        say(error ?? null);
        return;
      }
      say(null);
      landParamChanged(device, value);
      await read();
    },
    [track, device, read, say],
  );
  return { held, preview, write };
}

/** ⛔⛔ **Wavelyne Resonance's face.** */
export function ResonanceFace({ track, device, params, onParam }: FlagshipFaceProps) {
  const { t } = useTranslation();
  const controls = useControls(params, onParam, 'resonance', RESONANCE_GLYPHS);
  // ⚠ Shown, so the engine copies its sound for the view below.
  const live = useLiveFace(device, 0);
  const view = usePolled<ResonanceView>('resonance_view', { device });
  const [said, setSaid] = useState<string | null>(null);
  const { held, preview, write } = useSensitivity(track, device, setSaid);
  const [chosen, setChosen] = useState(0);
  const [dragging, setDragging] = useState<readonly SensitivityNode[] | null>(null);
  const [tab, setTab] = useState<'nodes' | 'shape' | 'stereo' | 'sidechain' | 'output'>('nodes');
  const words = useShapeWords();
  const balance = controls.value('mode') >= 0.5;
  const nodes = dragging ?? held?.nodes ?? [];
  const node = nodes[chosen];
  const readings = view?.readings ?? null;
  const spectra = view?.spectra ?? null;
  const panelId = `resonance-detail-${device}`;

  const level = (db: number) => yAt(db, 0, -96, H);
  // ⛔ TASK-679I: the display's inks, named once for this face.
  const inks = usePlotInks();
  const sens = (db: number) => yAt(db, SENS_TOP, SENS_BOTTOM, H);
  const lane = (db: number) => yAt(db, LANE_TOP, LANE_BOTTOM, LANE_H);
  const difference =
    spectra === null ? null : spectra.outputDb.map((out, at) => out - (spectra.inputDb[at] ?? out));

  /** A node changed, written as one step. */
  const change = (at: number, next: Partial<SensitivityNode>) => {
    const edited = nodes.map((each, index) => (index === at ? { ...each, ...next } : each));
    void write(edited);
  };

  const inBox = (event: PointerEvent<SVGElement>) => {
    const svg = event.currentTarget.ownerSVGElement ?? (event.currentTarget as SVGSVGElement);
    const box = svg.getBoundingClientRect();
    if (box.width === 0 || box.height === 0) return null;
    return {
      x: ((event.clientX - box.left) / box.width) * W,
      y: ((event.clientY - box.top) / box.height) * H,
    };
  };

  return (
    <div className="wavelyne-flag-face" data-testid="face-resonance">
      <FaceFull live={live} />
      <div className="wavelyne-flag-head">
        {controls.draw('mode')}
        {controls.draw('quality')}
        {controls.draw('update_rate', { dropdown: true })}
      </div>
      {(spectra !== null || held !== null) && (
        <div className="wavelyne-flag-screen">
          <div className="wavelyne-flag-window" data-size="wide">
            <svg
              className="wavelyne-flag-plot"
              data-size="tall"
              viewBox={`0 0 ${String(W)} ${String(H)}`}
              preserveAspectRatio="none"
              role="img"
              aria-label={t('flagship.resonance.spectrum')}
              data-testid="resonance-spectrum"
            >
              <PlotInks inks={inks} top={0} foot={H} />
              {[100, 1_000, 10_000].map((hz) => (
                <line
                  key={hz}
                  className="wavelyne-flag-grid"
                  x1={xOfHz(hz, W)}
                  x2={xOfHz(hz, W)}
                  y1={0}
                  y2={H}
                />
              ))}
              {spectra !== null && (
                <>
                  <path
                    className="wavelyne-flag-spectrum-in"
                    d={smoothArea(spectra.inputDb, W, level, H)}
                    data-testid="resonance-in"
                  />
                  <path
                    className="wavelyne-look-band-fill"
                    fill={`url(#${inks}-body)`}
                    d={smoothArea(spectra.outputDb, W, level, H)}
                    data-testid="resonance-out-fill"
                  />
                  <path
                    className="wavelyne-flag-spectrum-out"
                    d={smoothLine(spectra.outputDb, W, level)}
                    data-testid="resonance-out"
                  />
                  {spectra.keyDb !== null && (
                    <path
                      className="wavelyne-flag-spectrum-key"
                      d={smoothLine(spectra.keyDb, W, level)}
                      data-testid="resonance-key"
                    />
                  )}
                </>
              )}
              {readings !== null && readings.cutDb < -0.1 && readings.cutHz > 0 && (
                <line
                  className="wavelyne-flag-threshold"
                  data-testid="resonance-deepest"
                  x1={xOfHz(readings.cutHz, W)}
                  x2={xOfHz(readings.cutHz, W)}
                  y1={0}
                  y2={H}
                />
              )}
              {held !== null && (
                <path
                  className="wavelyne-flag-sensitivity"
                  d={linePath(held.curveDb, W, sens)}
                  data-testid="resonance-sensitivity"
                />
              )}
              {nodes.map((each, at) => (
                <g
                  key={at}
                  className="wavelyne-flag-handle"
                  role="button"
                  tabIndex={0}
                  aria-label={t('flagship.resonance.nodeAt', {
                    n: at + 1,
                    where: hzNoteText(each.hz),
                    db: each.db.toFixed(1),
                  })}
                  data-chosen={at === chosen ? 'true' : 'false'}
                  data-off={each.on ? 'false' : 'true'}
                  data-testid={`resonance-node-${String(at + 1)}`}
                  transform={`translate(${xOfHz(each.hz, W).toFixed(1)} ${sens(each.db).toFixed(1)})`}
                  onPointerDown={(event) => {
                    setChosen(at);
                    event.currentTarget.setPointerCapture(event.pointerId);
                    setDragging(nodes);
                  }}
                  onPointerMove={(event) => {
                    if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;
                    const point = inBox(event);
                    if (point === null || dragging === null) return;
                    const moved = dragging.map((one, index) =>
                      index === at
                        ? {
                            ...one,
                            hz: hzAt(point.x, W),
                            db: Math.round(dbAt(point.y, SENS_TOP, SENS_BOTTOM, H) * 2) / 2,
                          }
                        : one,
                    );
                    setDragging(moved);
                    void preview(moved);
                  }}
                  onPointerUp={(event) => {
                    event.currentTarget.releasePointerCapture(event.pointerId);
                    const done = dragging;
                    setDragging(null);
                    if (done !== null) void write(done);
                  }}
                  onKeyDown={(event) => {
                    // ⚠ The keys move it as the pointer does: across by a twelfth of an
                    // octave, up and down by half a decibel; each press one step kept.
                    const step = event.shiftKey ? 4 : 1;
                    let next: Partial<SensitivityNode> | null = null;
                    if (event.key === 'ArrowRight')
                      next = { hz: Math.min(20_000, each.hz * 2 ** (step / 12)) };
                    if (event.key === 'ArrowLeft')
                      next = { hz: Math.max(20, each.hz / 2 ** (step / 12)) };
                    if (event.key === 'ArrowUp')
                      next = { db: Math.min(SENS_TOP, each.db + step / 2) };
                    if (event.key === 'ArrowDown')
                      next = { db: Math.max(SENS_BOTTOM, each.db - step / 2) };
                    if (event.key === 'Enter' || event.key === ' ') setChosen(at);
                    if (next === null) return;
                    event.preventDefault();
                    setChosen(at);
                    change(at, next);
                  }}
                >
                  <circle r={9} />
                  <text textAnchor="middle" dy="0.35em">
                    {at + 1}
                  </text>
                </g>
              ))}
            </svg>
            {difference !== null && (
              <svg
                className="wavelyne-flag-plot"
                data-size="short"
                viewBox={`0 0 ${String(W)} ${String(LANE_H)}`}
                preserveAspectRatio="none"
                role="img"
                aria-label={t('flagship.resonance.reduction')}
                data-testid="resonance-reduction"
              >
                <line
                  className="wavelyne-flag-grid"
                  data-zero="true"
                  x1={0}
                  x2={W}
                  y1={lane(0)}
                  y2={lane(0)}
                />
                <path
                  className="wavelyne-flag-taken"
                  d={areaPath(
                    difference.map((db) => Math.min(0, db)),
                    W,
                    lane,
                    lane(0),
                  )}
                  data-testid="resonance-cut"
                />
                {balance && (
                  <path
                    className="wavelyne-flag-raised"
                    d={linePath(
                      difference.map((db) => Math.max(0, db)),
                      W,
                      lane,
                    )}
                    data-testid="resonance-raise"
                  />
                )}
              </svg>
            )}
            <p className="wavelyne-flag-caption" aria-hidden="true">
              <span>20 Hz</span>
              <span>{t('flagship.resonance.scale')}</span>
              <span>20 kHz</span>
            </p>
          </div>
        </div>
      )}
      <Display
        label={t('flagship.resonance.readouts')}
        testId="resonance-readouts"
        readouts={[
          {
            label: t('flagship.resonance.deepest'),
            value: readings === null ? '—' : dbText(readings.cutDb),
            testId: 'resonance-cut-db',
          },
          {
            label: t('flagship.resonance.where'),
            value: readings === null || readings.cutDb >= -0.1 ? '—' : hzNoteText(readings.cutHz),
            testId: 'resonance-cut-hz',
          },
          ...(balance
            ? [
                {
                  label: t('flagship.resonance.raise'),
                  value: readings === null ? '—' : dbText(readings.raiseDb),
                  testId: 'resonance-raise-db',
                },
                {
                  label: t('flagship.resonance.coverage'),
                  value:
                    readings === null
                      ? '—'
                      : `${readings.coverage >= 0 ? '+' : ''}${String(Math.round(readings.coverage * 100))} %`,
                  testId: 'resonance-coverage',
                },
              ]
            : []),
          {
            label: t('flagship.resonance.brightness'),
            value:
              readings === null
                ? '—'
                : `${readings.brightness >= 0 ? '+' : ''}${readings.brightness.toFixed(2)} Bark`,
            testId: 'resonance-brightness',
          },
          {
            label: t('flagship.keyLevel'),
            value: readings === null ? '—' : dbText(readings.keyDb),
            testId: 'resonance-key-level',
          },
          {
            label: t('flagship.in'),
            value: readings === null ? '—' : dbText(readings.inputDb),
            testId: 'resonance-in-level',
          },
          {
            label: t('flagship.out'),
            value: readings === null ? '—' : dbText(readings.outputDb),
            testId: 'resonance-out-level',
          },
        ]}
      />
      <div
        className="wavelyne-flag-row wavelyne-flag-main"
        role="group"
        aria-label={t('flagship.main')}
        data-testid="resonance-main"
      >
        {balance
          ? controls.drawAll(
              [
                'unmask',
                'subdue',
                'lift_share',
                'spectral_lean',
                'listening_level',
                'low_freq',
                'high_freq',
                'mix',
              ],
              { size: MAIN_KNOB },
            )
          : controls.drawAll(
              ['amount', 'precision', 'prominence', 'focus', 'attack', 'release', 'range', 'mix'],
              { size: MAIN_KNOB },
            )}
      </div>
      {said !== null && (
        <p className="wavelyne-flag-said" role="status" data-testid="resonance-said">
          {said}
        </p>
      )}
      <Tabs
        label={t('flagship.detail')}
        value={tab}
        onChange={setTab}
        testId="resonance-tabs"
        tabs={[
          { value: 'nodes', label: t('flagship.resonance.nodes'), panelId },
          { value: 'shape', label: t('flagship.resonance.detection'), panelId },
          { value: 'stereo', label: t('flagship.stereo'), panelId },
          { value: 'sidechain', label: t('flagship.sidechain'), panelId },
          { value: 'output', label: t('flagship.output'), panelId },
        ]}
      />
      <div
        id={panelId}
        role="tabpanel"
        className="wavelyne-flag-panel"
        data-testid="resonance-detail"
      >
        {tab === 'nodes' && (
          <>
            <div className="wavelyne-flag-row">
              {nodes.length > 0 && (
                <Dropdown
                  label={t('flagship.resonance.node')}
                  testId="resonance-which-node"
                  value={String(Math.min(chosen, nodes.length - 1))}
                  options={nodes.map((each, at) => ({
                    value: String(at),
                    label: t('flagship.resonance.nodeN', { n: at + 1 }),
                    detail: `${words[each.shape] ?? each.shape} · ${hzNoteText(each.hz)}`,
                  }))}
                  onChange={(next) => setChosen(Number(next))}
                />
              )}
              <IconButton
                glyph="add"
                label={t('flagship.resonance.addNode')}
                testId="resonance-add-node"
                disabled={held === null || nodes.length >= MAX_NODES}
                disabledReason={t('flagship.resonance.full')}
                onClick={() => {
                  setChosen(nodes.length);
                  void write([...nodes, freshNode()]);
                }}
              />
              <IconButton
                glyph="trash"
                label={t('flagship.resonance.removeNode')}
                testId="resonance-remove-node"
                disabled={node === undefined}
                onClick={() => {
                  setChosen(Math.max(0, chosen - 1));
                  void write(nodes.filter((_, at) => at !== chosen));
                }}
              />
            </div>
            {nodes.length === 0 && held !== null && (
              <p className="wavelyne-flag-note" data-testid="resonance-flat">
                {t('flagship.resonance.flat')}
              </p>
            )}
            {node !== undefined && (
              <div className="wavelyne-flag-row" data-testid="resonance-node-controls">
                <span className="wavelyne-flag-switch" data-on={node.on ? 'true' : 'false'}>
                  <IconToggle
                    glyph="confirm"
                    size="sm"
                    label={t('flagship.resonance.nodeOn')}
                    testId="resonance-node-on"
                    on={node.on}
                    onChange={(on) => change(chosen, { on })}
                  />
                  <span className="wavelyne-flag-switch-word" aria-hidden="true">
                    {t('flagship.resonance.nodeOn')}
                  </span>
                </span>
                <Dropdown
                  label={t('flagship.resonance.shape')}
                  testId="resonance-node-shape"
                  value={node.shape}
                  options={SHAPES.map((shape) => ({ value: shape, label: words[shape] ?? shape }))}
                  onChange={(shape) => change(chosen, { shape })}
                />
                <NumberField
                  label={t('flagship.resonance.frequency')}
                  testId="resonance-node-hz"
                  value={Math.round(node.hz)}
                  min={20}
                  max={20_000}
                  unit="Hz"
                  width="7em"
                  onCommit={(hz) => change(chosen, { hz })}
                />
                <NumberField
                  label={t('flagship.resonance.depth')}
                  testId="resonance-node-db"
                  value={node.db}
                  min={SENS_BOTTOM}
                  max={SENS_TOP}
                  step={0.5}
                  unit="dB"
                  width="6em"
                  onCommit={(db) => change(chosen, { db })}
                />
                <NumberField
                  label={t('flagship.resonance.width')}
                  testId="resonance-node-q"
                  value={node.q}
                  min={0.1}
                  max={18}
                  step={0.1}
                  unit="Q"
                  width="6em"
                  onCommit={(q) => change(chosen, { q })}
                />
                <Segmented
                  label={t('flagship.resonance.slope')}
                  showLabel
                  testId="resonance-node-slope"
                  value={String(node.slope)}
                  options={['12', '24', '36', '48'].map((slope) => ({
                    value: slope,
                    label: slope,
                  }))}
                  onChange={(slope) => change(chosen, { slope: Number(slope) })}
                />
                <NumberField
                  label={t('flagship.resonance.lean')}
                  testId="resonance-node-focus"
                  value={Math.round(node.focus * 100)}
                  min={-100}
                  max={100}
                  unit="%"
                  width="6em"
                  onCommit={(percent) => change(chosen, { focus: percent / 100 })}
                />
                <Segmented
                  label={t('flagship.resonance.listen')}
                  showLabel
                  testId="resonance-node-listen"
                  value={node.listen}
                  options={[
                    { value: 'off', label: t('flagship.resonance.listenOff') },
                    { value: 'removed', label: t('flagship.resonance.listenRemoved') },
                    { value: 'dry', label: t('flagship.resonance.listenDry') },
                  ]}
                  onChange={(listen) => change(chosen, { listen })}
                />
              </div>
            )}
          </>
        )}
        {tab === 'shape' && (
          <div className="wavelyne-flag-row">
            {controls.drawAll(['character', 'precision_tilt', 'attack_tilt', 'release_tilt'])}
          </div>
        )}
        {tab === 'stereo' && (
          <div className="wavelyne-flag-row">
            {controls.drawAll(['processing', 'stereo_link', 'stereo_lean'])}
          </div>
        )}
        {tab === 'sidechain' && (
          <div className="wavelyne-flag-row">{controls.drawAll(['sidechain', 'listen'])}</div>
        )}
        {tab === 'output' && (
          <div className="wavelyne-flag-row">
            {controls.drawAll(['input', 'makeup', 'output', 'delta', 'bypass'])}
          </div>
        )}
      </div>
    </div>
  );
}
