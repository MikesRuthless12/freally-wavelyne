/**
 * ⛔⛔ **WAVELYNE STUTTER'S STEP GRID** — TASK-654: the pattern's lanes as rows of steps, read
 * from the device's own bank (`stutter_grid`), each step a toggle — pressed, a one-step block is
 * painted there, or the block under it is taken away (`stutter_edit`) — a block's first step
 * marked, and the step the ENGINE is playing lit down the grid while the pattern is placed.
 *
 * - **The lanes**: a radio group down the start side picks the lane whose controls the face shows;
 *   Up and Down move and pick.
 * - **The steps**: one tab stop for the whole grid; the arrows move (Left and Right along a lane,
 *   Up and Down between lanes), Home and End to a lane's ends, Enter or Space toggles.
 * - **The locks**: a block whose start holds a lock is marked on that step (`data-locked`), and its
 *   name says so.
 *
 * ⚠ Time runs left to right in every language, as the roll's does (MASTER rule 8). ⚠ Nothing on
 * this grid moves on its own: the playhead is the engine's step, drawn as it reports it.
 */

import { useRef, useState, type KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';

import type { StutterPatternView } from '../../../bindings/StutterPatternView';
import { ltr } from '../../controls/figure';
import { pageIsRtl } from '../../kit/layer';

/** ⛔ The nineteen lanes' keys, in the device's own numbering. */
export const LANE_KEYS = [
  'repeat',
  'reverse',
  'gate',
  'tapeStop',
  'halfTime',
  'scratch',
  'pitch',
  'shuffle',
  'ring',
  'crush',
  'distortion',
  'filter',
  'phaser',
  'modulation',
  'delay',
  'reverb',
  'tuned',
  'spectral',
  'level',
] as const;
export type LaneKey = (typeof LANE_KEYS)[number];

/** A step's bit in a lane's mask. */
function has(mask: number | undefined, step: number): boolean {
  return mask !== undefined && (mask & (2 ** step)) !== 0;
}

export function StepGrid({
  pattern,
  lanes,
  names,
  steps,
  playing,
  chosen,
  locked,
  onChoose,
  onToggle,
}: {
  /** The pattern's lanes, as the device holds them — `null` before the bank has been read. */
  readonly pattern: StutterPatternView | null;
  /** Which lanes to draw, by number, in order. */
  readonly lanes: readonly number[];
  /** Every lane's name, by number. */
  readonly names: readonly string[];
  /** How many steps the pattern has. */
  readonly steps: number;
  /** ⛔ The step the engine is playing on this pattern, or `null`. */
  readonly playing: number | null;
  /** The lane whose controls are shown. */
  readonly chosen: number;
  /** ⛔ The blocks holding a lock, as `<lane>:<step>` of the step each starts on. */
  readonly locked?: ReadonlySet<string> | undefined;
  readonly onChoose: (lane: number) => void;
  readonly onToggle: (lane: number, step: number) => void;
}) {
  const { t } = useTranslation();
  const [focus, setFocus] = useState<{ row: number; step: number }>({ row: 0, step: 0 });
  const cells = useRef(new Map<string, HTMLButtonElement>());
  const radios = useRef<(HTMLButtonElement | null)[]>([]);
  const row = Math.min(focus.row, Math.max(lanes.length - 1, 0));
  const step = Math.min(focus.step, Math.max(steps - 1, 0));
  const columns = Array.from({ length: steps }, (_, at) => at);

  const moveTo = (nextRow: number, nextStep: number) => {
    const r = Math.min(Math.max(nextRow, 0), lanes.length - 1);
    const s = Math.min(Math.max(nextStep, 0), steps - 1);
    setFocus({ row: r, step: s });
    cells.current.get(`${String(r)}:${String(s)}`)?.focus();
  };
  const onCellKey = (event: KeyboardEvent<HTMLButtonElement>) => {
    const moves: Record<string, () => void> = {
      ArrowLeft: () => moveTo(row, step - 1),
      ArrowRight: () => moveTo(row, step + 1),
      ArrowUp: () => moveTo(row - 1, step),
      ArrowDown: () => moveTo(row + 1, step),
      Home: () => moveTo(row, 0),
      End: () => moveTo(row, steps - 1),
    };
    const move = moves[event.key];
    if (move === undefined) return;
    event.preventDefault();
    move();
  };
  const onRadioKey = (event: KeyboardEvent<HTMLButtonElement>, at: number) => {
    // ⚠ The lane list runs down the page; Left and Right follow the page's direction too.
    const back = pageIsRtl() ? 'ArrowRight' : 'ArrowLeft';
    const forward = pageIsRtl() ? 'ArrowLeft' : 'ArrowRight';
    let next: number | null = null;
    if (event.key === 'ArrowDown' || event.key === forward) next = at + 1;
    else if (event.key === 'ArrowUp' || event.key === back) next = at - 1;
    else if (event.key === 'Home') next = 0;
    else if (event.key === 'End') next = lanes.length - 1;
    if (next === null) return;
    event.preventDefault();
    const wrapped = (next + lanes.length) % lanes.length;
    const lane = lanes[wrapped];
    if (lane === undefined) return;
    radios.current[wrapped]?.focus();
    onChoose(lane);
  };
  const chosenShown = lanes.includes(chosen);

  return (
    <div className="wavelyne-m13c-grid" data-testid="stutter-grid">
      <div
        className="wavelyne-m13c-lanes"
        role="radiogroup"
        aria-label={t('m13cFaces.stutter.laneToEdit')}
        data-testid="stutter-lanes"
      >
        {/* ⚠ Beside the step numbers' row, so each name sits level with its steps. */}
        <span className="wavelyne-m13c-grid-corner" aria-hidden="true" />
        {lanes.map((lane, at) => {
          const picked = lane === chosen;
          return (
            <button
              key={lane}
              ref={(element) => {
                radios.current[at] = element;
              }}
              type="button"
              role="radio"
              className="wavelyne-m13c-lane"
              aria-checked={picked}
              tabIndex={picked || (!chosenShown && at === 0) ? 0 : -1}
              data-testid={`stutter-lane-${LANE_KEYS[lane] ?? lane}`}
              data-used={(pattern?.on[lane] ?? 0) !== 0}
              onClick={() => onChoose(lane)}
              onKeyDown={(event) => onRadioKey(event, at)}
            >
              {names[lane]}
            </button>
          );
        })}
      </div>
      {pattern === null ? null : (
        <div className="wavelyne-m13c-steps" data-testid="stutter-steps">
          <div className="wavelyne-m13c-steps-numbers" aria-hidden="true">
            {columns.map((at) => (
              <span
                key={at}
                className="wavelyne-m13c-step-number"
                data-beat={at % 4 === 0}
                data-now={playing === at}
              >
                {at + 1}
              </span>
            ))}
          </div>
          {lanes.map((lane, r) => (
            <div
              key={lane}
              role="group"
              aria-label={names[lane]}
              className="wavelyne-m13c-steps-row"
              data-testid={`stutter-row-${LANE_KEYS[lane] ?? lane}`}
            >
              {columns.map((at) => {
                const on = has(pattern.on[lane], at);
                const lock = on && locked?.has(`${String(lane)}:${String(at)}`) === true;
                return (
                  <button
                    key={at}
                    ref={(element) => {
                      const key = `${String(r)}:${String(at)}`;
                      if (element === null) cells.current.delete(key);
                      else cells.current.set(key, element);
                    }}
                    type="button"
                    className="wavelyne-m13c-cell"
                    aria-pressed={on}
                    aria-label={
                      lock
                        ? t('m13cSeams.stutter.stepLocked', { step: ltr(at + 1) })
                        : t('m13cFaces.stutter.step', { step: ltr(at + 1) })
                    }
                    tabIndex={r === row && at === step ? 0 : -1}
                    data-testid={`stutter-cell-${String(lane)}-${String(at)}`}
                    data-start={on && has(pattern.start[lane], at)}
                    data-locked={lock}
                    data-beat={at % 4 === 0}
                    data-now={playing === at}
                    onFocus={() => setFocus({ row: r, step: at })}
                    onKeyDown={onCellKey}
                    onClick={() => onToggle(lane, at)}
                  />
                );
              })}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

/**
 * ⛔ **THE GATE LANE'S SIXTEEN STEPS** — its Gate Pattern control (a step a bit), drawn as sixteen
 * toggles rather than a knob over a number nobody can read; each press writes the whole pattern
 * through the knobs' door.
 */
export function GateSteps({
  value,
  label,
  onChange,
  testId,
}: {
  readonly value: number;
  readonly label: string;
  readonly onChange: (value: number) => void;
  readonly testId: string;
}) {
  const { t } = useTranslation();
  const mask = Math.round(value);
  return (
    <span className="wavelyne-m13c-control" data-kind="gate-steps">
      <span className="wavelyne-kit-eng wavelyne-m13c-name" aria-hidden="true">
        {label}
      </span>
      <span
        className="wavelyne-m13c-gate-steps"
        role="group"
        aria-label={label}
        data-testid={testId}
      >
        {Array.from({ length: 16 }, (_, bit) => {
          const on = (mask & (1 << bit)) !== 0;
          return (
            <button
              key={bit}
              type="button"
              className="wavelyne-m13c-cell"
              aria-pressed={on}
              aria-label={t('m13cFaces.stutter.step', { step: ltr(bit + 1) })}
              data-beat={bit % 4 === 0}
              data-testid={`${testId}-${String(bit)}`}
              onClick={() => onChange(on ? mask & ~(1 << bit) : mask | (1 << bit))}
            />
          );
        })}
      </span>
    </span>
  );
}
