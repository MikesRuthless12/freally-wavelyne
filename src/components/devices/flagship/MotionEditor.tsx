/**
 * ⛔⛔ **THE MODULATION BLOCK, DRAWN AND EDITED** — TASK-654: what Wavelyne Phaser's and Wavelyne
 * Filter's controls cannot hold (the rhythm's pattern, the sixteen steps, the drawn cycle), read
 * from the device (`motion_block_get`) and written back whole, **one undo step a gesture**
 * (`motion_block_set`), the siren's way:
 *
 * - **built on the block the face read** (`basedOn`): one the device answers *moved* — an undo or a
 *   peer landed first — is read again and the change made once more on it, never written over it;
 * - **read again whenever the project moves under it** (`whenOpenPanelFollows`): an undo, a redo,
 *   a peer's edit;
 * - **a drag is one write**, at its end; the keys write each press, as a knob's do.
 *
 * ⛔ What is drawn is what the device plays (`motion.ts`: an empty pattern fires every slot, empty
 * steps are the default stair, an empty cycle is a sine). Nothing here moves on its own.
 *
 * ⚠ Generic: any device on the shared modulation engine can use it.
 */

import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';

import type { ParamChanged } from '../../../bindings/ParamChanged';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { useFaces } from '../../../state/faces';
import { landParamChanged } from '../../../state/plugins';
import { Glyph } from '../../glyphs/Glyph';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton } from '../../kit/IconButton';
import { pageIsRtl } from '../../kit/layer';
import { whenOpenPanelFollows } from '../openPanel';

import {
  LAWS,
  MAX_POINTS,
  MAX_STEPS,
  drawnAt,
  fires,
  pointsOf,
  slotCount,
  stepAt,
  widestGap,
  withPointAdded,
  withPointLaw,
  withPointMoved,
  withPointRemoved,
  withSlot,
  withStep,
  type Law,
  type MotionBlock,
} from './motion';

/** What `motion_block_set` answers: the panel as the write left it, or the quiet *moved*. */
type MotionAnswer = ParamChanged | { readonly moved: true };

/** A change to the block, or `null` for none. */
export type BlockChange = (block: MotionBlock) => MotionBlock | null;

export interface MotionBlockState {
  /** The block as the device holds it, or `null` before the first read (and with no engine). */
  readonly block: MotionBlock | null;
  /** ⛔ One undo step: the change, on the block the face read. */
  readonly write: (change: BlockChange) => Promise<void>;
  /** The backend's sentence for a refused write, or `null`. */
  readonly refused: string | null;
}

/** ⛔ **The block, read and written** — one per face, shared by its editors. */
export function useMotionBlock(track: string, device: string): MotionBlockState {
  const [block, setBlock] = useState<MotionBlock | null>(null);
  const [refused, setRefused] = useState<string | null>(null);
  const shown = useRef<MotionBlock | null>(null);
  /** ⚠ Which read is the newest, so an older answer landing late never draws the older block. */
  const ticket = useRef(0);

  const read = useCallback(async (): Promise<MotionBlock | null> => {
    ticket.current += 1;
    const asked = ticket.current;
    const held =
      (await callBackend<MotionBlock | null>('motion_block_get', { track, device })) ?? null;
    if (asked === ticket.current) {
      shown.current = held;
      setBlock(held);
    }
    return held;
  }, [track, device]);

  useEffect(() => {
    void read();
    return whenOpenPanelFollows(async () => {
      await read();
    });
  }, [read]);

  const write = useCallback(
    async (change: BlockChange): Promise<void> => {
      let basedOn = shown.current;
      for (let attempt = 0; attempt < 2 && basedOn !== null; attempt += 1) {
        const next = change(basedOn);
        if (next === null) return;
        // ⚠ The write takes a ticket too, so a read asked before it is dropped rather than drawn.
        ticket.current += 1;
        shown.current = next;
        setBlock(next);
        const { value: answer, error } = await callBackendResult<MotionAnswer>(
          'motion_block_set',
          { track, device, basedOn, block: next },
        );
        if (answer === undefined) {
          setRefused(error ?? null);
          await read();
          return;
        }
        if (!('moved' in answer)) {
          setRefused(null);
          landParamChanged(device, answer);
          return;
        }
        basedOn = await read();
      }
    },
    [track, device, read],
  );

  return { block, write, refused };
}

/** The meter the device runs to: its beats a bar and the note a beat is, from the engine's face. */
function useMeter(device: string): readonly [number, number] {
  const beats = useFaces((state) => state.faces[device]?.beatsPerBar ?? 4);
  const unit = useFaces((state) => state.faces[device]?.beatUnit ?? 4);
  return [beats, unit];
}

/**
 * ⛔⛔ **THE RHYTHM'S PATTERN** — a cell a slot of the grid, a row a bar; a lit cell fires an LFO
 * cycle. ⚠ One tab stop; the arrows move between cells (mirrored right to left), Space or Enter
 * switches one, Home and End go to the ends.
 */
export function RhythmPattern({
  device,
  state,
  grid,
  bars,
  testId,
}: {
  readonly device: string;
  readonly state: MotionBlockState;
  readonly grid: number;
  readonly bars: number;
  readonly testId: string;
}) {
  const { t } = useTranslation();
  const [beats, unit] = useMeter(device);
  const count = slotCount(grid, bars, beats, unit);
  const perBar = Math.max(1, Math.round(count / Math.max(1, Math.round(bars))));
  const [focus, setFocus] = useState(0);
  const cells = useRef<(HTMLButtonElement | null)[]>([]);
  const block = state.block;
  if (block === null) return null;

  const toggle = (at: number) => void state.write((held) => withSlot(held, count, at));
  const move = (to: number) => {
    const at = Math.min(count - 1, Math.max(0, to));
    setFocus(at);
    cells.current[at]?.focus();
  };
  const onKeyDown = (event: KeyboardEvent, at: number) => {
    const rtl = pageIsRtl();
    const next: Record<string, number> = {
      [rtl ? 'ArrowLeft' : 'ArrowRight']: at + 1,
      [rtl ? 'ArrowRight' : 'ArrowLeft']: at - 1,
      ArrowDown: at + perBar,
      ArrowUp: at - perBar,
      Home: 0,
      End: count - 1,
    };
    const to = next[event.key];
    if (to === undefined) return;
    event.preventDefault();
    move(to);
  };

  const rows = Array.from({ length: Math.ceil(count / perBar) }, (_, bar) => bar);
  return (
    <div
      className="wavelyne-fp-pattern"
      role="group"
      aria-label={t('m13Faces.pattern')}
      data-testid={testId}
    >
      {rows.map((bar) => (
        <div key={bar} className="wavelyne-fp-pattern-bar" role="group" aria-label={t('m13Faces.barN', { n: bar + 1 })}>
          {Array.from({ length: Math.min(perBar, count - bar * perBar) }, (_, step) => {
            const at = bar * perBar + step;
            const on = fires(block, at);
            return (
              <button
                key={at}
                ref={(element) => {
                  cells.current[at] = element;
                }}
                type="button"
                className="wavelyne-fp-cell"
                aria-pressed={on}
                aria-label={t('m13Faces.slotN', { bar: bar + 1, n: step + 1 })}
                data-testid={`${testId}-${String(at)}`}
                tabIndex={at === Math.min(focus, count - 1) ? 0 : -1}
                onFocus={() => setFocus(at)}
                onClick={() => toggle(at)}
                onKeyDown={(event) => onKeyDown(event, at)}
              />
            );
          })}
        </div>
      ))}
    </div>
  );
}

/** A step's value as its slider says it. */
function stepText(value: number, random: boolean, t: (key: string) => string): string {
  if (random) return t('m13Faces.randomStep');
  const percent = Math.round(value * 100);
  return `${percent > 0 ? '+' : ''}${String(percent)} %`;
}

/** The value a pointer at `clientY` sets on a column `rect` tall: top +1, bottom −1. */
function valueAtY(rect: DOMRect, clientY: number): number {
  const share = rect.height > 0 ? (clientY - rect.top) / rect.height : 0.5;
  return Math.min(1, Math.max(-1, 1 - 2 * share));
}

/**
 * ⛔⛔ **THE STEPS** — `count` columns, each a slider from −1 to 1 drawn from the middle, and a
 * switch under it that makes the step roll a fresh value each pass. A drag sets one step (one
 * write, at its end); the keys move it (↑ ↓ a twentieth, Page Up / Down a quarter, Home / End the
 * ends).
 */
export function StepsEditor({
  state,
  count,
  testId,
}: {
  readonly state: MotionBlockState;
  readonly count: number;
  readonly testId: string;
}) {
  const { t } = useTranslation();
  const [dragging, setDragging] = useState<{ at: number; value: number } | null>(null);
  const block = state.block;
  if (block === null) return null;
  const shown = Math.min(MAX_STEPS, Math.max(1, Math.round(count)));

  const set = (at: number, value: number) =>
    void state.write((held) => withStep(held, at, (step) => ({ ...step, value })));
  const onKeyDown = (event: KeyboardEvent, at: number, value: number) => {
    const steps: Record<string, number> = {
      ArrowUp: value + 0.05,
      ArrowRight: value + 0.05,
      ArrowDown: value - 0.05,
      ArrowLeft: value - 0.05,
      PageUp: value + 0.25,
      PageDown: value - 0.25,
      Home: -1,
      End: 1,
    };
    const next = steps[event.key];
    if (next === undefined) return;
    event.preventDefault();
    set(at, Math.round(Math.min(1, Math.max(-1, next)) * 100) / 100);
  };
  const onPointerDown = (event: PointerEvent<HTMLDivElement>, at: number) => {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    setDragging({ at, value: valueAtY(event.currentTarget.getBoundingClientRect(), event.clientY) });
  };
  const onPointerMove = (event: PointerEvent<HTMLDivElement>, at: number) => {
    if (dragging?.at !== at) return;
    setDragging({ at, value: valueAtY(event.currentTarget.getBoundingClientRect(), event.clientY) });
  };
  const onPointerUp = (at: number) => {
    if (dragging?.at !== at) return;
    set(at, Math.round(dragging.value * 100) / 100);
    setDragging(null);
  };

  return (
    <div
      className="wavelyne-fp-steps"
      role="group"
      aria-label={t('m13Faces.stepValues')}
      data-testid={testId}
    >
      {Array.from({ length: shown }, (_, at) => {
        const step = stepAt(block, at);
        const random = step.random === true;
        const value = dragging?.at === at ? dragging.value : step.value;
        const name = t('m13Faces.stepN', { n: at + 1 });
        return (
          <div key={at} className="wavelyne-fp-step">
            <div
              className="wavelyne-fp-step-column"
              role="slider"
              tabIndex={0}
              aria-label={name}
              aria-orientation="vertical"
              aria-valuemin={-100}
              aria-valuemax={100}
              aria-valuenow={Math.round(value * 100)}
              aria-valuetext={stepText(value, random, t)}
              data-random={random}
              data-testid={`${testId}-${String(at)}`}
              onKeyDown={(event) => onKeyDown(event, at, value)}
              onPointerDown={(event) => onPointerDown(event, at)}
              onPointerMove={(event) => onPointerMove(event, at)}
              onPointerUp={() => onPointerUp(at)}
              onPointerCancel={() => setDragging(null)}
            >
              <span
                className="wavelyne-fp-step-bar"
                style={{
                  insetBlockStart: `${(50 - Math.max(0, value) * 50).toFixed(1)}%`,
                  blockSize: `${(Math.abs(value) * 50).toFixed(1)}%`,
                }}
              />
            </div>
            <button
              type="button"
              className="wavelyne-fp-cell wavelyne-fp-step-random"
              aria-pressed={random}
              aria-label={t('m13Faces.stepRandomN', { n: at + 1 })}
              data-tip={t('m13Faces.stepRandomN', { n: at + 1 })}
              data-testid={`${testId}-random-${String(at)}`}
              onClick={() =>
                void state.write((held) =>
                  withStep(held, at, (old) => ({ ...old, random: old.random !== true })),
                )
              }
            >
              <Glyph name="reroll" size={14} />
            </button>
          </div>
        );
      })}
    </div>
  );
}

/** Each law's name, as the producer reads it. */
const LAW_KEYS: Readonly<Record<Law, string>> = {
  linear: 'm13Faces.lawLinear',
  sine: 'm13Faces.lawSine',
  exponential: 'm13Faces.lawExponential',
  symmetrical: 'm13Faces.lawSymmetrical',
  reverseExponential: 'm13Faces.lawReverseExponential',
  step: 'm13Faces.lawStep',
};

/** The drawn editor's picture, in its own units: a cycle across, −1 to 1 up. */
const DRAWN_WIDTH = 320;
const DRAWN_HEIGHT = 120;
/** How many points the curve is drawn through. */
const DRAWN_SAMPLES = 96;

/** A cycle's place and height as the picture draws them. */
function toPicture(x: number, y: number): [number, number] {
  return [x * DRAWN_WIDTH, ((1 - y) / 2) * DRAWN_HEIGHT];
}

/** And back, from a pointer over the picture. */
function fromPointer(svg: SVGSVGElement, clientX: number, clientY: number): [number, number] {
  const rect = svg.getBoundingClientRect();
  const x = rect.width > 0 ? (clientX - rect.left) / rect.width : 0;
  const y = rect.height > 0 ? 1 - (2 * (clientY - rect.top)) / rect.height : 0;
  return [Math.min(1, Math.max(0, x)), Math.min(1, Math.max(-1, y))];
}

/**
 * ⛔⛔ **THE DRAWN CYCLE** — the LFO's one cycle as its points and their laws. A press on the
 * picture adds a point there; a point is dragged (one write, at the end), moved by the arrows (←
 * → along the cycle, ↑ ↓ up and down), taken away with Delete; the chosen point's law is a
 * dropdown, and *Add point* puts one in the widest gap. ⚠ Undrawn, the cycle is the sine the device
 * plays; the first edit starts from it as four points.
 */
export function DrawnEditor({
  state,
  testId,
}: {
  readonly state: MotionBlockState;
  readonly testId: string;
}) {
  const { t } = useTranslation();
  const [chosen, setChosen] = useState(0);
  const [dragging, setDragging] = useState<{ at: number; x: number; y: number } | null>(null);
  const svg = useRef<SVGSVGElement | null>(null);
  const block = state.block;
  if (block === null) return null;

  const drawn = dragging === null ? block : withPointMoved(block, dragging.at, dragging.x, dragging.y);
  const points = pointsOf(drawn);
  const held = Math.min(chosen, points.length - 1);
  const curve = Array.from({ length: DRAWN_SAMPLES + 1 }, (_, at) => {
    const turns = at / DRAWN_SAMPLES;
    const [x, y] = toPicture(turns, drawnAt(drawn, turns % 1));
    return `${at === 0 ? 'M' : 'L'}${x.toFixed(1)} ${y.toFixed(1)}`;
  }).join(' ');
  const undrawn = (block.drawn ?? []).length === 0;

  const move = (at: number, x: number, y: number) =>
    void state.write((now) => withPointMoved(now, at, x, y));
  const onKeyDown = (event: KeyboardEvent, at: number) => {
    const point = points[at];
    if (point === undefined) return;
    if (event.key === 'Delete' || event.key === 'Backspace') {
      event.preventDefault();
      setChosen(Math.max(0, at - 1));
      void state.write((now) => withPointRemoved(now, at));
      return;
    }
    const rtl = pageIsRtl();
    const along: Record<string, [number, number]> = {
      [rtl ? 'ArrowLeft' : 'ArrowRight']: [1 / 64, 0],
      [rtl ? 'ArrowRight' : 'ArrowLeft']: [-1 / 64, 0],
      ArrowUp: [0, 0.05],
      ArrowDown: [0, -0.05],
    };
    const by = along[event.key];
    if (by === undefined) return;
    event.preventDefault();
    move(at, point.x + by[0], point.y + by[1]);
  };

  return (
    <div className="wavelyne-fp-drawn" data-testid={testId}>
      <svg
        ref={svg}
        className="wavelyne-fp-drawn-picture"
        viewBox={`0 0 ${String(DRAWN_WIDTH)} ${String(DRAWN_HEIGHT)}`}
        preserveAspectRatio="none"
        role="group"
        aria-label={t('m13Faces.drawnCycle')}
        data-testid={`${testId}-picture`}
        onPointerDown={(event) => {
          if (event.button !== 0 || event.target !== event.currentTarget) return;
          const [x, y] = fromPointer(event.currentTarget, event.clientX, event.clientY);
          void state.write((now) => withPointAdded(now, x, y));
        }}
      >
        <line className="wavelyne-fp-drawn-zero" x1={0} x2={DRAWN_WIDTH} y1={DRAWN_HEIGHT / 2} y2={DRAWN_HEIGHT / 2} />
        <path className="wavelyne-fp-drawn-line" data-undrawn={undrawn} d={curve} data-testid={`${testId}-curve`} />
        {!undrawn &&
          points.map((point, at) => {
            const [cx, cy] = toPicture(point.x, point.y);
            return (
              <circle
                key={at}
                className="wavelyne-fp-drawn-point"
                cx={cx}
                cy={cy}
                r={6}
                role="slider"
                tabIndex={at === held ? 0 : -1}
                aria-label={t('m13Faces.pointN', { n: at + 1 })}
                aria-valuemin={-100}
                aria-valuemax={100}
                aria-valuenow={Math.round(point.y * 100)}
                aria-valuetext={t('m13Faces.pointAt', {
                  at: Math.round(point.x * 100),
                  height: Math.round(point.y * 100),
                })}
                data-chosen={at === held}
                data-testid={`${testId}-point-${String(at)}`}
                onFocus={() => setChosen(at)}
                onKeyDown={(event) => onKeyDown(event, at)}
                onPointerDown={(event) => {
                  if (event.button !== 0 || svg.current === null) return;
                  event.stopPropagation();
                  event.currentTarget.setPointerCapture(event.pointerId);
                  setChosen(at);
                  setDragging({ at, x: point.x, y: point.y });
                }}
                onPointerMove={(event) => {
                  if (dragging?.at !== at || svg.current === null) return;
                  const [x, y] = fromPointer(svg.current, event.clientX, event.clientY);
                  setDragging({ at, x, y });
                }}
                onPointerUp={() => {
                  if (dragging?.at !== at) return;
                  move(at, dragging.x, dragging.y);
                  setDragging(null);
                }}
                onPointerCancel={() => setDragging(null)}
              />
            );
          })}
      </svg>
      <div className="wavelyne-fp-controls">
        <IconButton
          glyph="add"
          label={t('m13Faces.addPoint')}
          testId={`${testId}-add`}
          disabled={!undrawn && points.length >= MAX_POINTS}
          disabledReason={t('m13Faces.pointsFull')}
          onClick={() => {
            const { x, y } = widestGap(block);
            void state.write((now) => withPointAdded(now, x, y));
          }}
        />
        <IconButton
          glyph="trash"
          label={t('m13Faces.removePoint')}
          testId={`${testId}-remove`}
          disabled={undrawn || points.length <= 1}
          disabledReason={t('m13Faces.pointsOne')}
          onClick={() => {
            setChosen(Math.max(0, held - 1));
            void state.write((now) => withPointRemoved(now, held));
          }}
        />
        <Dropdown
          label={t('m13Faces.law')}
          testId={`${testId}-law`}
          disabled={undrawn}
          disabledReason={t('m13Faces.drawFirst')}
          value={points[held]?.law ?? 'linear'}
          options={LAWS.map((law) => ({ value: law, label: t(LAW_KEYS[law]) }))}
          onChange={(law: Law) => void state.write((now) => withPointLaw(now, held, law))}
        />
      </div>
    </div>
  );
}
