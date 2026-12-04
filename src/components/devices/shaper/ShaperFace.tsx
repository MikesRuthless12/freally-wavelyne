/**
 * ⛔⛔ **WAVELYNE SHAPER'S FACE** — TASK-654 (the device: TASK-649). Its face is the curve editor:
 * the heart of the device.
 *
 * - **The stack** ([[ShaperStack]]): the eleven shapers in the chain's order, each on or off,
 *   chosen for the editor, moved earlier or later.
 * - **The curve editor** ([[CurveEditor]]): the shown shaper's lane and band — or a bank slot —
 *   drawn from the device's own table, its points, segments and bends dragged, a grid with snap,
 *   the three pens, a selection moved, scaled and tilted, and the engine's playhead; the editor's
 *   tools as icons ([[ShaperTools]]); copy and paste; undo and redo; a curve read off the previewed
 *   recording or written out as automation ([[ShaperAutomation]]).
 * - **Now** ([[ShaperLiveView]]): the device's own readings, a scope of the shown shaper's, and the
 *   stereo field for the pan and the width.
 * - **Behind tabs**: the shown shaper's timing (with tap tempo), its triggers, its bands, its
 *   follower and its own controls; the curve bank ([[ShaperBank]]); the whole device's.
 *
 * ⛔ **Every curve edit is one undo step**: the whole block, built on the block the face read,
 * through `shaper_state_set` into the device's `load_state` data — checked there by the device's
 * own reader. One the shaper answers "moved" (an undo or a peer landed first) is built again on
 * the block it holds. ⚠ Every one of its 335 controls is drawn here (`OWN_CONTROLS`), and each turns
 * through the same door as the panel's knobs (`onParam`).
 */

import { useCallback, useEffect, useId, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import type { ParamChanged } from '../../../bindings/ParamChanged';
import type { ShaperAnswer } from '../../../bindings/ShaperAnswer';
import type { ShaperBlock } from '../../../bindings/ShaperBlock';
import type { ShaperEdit } from '../../../bindings/ShaperEdit';
import type { ShaperPoint } from '../../../bindings/ShaperPoint';
import type { ShaperView } from '../../../bindings/ShaperView';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { useFaces } from '../../../state/faces';
import { useReducedMotion } from '../../../state/motion';
import { landParamChanged } from '../../../state/plugins';
import { usePreview } from '../../../state/preview';
import { redo, undo, useProject } from '../../../state/project';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton, IconToggle } from '../../kit/IconButton';
import { Group, LedWord } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';
import { Tabs } from '../../kit/Tabs';
import { whenOpenPanelFollows } from '../openPanel';
import {
  ownCurve,
  playsBand,
  pointsAt,
  withCurve,
  withMoved,
  withPoints,
  withSlot,
  type Target,
} from './block';
import { DEVICE_GROUPS, KIND_GROUPS, KIND_IDS, KIND_OWN, type KindId } from './controls';
import { CurveEditor, type EditorMode, type Span } from './CurveEditor';
import {
  cycleBeats,
  removePoint,
  SLOT_NOTES,
  tapped,
  tapRate,
  unit,
  withSegment,
} from './curveMath';
import { ShaperIcon } from './icons';
import { QUICK_SHAPES } from './shapes';
import { useCurveClipboard, useShaperLive, useShaperReadings } from './live';
import { ShaperAutomation } from './ShaperAutomation';
import { ShaperBank } from './ShaperBank';
import { useControlLabel, useControls } from './useControls';
import { LivePlayhead, ShaperLiveView } from './ShaperLive';
import { ShaperStack } from './ShaperStack';
import { ShaperTools } from './ShaperTools';

import './shaper.css';

/** ⚠ How many levels of the device's table the editor draws across the cycle. */
export const CELLS = 512;
/** ⚠ How long a knob held on a point's bend must rest before it is written, ms. */
export const BEND_SETTLE_MS = 300;
/** The slices a recording is read into. */
const RECORDING_SLICES = 32;

type TabId = 'timing' | 'triggers' | 'bands' | 'follower' | 'own' | 'bank' | 'device';

interface Props {
  readonly track: string;
  readonly device: string;
  /** Every control, as the panel holds it. */
  readonly params: readonly PanelParam[];
  /** Turns one of the device's controls, as the panel's knobs do. */
  readonly onParam: (index: number, value: number) => void;
}

/** Whether an answer is the quiet "moved". */
function isMoved(answer: ShaperAnswer): boolean {
  return 'moved' in answer && answer.moved;
}

/** ⛔ A trace and the points it was drawn from — so a trace is never drawn under another curve. */
interface Traced {
  readonly points: readonly ShaperPoint[];
  readonly levels: readonly number[];
}

export function ShaperFace({ track, device, params, onParam }: Props) {
  const { t } = useTranslation();
  const reduced = useReducedMotion();
  const label = useControlLabel();
  const { byId, value, control, set, indexOf } = useControls(params, onParam);
  const [view, setView] = useState<ShaperView | null>(null);
  const shown = useRef<ShaperBlock | null>(null);
  /** ⚠ Which read is the newest, so an older answer never draws over a newer block. */
  const ticket = useRef(0);
  /** ⚠ Writes go one after another, each built on the block the last one left. */
  const chain = useRef<Promise<void>>(Promise.resolve());
  /** ⚠ Which drawing is the newest, so an older write landing never takes a newer one away. */
  const drawing = useRef(0);
  const bendTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const [chosen, setChosen] = useState<string | null>(null);
  const [lane, setLane] = useState(0);
  const [band, setBand] = useState(0);
  const [slot, setSlot] = useState<number | null>(null);
  const [draft, setDraft] = useState<readonly ShaperPoint[] | null>(null);
  const [traced, setTraced] = useState<Traced | null>(null);
  const [selected, setSelected] = useState<number | null>(null);
  const [selection, setSelection] = useState<Span | null>(null);
  const [mode, setMode] = useState<EditorMode>('edit');
  const [grid, setGrid] = useState(16);
  const [snap, setSnap] = useState(true);
  const [repeats, setRepeats] = useState(1);
  const [tab, setTab] = useState<TabId>('timing');
  const [writing, setWriting] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [taps, setTaps] = useState<number[]>([]);
  const clipboard = useCurveClipboard((state) => state.points);
  const previewed = usePreview((state) =>
    state.loaded?.kind === 'file' ? state.loaded.path : undefined,
  );
  const summary = useProject((state) => state.summary);
  useShaperReadings(device);
  const heard = useShaperLive((state) => state.byDevice[device] !== undefined);
  const panelId = useId();

  const read = useCallback(async (): Promise<ShaperBlock | null> => {
    ticket.current += 1;
    const asked = ticket.current;
    const answer = await callBackend<ShaperView | null>('shaper_state_get', { track, device });
    if (asked !== ticket.current) return shown.current;
    if (answer === undefined || answer === null) return null;
    shown.current = answer.block;
    setView(answer);
    return answer.block;
  }, [track, device]);

  // ⛔ Read as the face opens AND whenever the project moves under it — an undo, a redo, a peer's
  // edit — so an undone curve is never drawn, nor built on.
  useEffect(() => {
    void read();
    return whenOpenPanelFollows(async () => {
      await read();
    });
  }, [read]);
  useEffect(
    () => () => {
      if (bendTimer.current !== undefined) clearTimeout(bendTimer.current);
    },
    [],
  );

  /** ⛔ A change to the block, written whole on the block the face read — one undo step. */
  const write = useCallback(
    (change: (block: ShaperBlock) => ShaperBlock | null): Promise<void> => {
      const run = async () => {
        let basedOn = shown.current;
        for (let attempt = 0; attempt < 2 && basedOn !== null; attempt += 1) {
          const block = change(basedOn);
          if (block === null || block === basedOn) return;
          ticket.current += 1;
          shown.current = block;
          const { value: answer, error } = await callBackendResult<ShaperAnswer>(
            'shaper_state_set',
            { track, device, basedOn, block },
          );
          if (answer === undefined) {
            setRefusal(error ?? null);
            await read();
            return;
          }
          if (isMoved(answer)) {
            basedOn = await read();
            continue;
          }
          setRefusal(null);
          landParamChanged(device, answer as ParamChanged);
          await read();
          return;
        }
      };
      const next = chain.current.then(run, run);
      chain.current = next;
      return next;
    },
    [track, device, read],
  );

  // ── What the editor shows ──────────────────────────────────────────────────
  const order = view?.block.order ?? [];
  const isOn = (kind: string) => value(`${kind}_on`) >= 1;
  const leading = order.find(isOn) ?? null;
  const kindId = (chosen ?? leading ?? order[0] ?? KIND_IDS[0]) as KindId;
  const kind = KIND_IDS.indexOf(kindId);
  const kindName = (id: string) => t(`shaperFace.kinds.${id as KindId}`);
  // ⚠ A kind with no second curve has no name for one: a slot that names it reads "B".
  const laneName = (id: string, which: number) =>
    t(`shaperFace.lanes.${id as KindId}${which === 0 ? 'A' : 'B'}`, {
      defaultValue: which === 0 ? 'A' : 'B',
    });
  const hasB = (id: string) => view?.kinds.find((info) => info.id === id)?.hasLaneB === true;
  const threeBands = value(`${kindId}_bands`) >= 1;
  const shownLane = hasB(kindId) ? lane : 0;
  const shownBand = threeBands ? band : 0;
  // ⚠ A slot opened in the editor and since emptied (an undo, a peer) gives the editor back to
  // the shaper's own curve.
  const heldSlot = slot === null ? null : (view?.block.bank[slot] ?? null);
  const target: Target =
    slot !== null && heldSlot !== null
      ? { on: 'slot', slot }
      : { on: 'lane', kind, lane: shownLane, band: shownBand };
  const held = view === null ? null : pointsAt(view.block, view.playing, target);
  const points = draft ?? held;
  const maxPoints = view?.maxPoints ?? 64;

  // ⛔ The curve as the engine reads it, asked again whenever the points move (a frame at most).
  useEffect(() => {
    if (points === null) return undefined;
    let current = true;
    const ask = () => {
      void callBackend<number[]>('shaper_curve_trace', { points, cells: CELLS }).then((levels) => {
        if (current && levels !== undefined) setTraced({ points, levels });
      });
    };
    if (typeof requestAnimationFrame === 'function') {
      const frame = requestAnimationFrame(ask);
      return () => {
        current = false;
        cancelAnimationFrame(frame);
      };
    }
    ask();
    return () => {
      current = false;
    };
  }, [points]);
  // ⚠ A trace is drawn only under the curve it was asked for — or, mid-gesture, the last one asked.
  const trace =
    traced !== null && (traced.points === points || draft !== null) ? traced.levels : null;

  /** ⛔ New points for `at` — drawn at once, written as one undo step. */
  const commitTo = (at: Target, next: readonly ShaperPoint[]) => {
    drawing.current += 1;
    const mine = drawing.current;
    setDraft(next);
    void write((block) => withPoints(block, at, next)).finally(() => {
      if (drawing.current === mine) setDraft(null);
    });
  };
  const commit = (next: readonly ShaperPoint[]) => {
    commitTo(target, next);
  };

  /** ⛔ One of the device's own edits on the shown curve. */
  const tool = async (edit: ShaperEdit) => {
    if (points === null) return;
    const at = target;
    const { value: next, error } = await callBackendResult<ShaperPoint[]>('shaper_curve_edit', {
      points,
      edit,
    });
    if (next === undefined) {
      setRefusal(error ?? null);
      return;
    }
    setRefusal(null);
    commitTo(at, next);
  };

  const choose = (id: string) => {
    setChosen(id);
    setSlot(null);
    setSelected(null);
    setSelection(null);
    setDraft(null);
  };

  const fromRecording = async () => {
    if (previewed === undefined) return;
    const at = target;
    const { value: next, error } = await callBackendResult<ShaperPoint[]>(
      'shaper_curve_from_audio',
      { path: previewed, slices: RECORDING_SLICES },
    );
    if (next === undefined) {
      setRefusal(error ?? null);
      return;
    }
    setRefusal(null);
    commitTo(at, next);
  };

  const tap = () => {
    const next = tapped(taps, performance.now());
    setTaps(next);
    const rate = tapRate(next);
    if (rate === null) return;
    if (value(`${kindId}_sync`) !== 0) set(`${kindId}_sync`, 0);
    set(`${kindId}_rate`, Math.min(5_240, Math.max(0.01, rate)));
  };
  const tappedRate = tapRate(taps);

  // ⛔ The engine reports the phase of the first shaper on in the chain: drawn on that one alone.
  const playhead =
    target.on === 'lane' && kindId === leading ? <LivePlayhead device={device} /> : null;
  const ownHere =
    view !== null && target.on === 'lane' ? ownCurve(view.block, kind, shownLane, shownBand) : null;
  const follows =
    view !== null && target.on === 'lane'
      ? playsBand(view.block, kind, shownLane, shownBand)
      : null;
  const bandWords = ['low', 'mid', 'high'] as const;
  const point = points !== null && selected !== null ? (points[selected] ?? null) : null;
  // ⚠ The song's time signature as the engine last played it, else four quarters. ⛔ Two numbers
  // selected, never the live face itself: it changes every frame the panel's scope is polled, and
  // the whole face with its knobs would be drawn again with it.
  const heardBeats = useFaces((state) => state.faces[device]?.beatsPerBar ?? 0);
  const heardUnit = useFaces((state) => state.faces[device]?.beatUnit ?? 0);
  const beatsPerBar = heardBeats > 0 ? heardBeats : 4;
  const beatUnit = heardUnit > 0 ? heardUnit : 4;
  const bar = beatsPerBar * (4 / beatUnit);

  const clearLabel =
    target.on === 'slot'
      ? t('shaperFace.tools.emptySlot')
      : shownBand > 0
        ? t('shaperFace.tools.followBelow')
        : t('shaperFace.tools.backToDefault');

  const tabs: { value: TabId; label: string }[] = [
    { value: 'timing', label: t('shaperFace.tabs.timing') },
    { value: 'triggers', label: t('shaperFace.tabs.triggers') },
    { value: 'bands', label: t('shaperFace.tabs.bands') },
    { value: 'follower', label: t('shaperFace.tabs.follower') },
    { value: 'own', label: kindName(kindId) },
    { value: 'bank', label: t('shaperFace.tabs.bank') },
    { value: 'device', label: t('shaperFace.tabs.device') },
  ];
  const kindControls = (group: readonly string[]) =>
    group.map((suffix) => control(`${kindId}_${suffix}`));

  return (
    <div className="wavelyne-shaper-face" data-testid="face-shaper">
      {view !== null ? (
        <div className="wavelyne-shaper-top">
          <ShaperStack
            order={order}
            chosen={kindId}
            leading={leading}
            isOn={isOn}
            onLabel={(id) => {
              const found = byId.get(`${id}_on`);
              return found === undefined ? kindName(id) : label(found.param);
            }}
            onChoose={choose}
            onSwitch={(id, on) => {
              set(`${id}_on`, on ? 1 : 0);
            }}
            onMove={(id, step) => {
              void write((block) => withMoved(block, id, step));
            }}
          />
          <div className="wavelyne-shaper-main">
            <div className="wavelyne-shaper-head" data-testid="shaper-head">
              {heldSlot !== null && slot !== null ? (
                <Group
                  label={t('shaperFace.slotEditing', { note: SLOT_NOTES[slot] })}
                  testId="shaper-slot-target"
                >
                  <div className="wavelyne-shaper-toolrow">
                    <Dropdown
                      label={t('shaperFace.slotKind')}
                      testId="shaper-slot-kind"
                      value={heldSlot.kind}
                      options={KIND_IDS.map((id) => ({ value: id, label: kindName(id) }))}
                      onChange={(id) => {
                        void write((block) =>
                          withSlot(block, slot, {
                            ...heldSlot,
                            kind: id,
                            lane: hasB(id) ? heldSlot.lane : 0,
                          }),
                        );
                      }}
                    />
                    {hasB(heldSlot.kind) ? (
                      <Segmented
                        label={t('shaperFace.lane')}
                        showLabel
                        testId="shaper-slot-lane"
                        value={String(heldSlot.lane)}
                        options={[0, 1].map((which) => ({
                          value: String(which),
                          label: laneName(heldSlot.kind, which),
                        }))}
                        onChange={(next) => {
                          void write((block) =>
                            withSlot(block, slot, { ...heldSlot, lane: Number(next) }),
                          );
                        }}
                      />
                    ) : null}
                    <Dropdown
                      label={t('shaperFace.band')}
                      testId="shaper-slot-band"
                      value={heldSlot.band === null ? 'every' : String(heldSlot.band)}
                      options={[
                        { value: 'every', label: t('shaperFace.bands.every') },
                        ...bandWords.map((word, at) => ({
                          value: String(at),
                          label: t(`shaperFace.bands.${word}`),
                        })),
                      ]}
                      onChange={(next) => {
                        void write((block) =>
                          withSlot(block, slot, {
                            ...heldSlot,
                            band: next === 'every' ? null : Number(next),
                          }),
                        );
                      }}
                    />
                    <IconButton
                      glyph="back"
                      label={t('shaperFace.slotDone')}
                      onClick={() => {
                        setSlot(null);
                        setSelected(null);
                      }}
                      testId="shaper-slot-done"
                    />
                  </div>
                </Group>
              ) : (
                <>
                  {hasB(kindId) ? (
                    <Segmented
                      label={t('shaperFace.lane')}
                      showLabel
                      testId="shaper-lane"
                      value={String(shownLane)}
                      options={[0, 1].map((which) => ({
                        value: String(which),
                        label: laneName(kindId, which),
                      }))}
                      onChange={(next) => {
                        setLane(Number(next));
                        setSelected(null);
                        setSelection(null);
                      }}
                    />
                  ) : null}
                  {threeBands ? (
                    <Segmented
                      label={t('shaperFace.band')}
                      showLabel
                      testId="shaper-band"
                      value={String(shownBand)}
                      options={bandWords.map((word, at) => ({
                        value: String(at),
                        label: t(`shaperFace.bands.${word}`),
                      }))}
                      onChange={(next) => {
                        setBand(Number(next));
                        setSelected(null);
                        setSelection(null);
                      }}
                    />
                  ) : null}
                  {threeBands && view !== null && ownHere === null ? (
                    <LedWord state="off" testId="shaper-follows">
                      {follows === null
                        ? t('shaperFace.playsDefault')
                        : t('shaperFace.playsBand', {
                            band: t(`shaperFace.bands.${bandWords[follows]}`),
                          })}
                    </LedWord>
                  ) : null}
                </>
              )}
              <IconToggle
                glyph="automation"
                label={t('shaperFace.automation.label')}
                on={writing}
                onChange={setWriting}
                testId="shaper-automation-open"
              />
            </div>
            <ShaperTools
              mode={mode}
              onMode={(next) => {
                setMode(next);
                setSelection(null);
              }}
              grid={grid}
              onGrid={setGrid}
              snap={snap}
              onSnap={setSnap}
              repeats={repeats}
              onRepeats={setRepeats}
              onTool={(edit) => {
                void tool(edit);
              }}
              point={point}
              pointIndex={point === null ? null : selected}
              onSegment={(segment) => {
                if (points !== null && selected !== null) {
                  commit(withSegment(points, selected, segment));
                }
              }}
              onTension={(tension) => {
                if (points === null || selected === null) return;
                const next = points.map((held, at) =>
                  at === selected ? { ...held, tension: Math.min(1, Math.max(-1, tension)) } : held,
                );
                // ⚠ A knob turning is drawn at once and written once it rests: one undo step.
                setDraft(next);
                if (bendTimer.current !== undefined) clearTimeout(bendTimer.current);
                const at = target;
                bendTimer.current = setTimeout(() => {
                  bendTimer.current = undefined;
                  commitTo(at, next);
                }, BEND_SETTLE_MS);
              }}
              onRemovePoint={() => {
                if (points === null || selected === null) return;
                const fewer = removePoint(points, selected);
                if (fewer === null) return;
                setSelected(null);
                commit(fewer);
              }}
              canRemovePoint={points !== null && points.length > 2}
              selection={selection}
              onTransform={(transform) => {
                if (selection === null) return;
                void tool({ tool: 'select', from: selection.from, to: selection.to, transform });
                if (transform.how === 'move' && transform.dx !== 0) {
                  setSelection({
                    from: unit(selection.from + transform.dx),
                    to: unit(selection.to + transform.dx),
                  });
                }
              }}
              onClearSelection={() => {
                setSelection(null);
              }}
              onQuickShape={(shape) => {
                commit(QUICK_SHAPES[shape].map((point) => ({ ...point })));
              }}
              onCopy={() => {
                if (points !== null) useCurveClipboard.setState({ points: points.slice() });
              }}
              onPaste={() => {
                if (clipboard !== null && clipboard.length <= maxPoints) commit(clipboard);
              }}
              canPaste={clipboard !== null}
              onClear={() => {
                if (target.on === 'slot') {
                  void write((block) => withSlot(block, target.slot, null));
                  setSlot(null);
                } else {
                  void write((block) => withCurve(block, kind, shownLane, shownBand, null));
                }
                setSelected(null);
              }}
              canClear={target.on === 'slot' || ownHere !== null}
              clearLabel={clearLabel}
              onFromRecording={() => {
                void fromRecording();
              }}
              hasRecording={previewed !== undefined}
              onUndo={() => {
                void undo();
              }}
              onRedo={() => {
                void redo();
              }}
              canUndo={summary?.canUndo === true}
              canRedo={summary?.canRedo === true}
            />
            {writing && points !== null ? (
              <ShaperAutomation
                track={track}
                device={device}
                kind={kindId}
                points={points}
                cycle={cycleBeats(value(`${kindId}_sync`), beatsPerBar, beatUnit)}
                bar={bar}
                indexOf={indexOf}
              />
            ) : null}
            {points !== null ? (
              <CurveEditor
                points={points}
                trace={trace}
                playhead={playhead}
                grid={grid}
                snap={snap}
                mode={mode}
                repeats={repeats}
                selected={selected}
                selection={selection}
                maxPoints={maxPoints}
                label={
                  target.on === 'slot'
                    ? t('shaperFace.slotEditing', { note: SLOT_NOTES[target.slot] })
                    : t('shaperFace.curveOf', {
                        name: kindName(kindId),
                        lane: laneName(kindId, shownLane),
                      })
                }
                onSelect={setSelected}
                onSelection={setSelection}
                onDraft={setDraft}
                onCommit={commit}
                onPen={(pen, from, to, start, end, times) => {
                  void tool({ tool: 'pen', pen, from, to, start, end, repeats: times });
                }}
                onSelectionMove={(span, dx, dy) => {
                  void tool({
                    tool: 'select',
                    from: span.from,
                    to: span.to,
                    transform: { how: 'move', dx, dy },
                  });
                  setSelection({ from: unit(span.from + dx), to: unit(span.to + dx) });
                }}
              />
            ) : null}
            {heard && target.on === 'lane' && leading !== null && kindId !== leading ? (
              <p className="wavelyne-shaper-note" data-testid="shaper-playhead-note">
                {t('shaperFace.playheadFollows', { name: kindName(leading) })}
              </p>
            ) : null}
            {refusal !== null ? (
              <p className="wavelyne-field-warning" role="alert" data-testid="shaper-refusal">
                {refusal}
              </p>
            ) : null}
            <ShaperLiveView device={device} kind={kindId} reduced={reduced} />
          </div>
        </div>
      ) : null}
      <div className="wavelyne-shaper-details">
        <Tabs
          label={t('shaperFace.tabs.label')}
          value={tab}
          onChange={setTab}
          tabs={tabs.map((item) => ({ ...item, panelId }))}
          testId="shaper-tabs"
        />
        <div
          id={panelId}
          role="tabpanel"
          className="wavelyne-shaper-panel"
          data-testid={`shaper-panel-${tab}`}
        >
          {tab === 'timing' ? (
            <div className="wavelyne-shaper-controls">
              {kindControls(KIND_GROUPS.timing)}
              <span className="wavelyne-kit-field wavelyne-shaper-switch">
                <span className="wavelyne-kit-eng" aria-hidden="true">
                  {t('shaperFace.tap')}
                </span>
                <IconButton
                  icon={<ShaperIcon name="tap" />}
                  label={t('shaperFace.tapHow', { name: kindName(kindId) })}
                  onClick={tap}
                  testId="shaper-tap"
                />
                {tappedRate !== null ? (
                  <span
                    className="wavelyne-shaper-tapped"
                    role="status"
                    data-testid="shaper-tapped"
                  >
                    {t('shaperFace.tapped', { hz: tappedRate.toFixed(2) })}
                  </span>
                ) : null}
              </span>
            </div>
          ) : null}
          {tab === 'triggers' ? (
            <>
              <Group label={t('shaperFace.groups.thisShaper', { name: kindName(kindId) })}>
                <div className="wavelyne-shaper-controls">
                  {kindControls(KIND_GROUPS.triggers)}
                </div>
              </Group>
              <Group label={t('shaperFace.groups.everyShaper')}>
                <div className="wavelyne-shaper-controls">
                  {DEVICE_GROUPS.triggers.map(control)}
                </div>
              </Group>
            </>
          ) : null}
          {tab === 'bands' ? (
            <div className="wavelyne-shaper-controls">{kindControls(KIND_GROUPS.bands)}</div>
          ) : null}
          {tab === 'follower' ? (
            <>
              <Group label={t('shaperFace.groups.thisShaper', { name: kindName(kindId) })}>
                <div className="wavelyne-shaper-controls">
                  {kindControls(KIND_GROUPS.follower)}
                </div>
              </Group>
              <Group label={t('shaperFace.groups.everyShaper')}>
                <div className="wavelyne-shaper-controls">
                  {DEVICE_GROUPS.follower.map(control)}
                </div>
              </Group>
            </>
          ) : null}
          {tab === 'own' ? (
            <div className="wavelyne-shaper-controls">{KIND_OWN[kindId].map(control)}</div>
          ) : null}
          {tab === 'bank' ? (
            <>
              <div className="wavelyne-shaper-controls">{DEVICE_GROUPS.bank.map(control)}</div>
              {view !== null ? (
                <ShaperBank
                  block={view.block}
                  device={device}
                  editing={slot}
                  laneName={laneName}
                  onStore={(at) => {
                    if (points === null) return;
                    const stored =
                      target.on === 'slot' && heldSlot !== null
                        ? { ...heldSlot, points: points.slice() }
                        : {
                            kind: kindId,
                            lane: shownLane,
                            band: threeBands ? shownBand : null,
                            points: points.slice(),
                          };
                    void write((block) => withSlot(block, at, stored));
                  }}
                  onEdit={(at) => {
                    setSlot(at);
                    setSelected(null);
                    setSelection(null);
                  }}
                  onClear={(at) => {
                    void write((block) => withSlot(block, at, null));
                    if (slot === at) setSlot(null);
                  }}
                />
              ) : null}
            </>
          ) : null}
          {tab === 'device' ? (
            <div className="wavelyne-shaper-controls">{DEVICE_GROUPS.device.map(control)}</div>
          ) : null}
        </div>
      </div>
    </div>
  );
}
