/**
 * ⛔⛔ **WAVELYNE GLIDE'S FACE: THE SLIDE LANE** — TASK-449 (Freally Playmaker's plan, its FR-012:
 * *"A per-step lane (1–4 bars, 1/16 – 1/4 grid) where each step is Slide, Hold, or Skip, with
 * per-step time scale 25–400 %"*).
 *
 * ▶ Under the panel's own controls (the rule, the time, the curve, the bend range — the knobs a
 * producer turns and automates):
 *
 * - **The bars and the step**, the panel's own Lane Bars and Lane Grid, chosen here too (one undo
 *   each, as a knob's turn).
 * - **The lane**: one step per grid step of the bars chosen, each drawn as what it does — a ramp
 *   (Slide), a level line (Hold), a gap (Skip). A click, Enter or Space moves it on to the next of
 *   the three; the arrows move between the steps (left to right in time, in every language, as
 *   the roll's time axis runs), Home and End go to the ends.
 * - **The chosen step's time**, 25–400 % of the slide.
 * - ⚠ **The rule, said**: the lane's Slide and Skip decide where slides go only while Slide On is
 *   *Marked In The Lane*; the face says so, and offers to turn it there.
 *
 * ⛔ **Every change is the whole lane, one undo step** (`glide_lane_set`), built on the lane the
 * face read (`basedOn`) and read back from the device after it lands; one the device answers
 * "moved" is read again and the change put once more on what it holds, quietly. ⚠ Each gesture
 * writes a VALUE (the step's next state as the face showed it), never "the next one", so a change
 * sent again means what the click meant.
 */

import { useCallback, useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';

import type { GlideLane } from '../../bindings/GlideLane';
import type { LaneStep } from '../../bindings/LaneStep';
import type { NoteFaceAnswer } from '../../bindings/NoteFaceAnswer';
import type { PanelParam } from '../../bindings/PanelParam';
import { callBackend } from '../../lib/backend';
import { landParamChanged } from '../../state/plugins';
import { clamp } from '../controls/gesture';
import { IconButton } from '../kit/IconButton';
import { NumberField } from '../kit/NumberField';
import { Group } from '../kit/Panel';
import { Segmented } from '../kit/Segmented';

import { choiceOptions } from './choices';

import './glide.css';

/** How many steps a bar holds at each Lane Grid choice (1/16, 1/8, 1/4). */
const STEPS_PER_BAR = [16, 8, 4] as const;
/** ⛔ What a step becomes when it is pressed: Slide → Hold → Skip → Slide. */
const NEXT_STEP: Record<LaneStep, LaneStep> = { slide: 'hold', hold: 'skip', skip: 'slide' };
/** Slide On's *Marked In The Lane*. */
const LANE_RULE = 5;

interface Props {
  readonly track: string;
  readonly device: string;
  /** The device's controls, as the panel holds them. */
  readonly params: readonly PanelParam[];
  /** Turns one of the device's controls, as the panel's knobs do. */
  readonly onParam: (index: number, value: number) => void;
}

/** A step's picture: a ramp, a level line, a gap. */
function StepShape({ step }: { readonly step: LaneStep }) {
  return (
    <svg className="wavelyne-glide-shape" viewBox="0 0 16 16" aria-hidden="true">
      {step === 'slide' && <path d="M2 13 L14 3" />}
      {step === 'hold' && <path d="M2 8 L14 8" />}
      {step === 'skip' && <circle cx="8" cy="8" r="1.5" />}
    </svg>
  );
}

export function GlideFace({ track, device, params, onParam }: Props) {
  const { t } = useTranslation();
  const [lane, setLane] = useState<GlideLane | null>(null);
  const [chosen, setChosen] = useState(0);
  const [refused, setRefused] = useState(false);
  const shown = useRef<GlideLane | null>(null);
  const cells = useRef<(HTMLButtonElement | null)[]>([]);

  const indexOf = (id: string): number => params.findIndex((param) => param.id === id);
  const barsAt = indexOf('lane_bars');
  const gridAt = indexOf('lane_grid');
  const ruleAt = indexOf('rule');
  const bars = clamp(Math.round(params[barsAt]?.value ?? 1), 1, 4);
  const grid = clamp(Math.round(params[gridAt]?.value ?? 0), 0, 2);
  const rule = Math.round(params[ruleAt]?.value ?? LANE_RULE);
  const perBar = STEPS_PER_BAR[grid] ?? 16;
  const count = bars * perBar;
  const at = Math.min(chosen, count - 1);

  const read = useCallback(async (): Promise<GlideLane | null> => {
    const answer =
      (await callBackend<GlideLane | null>('glide_lane_get', { track, device })) ?? null;
    shown.current = answer;
    setLane(answer);
    return answer;
  }, [track, device]);

  useEffect(() => {
    void read();
  }, [read]);

  /** ⛔ The lane written whole, on the lane the face read — once more if it moved. */
  const write = async (change: (held: GlideLane) => GlideLane): Promise<void> => {
    let basedOn = shown.current;
    for (let attempt = 0; attempt < 2 && basedOn !== null; attempt += 1) {
      const next = change(basedOn);
      shown.current = next;
      setLane(next);
      const answer = await callBackend<NoteFaceAnswer>('glide_lane_set', {
        track,
        device,
        basedOn,
        lane: next,
      });
      if (answer === undefined) {
        setRefused(true);
        await read();
        return;
      }
      if (!('moved' in answer)) {
        setRefused(false);
        landParamChanged(device, answer);
        // ⚠ What is shown is what the device holds: read back after every edit.
        await read();
        return;
      }
      basedOn = await read();
    }
  };

  const setStep = (index: number, to: LaneStep): void => {
    void write((held) => ({
      ...held,
      steps: held.steps.map((one, step) => (step === index ? to : one)),
    }));
  };

  const focusCell = (index: number): void => {
    setChosen(index);
    cells.current[index]?.focus();
  };

  const onLaneKeyDown = (event: KeyboardEvent<HTMLDivElement>): void => {
    const from = cells.current.findIndex((cell) => cell === event.target);
    if (from < 0) return;
    let to: number | null = null;
    // ⚠ Time runs left to right in every language: the arrows are the lane's, not the page's.
    if (event.key === 'ArrowRight') to = Math.min(count - 1, from + 1);
    else if (event.key === 'ArrowLeft') to = Math.max(0, from - 1);
    else if (event.key === 'Home') to = 0;
    else if (event.key === 'End') to = count - 1;
    if (to === null) return;
    event.preventDefault();
    event.stopPropagation();
    focusCell(to);
  };

  // ⛔ The grid's choices in the producer's language (`choices.ts`), its INDEX still the value.
  const gridParam = params[gridAt];
  const gridOptions =
    gridParam === undefined
      ? ['1/16', '1/8', '1/4'].map((label, index) => ({ value: String(index), label }))
      : choiceOptions(t, gridParam);
  const scale = lane?.scale[at] ?? 100;

  return (
    <div className="wavelyne-glide-face" data-testid={`glide-face-${device}`}>
      <Group label={t('glide.lane')} testId="glide-lane">
        <div className="wavelyne-glide-bar-row">
          <Segmented<string>
            label={t('controlLabels.laneBars')}
            showLabel
            value={String(bars)}
            testId="glide-bars"
            options={[1, 2, 3, 4].map((n) => ({ value: String(n), label: String(n) }))}
            onChange={(value) => {
              if (barsAt >= 0) onParam(barsAt, Number(value));
            }}
          />
          <Segmented<string>
            label={t('controlLabels.laneGrid')}
            showLabel
            value={String(grid)}
            testId="glide-grid"
            options={gridOptions}
            onChange={(value) => {
              if (gridAt >= 0) onParam(gridAt, Number(value));
            }}
          />
          <NumberField
            label={t('glide.time', { n: at + 1 })}
            value={Math.round(scale)}
            min={25}
            max={400}
            unit="%"
            width="4.6em"
            testId="glide-step-time"
            disabled={lane === null}
            onCommit={(percent) => {
              void write((held) => ({
                ...held,
                scale: held.scale.map((one, step) => (step === at ? percent : one)),
              }));
            }}
          />
        </div>
        {rule !== LANE_RULE && (
          <div className="wavelyne-glide-rule" data-testid="glide-rule-note">
            <p className="wavelyne-glide-note">
              {t('glide.ruleNote', { control: t('controlLabels.slideOn') })}
            </p>
            <IconButton
              glyph="confirm"
              label={t('glide.useLane')}
              testId="glide-use-lane"
              onClick={() => {
                if (ruleAt >= 0) onParam(ruleAt, LANE_RULE);
              }}
            />
          </div>
        )}
        {lane !== null && (
          <div className="wavelyne-glide-lane" onKeyDown={onLaneKeyDown}>
            {Array.from({ length: bars }, (_, bar) => (
              <div
                key={`bar-${String(bar)}`}
                role="group"
                aria-label={t('glide.bar', { n: bar + 1 })}
                className="wavelyne-glide-bar"
              >
                {Array.from({ length: perBar }, (_, inBar) => {
                  const index = bar * perBar + inBar;
                  const step = lane.steps[index] ?? 'slide';
                  const name = t('glide.step', {
                    bar: bar + 1,
                    n: inBar + 1,
                    state: t(`glide.steps.${step}`),
                  });
                  return (
                    <button
                      key={`step-${String(index)}`}
                      ref={(element) => {
                        cells.current[index] = element;
                      }}
                      type="button"
                      className="wavelyne-glide-step"
                      data-value={step}
                      data-beat={inBar % (perBar / 4) === 0 ? 'true' : undefined}
                      data-testid={`glide-step-${String(index + 1)}`}
                      aria-label={name}
                      data-tip={name}
                      tabIndex={index === at ? 0 : -1}
                      onFocus={() => {
                        setChosen(index);
                      }}
                      onClick={() => {
                        setChosen(index);
                        setStep(index, NEXT_STEP[step]);
                      }}
                    >
                      <StepShape step={step} />
                    </button>
                  );
                })}
              </div>
            ))}
          </div>
        )}
      </Group>
      {refused && (
        <p className="wavelyne-glide-note" role="status">
          {t('glide.refused')}
        </p>
      )}
    </div>
  );
}
