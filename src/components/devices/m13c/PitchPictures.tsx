/**
 * ⛔⛔ **WAVELYNE PITCH DELAY'S PICTURES** — TASK-654: the repeats as a staircase of notes, the
 * voice ring, and the morph pad. ⛔ Each drawn from what the ENGINE is doing now (`useLive`'s
 * readings: the delay, the pitch and the feedback after the morph, the shapes, the sync and the
 * scale; the voices sounding; where the morph is) — and nothing at all until it says.
 *
 * ⚠ Time runs left to right in every language, as the roll's does (MASTER rule 8); the pad's two
 * axes are a graph's, so they do too.
 */

import { useRef, type KeyboardEvent, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';

import { ltr } from '../../controls/figure';

import type { Found } from './controls';
import { VOICE_RING, msText, percentText, repeatsOf, stText } from './readings';

/** The staircase's picture, in its own units. */
const WIDTH = 320;
const HEIGHT = 96;
/** The repeats it draws at most, one slot each, after the dry note's. */
const SLOTS = 8;

/**
 * ⛔ **THE REPEATS AS NOTES ON A STAIRCASE**: each repeat one delay after the last (across), at
 * the pitch it has reached (up and down from the dry note's line), as thick as it is loud.
 */
export function RepeatStairs({
  delayMs,
  pitchSt,
  feedback,
}: {
  readonly delayMs: number | null;
  readonly pitchSt: number | null;
  readonly feedback: number | null;
}) {
  const { t } = useTranslation();
  if (delayMs === null || pitchSt === null || feedback === null) return null;
  const repeats = repeatsOf(delayMs, pitchSt, feedback, SLOTS);
  const reach = Math.max(12, ...repeats.map((repeat) => Math.abs(repeat.st)));
  const slot = WIDTH / (SLOTS + 1);
  const y = (st: number) => HEIGHT / 2 - (st / reach) * (HEIGHT / 2 - 8);
  return (
    <svg
      className="wavelyne-m13c-stairs"
      viewBox={`0 0 ${String(WIDTH)} ${String(HEIGHT)}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={t('m13cFaces.pitchDelay.stairs', {
        time: ltr(msText(delayMs)),
        pitch: ltr(stText(pitchSt)),
        feedback: ltr(percentText(feedback)),
      })}
      data-testid="pitch-delay-stairs"
    >
      <line
        className="wavelyne-m13c-stairs-axis"
        x1={0}
        x2={WIDTH}
        y1={HEIGHT / 2}
        y2={HEIGHT / 2}
      />
      {/* The dry note, where every repeat starts from. */}
      <line
        className="wavelyne-m13c-stairs-dry"
        x1={4}
        x2={slot * 0.7}
        y1={HEIGHT / 2}
        y2={HEIGHT / 2}
      />
      {repeats.map((repeat, n) => (
        <line
          key={n}
          className="wavelyne-m13c-stairs-note"
          data-testid="pitch-delay-repeat"
          data-level={repeat.level.toFixed(3)}
          x1={slot * (n + 1)}
          x2={slot * (n + 1.7)}
          y1={y(repeat.st)}
          y2={y(repeat.st)}
          strokeWidth={1.5 + repeat.level * 6}
          strokeOpacity={0.35 + repeat.level * 0.65}
        />
      ))}
    </svg>
  );
}

/** ⛔ **THE VOICE RING**: one LED a grain (or a splice's head), lit as many as are sounding. */
export function VoiceRing({ voices }: { readonly voices: number | null }) {
  const { t } = useTranslation();
  if (voices === null) return null;
  const lit = Math.min(Math.max(Math.round(voices), 0), VOICE_RING);
  return (
    <svg
      className="wavelyne-m13c-ring"
      viewBox="0 0 56 56"
      role="img"
      aria-label={t('m13cFaces.pitchDelay.voices', { voices: ltr(lit) })}
      data-testid="pitch-delay-voices"
      data-lit={lit}
    >
      {Array.from({ length: VOICE_RING }, (_, at) => {
        const angle = (at / VOICE_RING) * Math.PI * 2 - Math.PI / 2;
        return (
          <circle
            key={at}
            className="wavelyne-m13c-ring-led"
            data-lit={at < lit}
            cx={(28 + 22 * Math.cos(angle)).toFixed(2)}
            cy={(28 + 22 * Math.sin(angle)).toFixed(2)}
            r={2.4}
          />
        );
      })}
      <text className="wavelyne-m13c-ring-count" x={28} y={28} aria-hidden="true">
        {lit}
      </text>
    </svg>
  );
}

/** One step of the pad's keys, percent. */
const PAD_STEP = 1;

/**
 * ⛔⛔ **THE MORPH PAD** — Morph X and Morph Y in one gesture: dragged, or moved by the arrows (Left
 * and Right move X, Up and Down move Y). The crosshair is where the controls sit; the dot is where
 * the ENGINE's morph is now (a drawn shape may be moving it), drawn only once it says.
 */
export function MorphPad({
  x,
  y,
  nowX,
  nowY,
  onParam,
}: {
  readonly x: Found;
  readonly y: Found;
  /** The engine's morph now, percent — or `null` before it says. */
  readonly nowX: number | null;
  readonly nowY: number | null;
  readonly onParam: (index: number, value: number) => void;
}) {
  const { t } = useTranslation();
  const pad = useRef<HTMLDivElement | null>(null);
  const setX = x.param.value;
  const setY = y.param.value;
  const move = (nextX: number, nextY: number) => {
    const clampX = Math.min(Math.max(nextX, 0), 100);
    const clampY = Math.min(Math.max(nextY, 0), 100);
    if (clampX !== setX) onParam(x.index, clampX);
    if (clampY !== setY) onParam(y.index, clampY);
  };
  const fromPointer = (event: PointerEvent<HTMLDivElement>) => {
    const box = pad.current?.getBoundingClientRect();
    if (box === undefined || box.width <= 0 || box.height <= 0) return;
    const nextX = ((event.clientX - box.left) / box.width) * 100;
    const nextY = (1 - (event.clientY - box.top) / box.height) * 100;
    move(Math.round(nextX), Math.round(nextY));
  };
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const step = event.shiftKey ? PAD_STEP * 10 : PAD_STEP;
    const moves: Record<string, readonly [number, number]> = {
      ArrowLeft: [-step, 0],
      ArrowRight: [step, 0],
      ArrowUp: [0, step],
      ArrowDown: [0, -step],
    };
    const by = moves[event.key];
    if (by === undefined) return;
    event.preventDefault();
    move(setX + by[0], setY + by[1]);
  };
  const valueText = t('m13cFaces.pitchDelay.morphAt', {
    x: ltr(percentText(setX)),
    y: ltr(percentText(setY)),
  });
  return (
    <div
      ref={pad}
      className="wavelyne-m13c-pad"
      role="slider"
      tabIndex={0}
      aria-label={t('m13cFaces.pitchDelay.morph')}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(setX)}
      aria-valuetext={valueText}
      data-testid="pitch-delay-morph-pad"
      onKeyDown={onKeyDown}
      onPointerDown={(event) => {
        event.currentTarget.setPointerCapture?.(event.pointerId);
        fromPointer(event);
      }}
      onPointerMove={(event) => {
        if (event.currentTarget.hasPointerCapture?.(event.pointerId) === true) fromPointer(event);
      }}
    >
      <span
        className="wavelyne-m13c-pad-set"
        aria-hidden="true"
        style={{ insetInlineStart: `${setX.toFixed(1)}%`, insetBlockEnd: `${setY.toFixed(1)}%` }}
      />
      {nowX !== null && nowY !== null && (
        <span
          className="wavelyne-m13c-pad-now"
          aria-hidden="true"
          data-testid="pitch-delay-morph-now"
          style={{
            insetInlineStart: `${Math.min(Math.max(nowX, 0), 100).toFixed(1)}%`,
            insetBlockEnd: `${Math.min(Math.max(nowY, 0), 100).toFixed(1)}%`,
          }}
        />
      )}
    </div>
  );
}
