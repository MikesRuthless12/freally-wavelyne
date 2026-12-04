/**
 * ⛔⛔ **WAVELYNE EQ'S FACE** — TASK-635 (Phase M12; TASK-621's device). An original layout in
 * THE LAYOUT PASS's look (direction C, Hardware Modern), on the fleet knob, both themes.
 *
 * - **Its head**: the phase mode, its resolution and the character; the tools — edit, sketch or
 *   grab (one of three, a segmented switch), find the resonances, the piano, the analyser's
 *   input and key lines, and another EQ to compare against (its spectrum and the collisions) and
 *   match to.
 * - **The display**: the device's own curve (`curve_db_at`, the panel's), over what went in (a
 *   field), what came out (a line) and the key it hears (dashed), with **a handle for every band
 *   that is on** — dragged across and up for frequency and gain, the wheel or Page Up/Down for
 *   its Q, the arrow keys to move it, Delete to switch it off; **each dynamic band's movement
 *   now** as a bar from where it is set to where it is; the other EQ's spectrum (dotted) and
 *   **the collisions** where both stand close (D1: two level curves compared, nothing else); the
 *   piano under it. A double press where no band is places one there; in sketch mode a curve
 *   drawn is fitted with bands (D2); in grab mode a press takes the peak nearest it.
 * - **The band strip**: one band chosen at a time (a dropdown of all 24, each with what it is
 *   doing), its shape, frequency, gain and Q large, its slope, brickwall and place, and its
 *   dynamics (dynamic or spectral) with their own controls.
 * - **The detail behind tabs**: the output stage, the dynamics' shared controls and solo, and
 *   **the instance list** — every Wavelyne EQ in the project with its curve as a minimap
 *   (scaled to its own reach), searched by track, each one opened from here.
 *
 * ⛔ Every picture is a measurement (`flagview.rs`): the curve is the device's, the spectra are
 * the face bank's, the movement is the device's reading; nothing is drawn before it arrives.
 */

import {
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type PointerEvent,
  type ReactNode,
} from 'react';
import { useTranslation } from 'react-i18next';

import type { CurvePoint } from '../../../bindings/CurvePoint';
import type { EqInstance } from '../../../bindings/EqInstance';
import type { EqView } from '../../../bindings/EqView';
import type { ParamChanged } from '../../../bindings/ParamChanged';
import { callBackendResult } from '../../../lib/backend';
import { pitchName } from '../../../lib/notes';
import { useLiveFace } from '../../../state/faces';
import { revealDeviceRack } from '../../../state/layout';
import { selectStrip } from '../../../state/mixer';
import { landParamChanged, openDevicePanel, refreshRack } from '../../../state/plugins';
import type { GlyphName } from '../../glyphs/geometry';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton, IconToggle } from '../../kit/IconButton';
import { Group } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';
import { Tabs } from '../../kit/Tabs';
import { choiceLabels } from '../choices';
import { xOfHz } from '../liveReadings';
import { usePlotInks } from '../look/parts';
import { PlotInks } from '../look/Pictures';
import { SwingInk } from '../look/ShapePictures';

import type { FlagshipFaceProps } from './CompressorFaces';
import { MAIN_KNOB, useControls } from './controls';
import { FaceFull } from './FaceFull';
import { EQ_BANDS, H, RANGE, W, sketchCurve } from './eqGeometry';
import {
  dbAt,
  hzAt,
  hzNoteText,
  linePath,
  noteHz,
  smoothArea,
  smoothLine,
  usePolled,
  xAt,
  yAt,
} from './live';

import './flagship.css';

/** The spectrum's floor, dBFS. */
const FLOOR = -96;
/** The piano's lowest and highest keys (A0, C8). */
const PIANO_LOW = 21;
const PIANO_HIGH = 108;
/** ⚠ The shapes with a gain (the Shape control's indices): low shelf, bell, high shelf, tilts. */
const WITH_GAIN = new Set([1, 2, 3, 7, 8]);
/** How long the instance list waits between reads, ms. */
const INSTANCES_MS = 2_000;

/** The glyph of each of the EQ's switches. */
const EQ_GLYPHS: Readonly<Record<string, GlyphName>> = (() => {
  const glyphs: Record<string, GlyphName> = {
    auto_gain: 'loudness',
    detector_tilt: 'contrast',
    auto_release: 'refresh',
    delta: 'compare',
  };
  for (let band = 1; band <= EQ_BANDS; band += 1) {
    glyphs[`on${String(band)}`] = 'confirm';
    glyphs[`brickwall${String(band)}`] = 'stop';
    glyphs[`auto_threshold${String(band)}`] = 'follow';
  }
  return glyphs;
})();

type Mode = 'edit' | 'sketch' | 'grab';

const curveY = (db: number) => yAt(db, RANGE, -RANGE, H);
const levelY = (db: number) => yAt(db, 0, FLOOR, H);

/** ⛔ The piano under the analyser: every key from A0 to C8 where it falls on the axis. */
function Piano() {
  const keys: ReactNode[] = [];
  for (let midi = PIANO_LOW; midi <= PIANO_HIGH; midi += 1) {
    const from = xOfHz(noteHz(midi - 0.5), W);
    const to = xOfHz(noteHz(midi + 0.5), W);
    const black = [1, 3, 6, 8, 10].includes(midi % 12);
    keys.push(
      <rect
        key={midi}
        className="wavelyne-flag-piano-key"
        data-black={black ? 'true' : 'false'}
        x={from}
        width={Math.max(0.5, to - from - 0.5)}
        y={0}
        height={black ? 12 : 22}
      />,
    );
    if (midi % 12 === 0) {
      keys.push(
        <text key={`c${String(midi)}`} className="wavelyne-flag-piano-c" x={from + 1} y={21}>
          {pitchName(midi)}
        </text>,
      );
    }
  }
  return (
    <svg
      className="wavelyne-flag-piano"
      viewBox={`0 0 ${String(W)} 22`}
      preserveAspectRatio="none"
      aria-hidden="true"
      data-testid="eq-piano"
    >
      {keys}
    </svg>
  );
}

/** ⛔ One EQ of the instance list: its curve as a minimap, scaled to its own reach. */
function Minimap({ curve, label }: { readonly curve: readonly number[]; readonly label: string }) {
  const reach = Math.max(6, ...curve.map((db) => Math.abs(db)));
  return (
    <svg
      className="wavelyne-flag-instance-map"
      viewBox="0 0 120 32"
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
    >
      <line className="wavelyne-flag-grid" data-zero="true" x1={0} x2={120} y1={16} y2={16} />
      <path
        className="wavelyne-flag-curve"
        d={linePath(curve, 120, (db) => yAt(db, reach, -reach, 32))}
      />
    </svg>
  );
}

/** ⛔⛔ **Wavelyne EQ's face.** */
export function EqFace({
  track,
  device,
  params,
  onParam,
  curve = [],
}: FlagshipFaceProps & { readonly curve?: readonly CurvePoint[] }) {
  const { t } = useTranslation();
  const controls = useControls(params, onParam, 'eq', EQ_GLYPHS);
  // ⛔ TASK-679I: the display's inks, named once for this face.
  const inks = usePlotInks();
  // ⛔ TASK-679I: the display is stretched across its window (its units are 640 × 220, drawn as
  // wide as the panel and 220 px tall), so a round handle would be drawn as a pill. Each handle
  // is pressed back across by the stretch, measured: round, and still exactly where it was.
  const plot = useRef<SVGSVGElement>(null);
  const [squash, setSquash] = useState(1);
  useLayoutEffect(() => {
    const element = plot.current;
    if (element === null) return undefined;
    const read = () => {
      const box = element.getBoundingClientRect();
      if (box.width > 0 && box.height > 0) setSquash(box.height / H / (box.width / W));
    };
    read();
    if (typeof ResizeObserver === 'undefined') return undefined;
    const watch = new ResizeObserver(read);
    watch.observe(element);
    return () => watch.disconnect();
  }, []);
  const [mode, setMode] = useState<Mode>('edit');
  const [chosen, setChosen] = useState(1);
  const [piano, setPiano] = useState(true);
  const [showIn, setShowIn] = useState(true);
  const [showKey, setShowKey] = useState(true);
  const [other, setOther] = useState('');
  const [tab, setTab] = useState<'output' | 'dynamics' | 'instances'>('output');
  const [search, setSearch] = useState('');
  const [said, setSaid] = useState<string | null>(null);
  const [sketch, setSketch] = useState<readonly { x: number; y: number }[] | null>(null);
  const [hover, setHover] = useState<{ hz: number; db: number } | null>(null);
  // ⚠ Shown, so the engine copies its sound — and the other EQ's, while one is chosen.
  const live = useLiveFace(device, 0);
  useLiveFace(other === '' ? undefined : other, 0);
  const view = usePolled<EqView>('eq_view', { device, other: other === '' ? null : other });
  const instances = usePolled<EqInstance[]>('eq_instances', {}, INSTANCES_MS) ?? [];
  const others = instances.filter((instance) => instance.device !== device);
  const spectra = view?.spectra ?? null;
  const panelId = `eq-detail-${device}`;

  const band = (n: number) => {
    const v = (field: string, fallback = 0) => controls.value(`${field}${String(n)}`, fallback);
    return {
      n,
      on: v('on') >= 0.5,
      shape: Math.round(v('shape', 2)),
      hz: v('freq', 1_000),
      db: v('gain'),
      q: v('q', 1),
      dynamics: Math.round(v('dynamics')),
    };
  };
  const bands = useMemo(
    () => Array.from({ length: EQ_BANDS }, (_, at) => band(at + 1)),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `controls` changes with every value
    [controls],
  );
  const shapeParam = controls.get('shape1')?.param;
  const shapes = shapeParam === undefined ? [] : choiceLabels(t, shapeParam);

  /** ⛔ A gesture the DSP's helpers answer, landed as one undo step — or said why not. */
  const gesture = async (command: string, args: Record<string, unknown>) => {
    const { value, error } = await callBackendResult<ParamChanged>(command, {
      track,
      device,
      ...args,
    });
    if (value === undefined) {
      setSaid(error ?? null);
      return;
    }
    setSaid(null);
    landParamChanged(device, value);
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

  const move = (n: number, hz: number, db: number | null) => {
    controls.set(`freq${String(n)}`, Math.min(20_000, Math.max(20, hz)));
    if (db !== null) controls.set(`gain${String(n)}`, Math.min(24, Math.max(-24, db)));
  };

  const openInstance = async (instance: EqInstance) => {
    selectStrip(instance.track);
    await refreshRack(instance.track);
    await openDevicePanel(instance.track, instance.device);
    revealDeviceRack();
  };

  const chosenBand = bands[chosen - 1] ?? band(1);
  const n = String(chosen);
  const listed = instances.filter((instance) =>
    instance.trackName.toLocaleLowerCase().includes(search.trim().toLocaleLowerCase()),
  );
  // ⚠ The pictures' paths, worked out when their readings change — never on a pointer's move
  // (the hover readout re-renders the face at the pointer's rate).
  const paths = useMemo(
    () => ({
      input: spectra === null ? '' : smoothArea(spectra.inputDb, W, levelY, H),
      output: spectra === null ? '' : smoothLine(spectra.outputDb, W, levelY),
      outputFill: spectra === null ? '' : smoothArea(spectra.outputDb, W, levelY, H),
      key: spectra?.keyDb == null ? '' : smoothLine(spectra.keyDb, W, levelY),
      other: view?.otherDb == null ? '' : smoothLine(view.otherDb, W, levelY),
      curve: curve
        .map(
          (point, at) =>
            `${at === 0 ? 'M' : 'L'}${xOfHz(point.hz, W).toFixed(1)} ${curveY(point.db).toFixed(1)}`,
        )
        .join(' '),
      // ⛔ The light between the curve and 0 dB: what is lit IS the change.
      curveFill:
        curve.length < 2
          ? ''
          : `${curve
              .map(
                (point, at) =>
                  `${at === 0 ? 'M' : 'L'}${xOfHz(point.hz, W).toFixed(1)} ${curveY(point.db).toFixed(1)}`,
              )
              .join(
                ' ',
              )} L${xOfHz(curve[curve.length - 1]?.hz ?? 20_000, W).toFixed(1)} ${curveY(0).toFixed(1)} L${xOfHz(curve[0]?.hz ?? 20, W).toFixed(1)} ${curveY(0).toFixed(1)} Z`,
    }),
    [spectra, view?.otherDb, curve],
  );
  const drawnCurve = curve.length > 0 ? curve : null;

  return (
    <div className="wavelyne-flag-face" data-testid="face-eq">
      <FaceFull live={live} />
      <div className="wavelyne-flag-head">
        {controls.draw('phase_mode', { dropdown: true })}
        {controls.draw('resolution', { dropdown: true })}
        {controls.draw('character')}
        <div className="wavelyne-flag-tools">
          <Segmented
            label={t('flagship.eq.tool')}
            testId="eq-mode"
            value={mode}
            onChange={setMode}
            options={[
              { value: 'edit', label: t('flagship.eq.edit'), glyph: 'select' },
              { value: 'sketch', label: t('flagship.eq.sketch'), glyph: 'pencil' },
              { value: 'grab', label: t('flagship.eq.grab'), glyph: 'picker' },
            ]}
          />
          <IconButton
            glyph="radar"
            label={t('flagship.eq.resonances')}
            description={t('flagship.eq.resonancesHint')}
            testId="eq-resonances"
            onClick={() => void gesture('eq_resonances', { prominenceDb: 6, amount: 0.5 })}
          />
          <IconToggle
            glyph="pianoRoll"
            label={t('flagship.eq.piano')}
            testId="eq-piano-toggle"
            on={piano}
            onChange={setPiano}
          />
          <IconToggle
            glyph="importAudio"
            label={t('flagship.eq.showInput')}
            testId="eq-show-input"
            on={showIn}
            onChange={setShowIn}
          />
          <IconToggle
            glyph="send"
            label={t('flagship.eq.showKey')}
            testId="eq-show-key"
            on={showKey}
            onChange={setShowKey}
          />
          <Dropdown
            label={t('flagship.eq.compareWith')}
            testId="eq-compare-with"
            value={other}
            width="12em"
            options={[
              { value: '', label: t('flagship.eq.noOther') },
              ...others.map((instance) => ({
                value: instance.device,
                label: instance.trackName,
              })),
            ]}
            onChange={setOther}
          />
          <IconButton
            glyph="compare"
            label={t('flagship.eq.match')}
            description={t('flagship.eq.matchHint')}
            testId="eq-match"
            disabled={other === ''}
            disabledReason={t('flagship.eq.matchNeedsOther')}
            onClick={() => void gesture('eq_match', { reference: other, detail: 0.5 })}
          />
        </div>
      </div>
      <div className="wavelyne-flag-screen">
        <div className="wavelyne-flag-window" data-size="wide">
          <svg
            className="wavelyne-flag-plot"
            data-size="tall"
            viewBox={`0 0 ${String(W)} ${String(H)}`}
            preserveAspectRatio="none"
            role="group"
            aria-label={t('flagship.eq.display')}
            data-testid="eq-display"
            ref={plot}
          >
            <PlotInks inks={inks} top={0} foot={H} />
            <SwingInk inks={inks} top={0} zero={curveY(0)} foot={H} />
            {[50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000].map((hz) => (
              <line
                key={hz}
                className="wavelyne-flag-grid"
                x1={xOfHz(hz, W)}
                x2={xOfHz(hz, W)}
                y1={0}
                y2={H}
              />
            ))}
            {[-18, -12, -6, 0, 6, 12, 18].map((db) => (
              <line
                key={db}
                className="wavelyne-flag-grid"
                data-zero={db === 0 ? 'true' : undefined}
                x1={0}
                x2={W}
                y1={curveY(db)}
                y2={curveY(db)}
              />
            ))}
            {view !== null &&
              view.collisions.map((hit, at) =>
                hit ? (
                  <g key={at} data-testid="eq-collision">
                    <rect
                      className="wavelyne-flag-collision"
                      x={xAt(at, view.collisions.length, W) - W / view.collisions.length / 2}
                      width={W / view.collisions.length}
                      y={0}
                      height={H}
                    />
                    <line
                      className="wavelyne-flag-collision-tick"
                      x1={xAt(at, view.collisions.length, W)}
                      x2={xAt(at, view.collisions.length, W)}
                      y1={0}
                      y2={6}
                    />
                  </g>
                ) : null,
              )}
            {spectra !== null && (
              <g data-testid="eq-spectrum">
                {showIn && (
                  <path
                    className="wavelyne-flag-spectrum-in"
                    d={paths.input}
                    data-testid="eq-spectrum-in"
                  />
                )}
                <path
                  className="wavelyne-look-band-fill"
                  fill={`url(#${inks}-soft)`}
                  d={paths.outputFill}
                  data-testid="eq-spectrum-out-fill"
                />
                <path
                  className="wavelyne-flag-spectrum-out"
                  d={paths.output}
                  data-testid="eq-spectrum-out"
                />
                {showKey && spectra.keyDb !== null && (
                  <path
                    className="wavelyne-flag-spectrum-key"
                    d={paths.key}
                    data-testid="eq-spectrum-key"
                  />
                )}
              </g>
            )}
            {view?.otherDb !== null && view?.otherDb !== undefined && (
              <path
                className="wavelyne-flag-spectrum-other"
                d={paths.other}
                data-testid="eq-spectrum-other"
              />
            )}
            {drawnCurve !== null && (
              <>
                <path
                  className="wavelyne-look-band-fill"
                  fill={`url(#${inks}-swing)`}
                  d={paths.curveFill}
                  data-testid="eq-curve-fill"
                />
                <path className="wavelyne-flag-curve" data-testid="eq-curve" d={paths.curve} />
              </>
            )}
            {/* ⚠ The surface under the handles: a double press places a band, a drag draws a
                sketch, a press grabs a peak — by the tool. */}
            <rect
              className="wavelyne-flag-surface"
              data-mode={mode}
              data-testid="eq-surface"
              x={0}
              y={0}
              width={W}
              height={H}
              onPointerDown={(event) => {
                const at = inBox(event);
                if (at === null) return;
                if (mode === 'sketch') {
                  event.currentTarget.setPointerCapture(event.pointerId);
                  setSketch([at]);
                } else if (mode === 'grab') {
                  void gesture('eq_grab', { hz: hzAt(at.x, W) });
                }
              }}
              onPointerMove={(event) => {
                const at = inBox(event);
                if (at === null) return;
                setHover({ hz: hzAt(at.x, W), db: dbAt(at.y, RANGE, -RANGE, H) });
                if (sketch !== null && event.currentTarget.hasPointerCapture(event.pointerId)) {
                  setSketch([...sketch, at]);
                }
              }}
              onPointerLeave={() => setHover(null)}
              onPointerUp={(event) => {
                if (sketch === null) return;
                event.currentTarget.releasePointerCapture(event.pointerId);
                const drawn = sketchCurve(sketch);
                setSketch(null);
                if (drawn.length > 0) void gesture('eq_sketch', { drawn });
              }}
              onDoubleClick={(event) => {
                if (mode !== 'edit') return;
                const at = inBox(event as unknown as PointerEvent<SVGElement>);
                if (at === null) return;
                void gesture('eq_add_band', {
                  shape: 2,
                  freqHz: hzAt(at.x, W),
                  gainDb: Math.round(dbAt(at.y, RANGE, -RANGE, H) * 2) / 2,
                  q: 1,
                });
              }}
            />
            {sketch !== null && sketch.length > 1 && (
              <path
                className="wavelyne-flag-sketch"
                data-testid="eq-sketch-line"
                d={sketch
                  .map(
                    (point, at) =>
                      `${at === 0 ? 'M' : 'L'}${point.x.toFixed(1)} ${point.y.toFixed(1)}`,
                  )
                  .join(' ')}
              />
            )}
            {bands.map((each) => {
              if (!each.on) return null;
              const gained = WITH_GAIN.has(each.shape);
              const x = xOfHz(each.hz, W);
              const y = curveY(gained ? each.db : 0);
              const movement = view?.movementDb?.[each.n - 1] ?? 0;
              return (
                <g key={each.n}>
                  {each.dynamics > 0 && Math.abs(movement) >= 0.25 && (
                    <line
                      className="wavelyne-flag-movement"
                      data-testid={`eq-movement-${String(each.n)}`}
                      x1={x}
                      x2={x}
                      y1={y}
                      y2={curveY((gained ? each.db : 0) + movement)}
                    />
                  )}
                  <g
                    className="wavelyne-flag-handle"
                    role="button"
                    tabIndex={0}
                    aria-label={t('flagship.eq.handle', {
                      n: each.n,
                      shape: shapes[each.shape] ?? '',
                      where: hzNoteText(each.hz),
                      db: each.db.toFixed(1),
                    })}
                    data-chosen={each.n === chosen ? 'true' : 'false'}
                    data-testid={`eq-band-handle-${String(each.n)}`}
                    transform={`translate(${x.toFixed(1)} ${y.toFixed(1)}) scale(${squash.toFixed(4)} 1)`}
                    onPointerDown={(event) => {
                      setChosen(each.n);
                      event.currentTarget.setPointerCapture(event.pointerId);
                      event.stopPropagation();
                    }}
                    onPointerMove={(event) => {
                      if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;
                      const at = inBox(event);
                      if (at === null) return;
                      move(each.n, hzAt(at.x, W), gained ? dbAt(at.y, RANGE, -RANGE, H) : null);
                    }}
                    onPointerUp={(event) => {
                      event.currentTarget.releasePointerCapture(event.pointerId);
                    }}
                    onWheel={(event) => {
                      controls.set(
                        `q${String(each.n)}`,
                        Math.min(18, Math.max(0.1, each.q * (event.deltaY < 0 ? 1.1 : 1 / 1.1))),
                      );
                    }}
                    onKeyDown={(event) => {
                      // ⚠ The keys move it as the pointer does: across by a twelfth of an
                      // octave (Shift, a third), up and down by half a decibel (Shift, two).
                      const across = event.shiftKey ? 4 : 1;
                      const up = event.shiftKey ? 2 : 0.5;
                      const keys: Record<string, () => void> = {
                        ArrowRight: () => move(each.n, each.hz * 2 ** (across / 12), null),
                        ArrowLeft: () => move(each.n, each.hz / 2 ** (across / 12), null),
                        ArrowUp: () => gained && move(each.n, each.hz, each.db + up),
                        ArrowDown: () => gained && move(each.n, each.hz, each.db - up),
                        PageUp: () =>
                          controls.set(`q${String(each.n)}`, Math.min(18, each.q * 1.25)),
                        PageDown: () =>
                          controls.set(`q${String(each.n)}`, Math.max(0.1, each.q / 1.25)),
                        Delete: () => controls.set(`on${String(each.n)}`, 0),
                        Enter: () => setChosen(each.n),
                        ' ': () => setChosen(each.n),
                      };
                      const act = keys[event.key];
                      if (act === undefined) return;
                      event.preventDefault();
                      setChosen(each.n);
                      act();
                    }}
                  >
                    <circle r={10} />
                    <text textAnchor="middle" dy="0.35em">
                      {each.n}
                    </text>
                  </g>
                </g>
              );
            })}
          </svg>
          {piano && <Piano />}
          <p className="wavelyne-flag-caption" data-testid="eq-caption">
            <span>20 Hz</span>
            <span data-testid="eq-hover">
              {hover === null
                ? t('flagship.eq.scale', { range: RANGE })
                : `${hzNoteText(hover.hz)} · ${hover.db >= 0 ? '+' : ''}${hover.db.toFixed(1)} dB`}
            </span>
            <span>20 kHz</span>
          </p>
        </div>
      </div>
      {said !== null && (
        <p className="wavelyne-flag-said" role="status" data-testid="eq-said">
          {said}
        </p>
      )}
      <Group label={t('flagship.eq.band')} testId="eq-band-strip">
        <div className="wavelyne-flag-row">
          <Dropdown
            label={t('flagship.eq.whichBand')}
            testId="eq-which-band"
            value={n}
            width="14em"
            options={bands.map((each) => ({
              value: String(each.n),
              label: t('flagship.eq.bandN', { n: each.n }),
              detail: each.on
                ? `${shapes[each.shape] ?? ''} · ${hzNoteText(each.hz)}`
                : t('flagship.eq.bandOff'),
            }))}
            onChange={(next) => setChosen(Number(next))}
          />
          {controls.draw(`on${n}`)}
          {controls.draw(`shape${n}`, { dropdown: true })}
          {controls.draw(`place${n}`)}
          {controls.draw(`dynamics${n}`)}
        </div>
        <div className="wavelyne-flag-row wavelyne-flag-main" data-testid="eq-band-main">
          {controls.drawAll([`freq${n}`, `gain${n}`, `q${n}`], { size: MAIN_KNOB })}
          {controls.drawAll([`slope${n}`, `brickwall${n}`])}
        </div>
        {chosenBand.dynamics > 0 && (
          <div className="wavelyne-flag-row" data-testid="eq-band-dynamics">
            {controls.drawAll([
              `threshold${n}`,
              `range${n}`,
              `ratio${n}`,
              `attack${n}`,
              `release${n}`,
              `auto_threshold${n}`,
              `trigger${n}`,
            ])}
            {controls.draw(`key${n}`, { dropdown: true })}
            {controls.drawAll([`detector${n}`, `key_low${n}`, `key_high${n}`])}
          </div>
        )}
      </Group>
      <Tabs
        label={t('flagship.detail')}
        value={tab}
        onChange={setTab}
        testId="eq-tabs"
        tabs={[
          { value: 'output', label: t('flagship.output'), panelId },
          { value: 'dynamics', label: t('flagship.eq.dynamicsAndSolo'), panelId },
          { value: 'instances', label: t('flagship.eq.instances'), panelId },
        ]}
      />
      <div id={panelId} role="tabpanel" className="wavelyne-flag-panel" data-testid="eq-detail">
        {tab === 'output' && (
          <div className="wavelyne-flag-row">
            {controls.drawAll([
              'auto_gain',
              'output',
              'mix',
              'gain_scale',
              'bell_q',
              'output_pan',
              'pan_mode',
              'polarity',
              'delta',
              'input_format',
            ])}
          </div>
        )}
        {tab === 'dynamics' && (
          <div className="wavelyne-flag-row">
            {controls.drawAll([
              'spectral_density',
              'detector_tilt',
              'auto_release',
              'solo_band',
              'solo_source',
            ])}
          </div>
        )}
        {tab === 'instances' && (
          <>
            <input
              className="wavelyne-flag-search"
              type="search"
              value={search}
              placeholder={t('flagship.eq.search')}
              aria-label={t('flagship.eq.search')}
              data-testid="eq-instances-search"
              onChange={(event) => setSearch(event.target.value)}
              onKeyDown={(event) => event.stopPropagation()}
            />
            {listed.length === 0 ? (
              <p className="wavelyne-flag-note" data-testid="eq-instances-none">
                {t('flagship.eq.noInstances')}
              </p>
            ) : (
              <ul className="wavelyne-flag-instances" data-testid="eq-instances">
                {listed.map((instance) => (
                  <li
                    key={instance.device}
                    className="wavelyne-flag-instance"
                    aria-current={instance.device === device ? 'true' : undefined}
                    data-testid={`eq-instance-${instance.device}`}
                  >
                    <Minimap
                      curve={instance.curveDb}
                      label={t('flagship.eq.minimap', { track: instance.trackName })}
                    />
                    <span className="wavelyne-flag-instance-name">
                      {instance.trackName}
                      <span className="wavelyne-flag-instance-detail">
                        {' · '}
                        {instance.enabled
                          ? t('flagship.eq.bandsOn', { n: instance.bandsOn })
                          : t('flagship.eq.switchedOff')}
                      </span>
                    </span>
                    <IconButton
                      glyph="open"
                      size="sm"
                      label={t('flagship.eq.openInstance', { track: instance.trackName })}
                      testId={`eq-open-${instance.device}`}
                      disabled={instance.device === device}
                      disabledReason={t('flagship.eq.thisOne')}
                      onClick={() => void openInstance(instance)}
                    />
                  </li>
                ))}
              </ul>
            )}
          </>
        )}
      </div>
    </div>
  );
}
