/**
 * ⛔⛔ **WAVELYNE STUTTER'S FACE** — TASK-652's device, TASK-654's face (Phase M13), an original
 * layout in THE LAYOUT PASS's look (direction C, Hardware Modern): never another product's grid,
 * colours, lane art or display.
 *
 * - **The head**: which of the twelve patterns is shown and edited, how it is triggered, its step
 *   length and its steps; Mix and Swing large; and, live, the pattern the engine is playing (a
 *   note may pick another) and how many lanes it is playing now.
 * - **The pattern's tools**: randomise one, two or three lanes, mutate, copy to another pattern,
 *   clear — each one undo step, worked out by the device's own editor (`stutter_edit`).
 * - **The step grid** ([[StepGrid]]): the lanes, a family at a time (Time, Tone, Space, or all
 *   nineteen), read from the device's bank, the engine's step lit down it while the pattern is
 *   placed.
 * - **The sections**: the chosen lane's controls (with Fill and Clear), its mixer and its step
 *   locks; the chance layer the device always had; and the output.
 *
 * ⛔ Every control the device has is drawn here exactly once (`OWN_CONTROLS`), each through the
 * one door the knobs use (`onParam`). ⛔ The lanes' mixers and the per-step locks are the bank's:
 * each read from it (`stutter_grid`) and each move one undo step (`stutter_edit`) — a knob's when
 * it comes to rest ([[HeldControl]]).
 */

import type { TFunction } from 'i18next';
import { useCallback, useEffect, useId, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import type { ParamChanged } from '../../../bindings/ParamChanged';
import type { StutterEdit } from '../../../bindings/StutterEdit';
import type { StutterGridView } from '../../../bindings/StutterGridView';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { landParamChanged } from '../../../state/plugins';
import { IconButton } from '../../kit/IconButton';
import { IconMenu } from '../../kit/IconMenu';
import { Dropdown } from '../../kit/Dropdown';
import { Display, Group, LedWord } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';
import { whenOpenPanelFollows } from '../openPanel';
import { ltr } from '../../controls/figure';

import { Control, Controls } from './Control';
import { useControlLabel, useFound, type Found } from './controls';
import { HeldControl } from './Held';
import { useLive } from './live';
import { Sections } from './parts';
import { STUTTER, at } from './readings';
import { familyName, fillName, laneName, strengthName, type LaneFamily } from './labels';
import { blockStarts } from './seams';
import { GateSteps, LANE_KEYS, StepGrid } from './StepGrid';

import './m13c.css';

/** The device's type id. */
const TYPE = 'stutter';

/** How many patterns the bank holds. */
export const PATTERNS = 12;

/** ⛔ The lanes' families, each a slice of the grid at a time. */
export const LANE_FAMILIES = {
  time: [0, 1, 2, 3, 4, 5, 6, 7],
  tone: [8, 9, 10, 11, 16, 17],
  space: [12, 13, 14, 15, 18],
  all: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18],
} as const satisfies Record<LaneFamily, readonly number[]>;

/** ⛔ The face's sections. */
export type StutterSection = 'lane' | 'chance' | 'output';

/** ⛔ **Every control, where the face draws it** — each id exactly once. */
export const STUTTER_LAYOUT = {
  head: ['pattern_slot', 'trigger', 'step_length', 'steps'],
  main: ['mix', 'swing'],
  chance: ['density', 'slice', 'repeat', 'reverse', 'pitch', 'gate', 'filter'],
  output: ['mix_law', 'pan', 'output', 'seed', 'pattern_octave'],
  /** Each lane's own controls, by lane number (the device's `lane_controls`). */
  lanes: [
    [
      'repeat_size',
      'repeat_end',
      'repeat_decay',
      'repeat_pitch',
      'repeat_speed',
      'repeat_pattern',
      'repeat_scatter',
      'repeat_capture',
    ],
    ['reverse_size', 'reverse_mode'],
    ['gate_pattern', 'gate_rate', 'gate_smooth'],
    ['stop_time', 'start_time', 'stop_order', 'stop_curve'],
    ['stretch_speed', 'stretch_grain', 'stretch_jitter', 'stretch_window'],
    ['scratch_amount', 'scratch_speed', 'scratch_curve', 'scratch_fader', 'scratch_position'],
    ['pitch_shift', 'pitch_glide'],
    [
      'shuffle_min',
      'shuffle_max',
      'shuffle_range',
      'shuffle_chance',
      'shuffle_repeat',
      'shuffle_reverse',
    ],
    [
      'ring_frequency',
      'ring_depth',
      'ring_shape',
      'ring_spread',
      'ring_follow',
      'ring_lfo_rate',
      'ring_lfo_amount',
    ],
    ['crush_bits', 'crush_rate', 'crush_bit_mode', 'crush_rate_mode', 'crush_drive'],
    ['distortion_mode', 'distortion_drive', 'distortion_tone'],
    ['lane_filter_type', 'lane_cutoff', 'lane_resonance', 'vowel', 'vowel_blend'],
    ['phaser_rate', 'phaser_depth'],
    ['mod_mode', 'mod_rate', 'mod_depth'],
    ['delay_time', 'delay_feedback'],
    ['reverb_size', 'reverb_decay'],
    ['tuned_note', 'tuned_chord', 'tuned_feedback'],
    ['spectral_lines', 'spectral_time', 'spectral_feedback', 'spectral_spread'],
    ['level_volume', 'level_gain', 'level_pan', 'level_width', 'level_limiter'],
  ],
} as const;

interface Props {
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
}

/**
 * ⛔ **The bank, as the device holds it** — read as the face opens, after each of its own moves,
 * and whenever the open panel is read again (an undo, a redo, a peer's edit). ⚠ Only the newest
 * read lands.
 */
function useGrid(track: string, device: string) {
  const [grid, setGrid] = useState<StutterGridView | null>(null);
  const ticket = useRef(0);
  const read = useCallback(async () => {
    ticket.current += 1;
    const asked = ticket.current;
    const answer = await callBackend<StutterGridView | null>('stutter_grid', { track, device });
    if (asked === ticket.current && answer !== undefined) setGrid(answer);
  }, [track, device]);
  useEffect(() => {
    void read();
    return whenOpenPanelFollows(read);
  }, [read]);
  return [grid, read] as const;
}

export function StutterFace({ track, device, params, onParam }: Props) {
  const { t } = useTranslation();
  const found = useFound(params);
  const live = useLive(device);
  const panelId = `${useId()}-stutter`;
  const [grid, read] = useGrid(track, device);
  const [family, setFamily] = useState<LaneFamily>('time');
  const [lane, setLane] = useState(0);
  const [section, setSection] = useState<StutterSection>('lane');
  const [refusal, setRefusal] = useState<string | null>(null);
  const slot = found.get('pattern_slot');
  const shown = Math.min(Math.max(Math.round(slot?.param.value ?? 0), 0), PATTERNS - 1);
  const steps = Math.min(Math.max(Math.round(found.get('steps')?.param.value ?? 16), 1), 32);
  const placed = at(live.readings, STUTTER.placed);
  const playingPattern = at(live.readings, STUTTER.pattern);
  const playingStep = at(live.readings, STUTTER.step);
  const lanesPlaying = at(live.readings, STUTTER.lanesPlaying);
  const isPlaced = placed !== null && placed >= 0.5;
  const playhead =
    isPlaced && playingPattern === shown && playingStep !== null ? Math.round(playingStep) : null;

  const laneNames = LANE_KEYS.map((key) => laneName(t, key));
  const patternName = (n: number) => t('m13cFaces.stutter.patternN', { n: ltr(n + 1) });

  /** ⛔ One of the editor's moves — one undo step, or why not, in the backend's words. */
  const edit = async (move: StutterEdit): Promise<void> => {
    const { value, error } = await callBackendResult<ParamChanged | null>('stutter_edit', {
      track,
      device,
      edit: move,
    });
    setRefusal(error ?? null);
    if (value !== undefined && value !== null) landParamChanged(device, value);
    await read();
  };

  const laneControls = STUTTER_LAYOUT.lanes[lane] ?? [];
  const gatePattern = found.get('gate_pattern');
  const gateLabel = useControlLabel(
    gatePattern?.param ?? { labelKey: 'gatePattern', name: 'Gate Pattern' },
  );
  /** ⛔ The shown pattern's locks, by lane and the step their block starts on. */
  const locked = new Set(
    (grid?.locks ?? [])
      .filter((lock) => lock.pattern === shown)
      .map((lock) => `${String(lock.lane)}:${String(lock.step)}`),
  );

  return (
    <div className="wavelyne-m13c-face" data-testid={`face-${TYPE}`}>
      <div className="wavelyne-m13c-stage">
        <div className="wavelyne-m13c-head">
          <Controls ids={STUTTER_LAYOUT.head} found={found} onParam={onParam} prefix={TYPE} />
        </div>
        <div className="wavelyne-m13c-main" data-testid="stutter-main">
          <Controls ids={STUTTER_LAYOUT.main} found={found} onParam={onParam} prefix={TYPE} main />
        </div>
        {live.readings === null ? null : (
          <div className="wavelyne-m13c-live">
            <LedWord state={isPlaced ? 'on' : 'off'} testId="stutter-playing">
              {isPlaced && playingPattern !== null
                ? t('m13cFaces.stutter.playing', { pattern: patternName(playingPattern) })
                : t('transport.state.stopped')}
            </LedWord>
            {isPlaced ? (
              <Display
                label={t('m13cFaces.readings')}
                testId="stutter-readouts"
                readouts={[
                  {
                    label: t('m13cFaces.stutter.stepNow'),
                    value: playingStep === null ? '—' : ltr(Math.round(playingStep) + 1),
                    testId: 'stutter-step-now',
                  },
                  {
                    label: t('m13cFaces.stutter.lanesNow'),
                    value: lanesPlaying === null ? '—' : ltr(Math.round(lanesPlaying)),
                    testId: 'stutter-lanes-now',
                  },
                ]}
              />
            ) : null}
          </div>
        )}
      </div>
      <Group label={patternName(shown)} testId="stutter-pattern">
        <div className="wavelyne-m13c-toolbar">
          <IconMenu
            glyph="reroll"
            label={t('m13cFaces.stutter.randomise')}
            testId="stutter-randomise"
            items={([1, 2, 3] as const).map((strength) => ({
              id: String(strength),
              label: strengthName(t, strength),
              onSelect: () => void edit({ do: 'randomise', pattern: shown, strength }),
            }))}
          />
          <IconButton
            glyph="deviation"
            label={t('m13cFaces.stutter.mutate')}
            testId="stutter-mutate"
            onClick={() => void edit({ do: 'mutate', pattern: shown })}
          />
          <IconMenu
            glyph="copy"
            label={t('m13cFaces.stutter.copyTo')}
            testId="stutter-copy"
            items={Array.from({ length: PATTERNS }, (_, to) => to)
              .filter((to) => to !== shown)
              .map((to) => ({
                id: String(to),
                label: patternName(to),
                onSelect: () => void edit({ do: 'copy', from: shown, to }),
              }))}
          />
          <IconButton
            glyph="trash"
            label={t('m13cFaces.stutter.clearPattern')}
            testId="stutter-clear-pattern"
            onClick={() => void edit({ do: 'clearPattern', pattern: shown })}
          />
          <Segmented
            label={t('m13cFaces.stutter.family')}
            testId="stutter-family"
            value={family}
            options={(['time', 'tone', 'space', 'all'] as const).map((value) => ({
              value,
              label: familyName(t, value),
            }))}
            onChange={setFamily}
          />
        </div>
        <StepGrid
          pattern={grid?.patterns[shown] ?? null}
          lanes={LANE_FAMILIES[family]}
          names={laneNames}
          steps={steps}
          playing={playhead}
          chosen={lane}
          locked={locked}
          onChoose={(next) => {
            setLane(next);
            setSection('lane');
          }}
          onToggle={(which, step) => void edit({ do: 'toggle', pattern: shown, lane: which, step })}
        />
        {refusal !== null ? (
          <p className="wavelyne-m13c-said" role="alert" data-testid="stutter-refusal">
            {refusal}
          </p>
        ) : null}
      </Group>
      <Sections
        label={t('m13cFaces.sections')}
        value={section}
        onChange={setSection}
        panelId={panelId}
        testId="stutter-sections"
        sections={[
          { value: 'lane', label: laneNames[lane] ?? '' },
          { value: 'chance', label: t('m13cFaces.stutter.sections.chance') },
          { value: 'output', label: t('controlLabels.output') },
        ]}
      >
        {section === 'lane' ? (
          <div className="wavelyne-m13c-row" data-testid="stutter-lane-controls">
            {laneControls.map((id) => {
              const control = found.get(id);
              if (control === undefined) return null;
              if (id === 'gate_pattern') {
                return (
                  <GateSteps
                    key={id}
                    value={control.param.value}
                    label={gateLabel}
                    testId={`${TYPE}-param-${id}`}
                    onChange={(mask) => onParam(control.index, mask)}
                  />
                );
              }
              return <Control key={id} found={control} onParam={onParam} prefix={TYPE} />;
            })}
            <span className="wavelyne-m13c-toolbar">
              <IconMenu
                glyph="paint"
                label={t('m13cFaces.stutter.fill')}
                testId="stutter-fill"
                items={([1, 2, 4, 8] as const).map((every) => ({
                  id: String(every),
                  label: fillName(t, every),
                  onSelect: () => void edit({ do: 'fill', pattern: shown, lane, every }),
                }))}
              />
              <IconButton
                glyph="erase"
                label={t('m13cFaces.stutter.clearLane')}
                testId="stutter-clear-lane"
                onClick={() => void edit({ do: 'clear', pattern: shown, lane })}
              />
            </span>
          </div>
        ) : null}
        {section === 'lane' && grid !== null ? (
          <LaneBank
            grid={grid}
            pattern={shown}
            lane={lane}
            steps={steps}
            controls={laneControls}
            found={found}
            edit={edit}
          />
        ) : null}
        {section === 'chance' ? (
          <>
            <p className="wavelyne-m13c-note">{t('m13cFaces.stutter.chanceAbout')}</p>
            <div className="wavelyne-m13c-row">
              <Controls ids={STUTTER_LAYOUT.chance} found={found} onParam={onParam} prefix={TYPE} />
            </div>
          </>
        ) : null}
        {section === 'output' ? (
          <div className="wavelyne-m13c-row">
            <Controls ids={STUTTER_LAYOUT.output} found={found} onParam={onParam} prefix={TYPE} />
          </div>
        ) : null}
      </Sections>
    </div>
  );
}

/**
 * ⛔⛔ **THE CHOSEN LANE'S MIXER AND ITS STEP LOCKS** — the bank's own, each move one undo step
 * through `stutter_edit`.
 *
 * - **The mixer**: the lane's filter, its corner and resonance, its mix, pan and level, and its
 *   timing (Even, Triplet, Dotted, Free) — as the device plays the lane.
 * - **The locks**: a step of the lane's (a block's start, where the device reads a lock) picked,
 *   then the lane's control it holds and the value it holds it at for the whole block — or
 *   nothing held. A painted grid cell under a lock is marked (`data-locked`).
 */
function LaneBank({
  grid,
  pattern,
  lane,
  steps,
  controls,
  found,
  edit,
}: {
  readonly grid: StutterGridView;
  readonly pattern: number;
  readonly lane: number;
  readonly steps: number;
  /** The lane's controls' ids, in the device's lock-slot order. */
  readonly controls: readonly string[];
  readonly found: ReadonlyMap<string, Found>;
  readonly edit: (move: StutterEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  const [picked, setPicked] = useState<number | null>(null);
  const mixer = grid.mixers[lane] ?? [];
  const shown = grid.patterns[pattern];
  const starts = blockStarts(shown?.on[lane] ?? 0, shown?.start[lane] ?? 0, steps);
  const step = picked !== null && starts.includes(picked) ? picked : (starts[0] ?? null);
  const lock =
    step === null
      ? undefined
      : grid.locks.find(
          (each) => each.pattern === pattern && each.lane === lane && each.step === step,
        );
  const stepName = (at: number) => t('m13cFaces.stutter.step', { step: ltr(at + 1) });
  return (
    <>
      <Group label={t('m13cSeams.stutter.mixer')} testId="stutter-mixer">
        <div className="wavelyne-m13c-row">
          {mixer.map((param, field) => (
            <HeldControl
              key={`${String(lane)}-${param.id}`}
              param={param}
              testId={`stutter-mixer-${param.id}`}
              onWrite={(value) => edit({ do: 'mixer', lane, field, value })}
            />
          ))}
        </div>
      </Group>
      <Group label={t('m13cSeams.stutter.locks')} testId="stutter-locks">
        <p className="wavelyne-m13c-note">{t('m13cSeams.stutter.locksAbout')}</p>
        {step === null ? (
          <p className="wavelyne-m13c-note" data-testid="stutter-locks-empty">
            {t('m13cSeams.stutter.locksEmpty')}
          </p>
        ) : (
          <div className="wavelyne-m13c-row">
            <Dropdown
              label={t('m13cSeams.stutter.lockStep')}
              testId="stutter-lock-step"
              value={String(step)}
              options={starts.map((at) => ({ value: String(at), label: stepName(at) }))}
              onChange={(next) => setPicked(Number(next))}
            />
            <Dropdown
              label={t('m13cSeams.stutter.lockControl')}
              testId="stutter-lock-control"
              value={lock === undefined ? UNLOCKED : String(lock.slot)}
              options={[
                { value: UNLOCKED, label: t('m13cSeams.stutter.unlocked') },
                ...controls.flatMap((id, slot) => {
                  const control = found.get(id);
                  return control === undefined
                    ? []
                    : [{ value: String(slot), label: controlName(t, control.param) }];
                }),
              ]}
              onChange={(next) => {
                if (next === UNLOCKED) {
                  void edit({ do: 'unlock', pattern, lane, step });
                  return;
                }
                const slot = Number(next);
                const control = found.get(controls[slot] ?? '');
                if (control === undefined) return;
                // ⚠ Held first at the knob's own value: the lock is silent until it is turned.
                void edit({ do: 'lock', pattern, lane, step, slot, value: control.param.value });
              }}
            />
            {lock === undefined ? null : (
              <HeldControl
                key={`${String(lock.step)}-${String(lock.slot)}`}
                param={lock.control}
                testId="stutter-lock-value"
                onWrite={(value) =>
                  edit({ do: 'lock', pattern, lane, step: lock.step, slot: lock.slot, value })
                }
              />
            )}
            {lock?.moving === true ? (
              <p className="wavelyne-m13c-note" data-testid="stutter-lock-moving">
                {t('m13cSeams.stutter.lockMoving')}
              </p>
            ) : null}
          </div>
        )}
      </Group>
    </>
  );
}

/** The lock dropdown's "nothing held". */
const UNLOCKED = 'none';

/** A control's name in the producer's language, as the panel says it. */
function controlName(t: TFunction, param: PanelParam): string {
  return t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
}
