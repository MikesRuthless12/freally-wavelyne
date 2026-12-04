/**
 * ⛔ **A controller lane** — TASK-055, FR-021's *CC lanes*.
 *
 * A curve drawn over the same horizontal geometry as the roll: draw across it
 * and the line follows the pointer.
 *
 * ⛔ **A drag is ONE operation.** Sweeping a four-bar swell must be one press of
 * undo, not one per pixel — and the model's conflict grain is the controller for
 * the same reason, so the whole lane is written at once. See `Target::CcLane`.
 *
 * ⚠ **It shares the roll's `scrollTicks` and `pixelsPerTick` and nothing else**,
 * so a point sits under the note it belongs to. A lane with its own scroll would
 * drift the first time either was moved.
 */

import { useCallback, useEffect, useMemo, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import type { EditorCcPoint } from '../../../bindings/EditorCcPoint';
import { prepareCanvas, readPalette, type Palette } from '../../arrangement/draw';
import {
  areaTo,
  canvasInk,
  readInks,
  straightThrough,
  strokeLit,
  type CanvasInks,
} from '../../../plot-kit/core/plot';
import { usePaintGate, useFrameLoop } from '../../../lib/paintGate';
import {
  LFO_WAVES,
  editNotes,
  removeCcLane,
  setLfo,
  useEditor,
  writeLfo,
  type LfoWave,
} from '../../../state/editor';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton } from '../../kit/IconButton';

import { mergeByTick, tracedTick } from '../ticks';
import { ccName } from './ccName';
import { GUTTER_WIDTH, tickToX, xToTick, type TimeAxis } from './layout';

/** ⛔ TASK-437T: the LFO's rates, as note values (named by `editor.snaps`). */
const LFO_RATES = [
  { key: 'bar', beats: 4 },
  { key: 'half', beats: 2 },
  { key: 'quarter', beats: 1 },
  { key: 'eighth', beats: 0.5 },
  { key: 'sixteenth', beats: 0.25 },
] as const;

/** ⛔ TASK-437T: the LFO's depths, in per cent of the lane. */
const LFO_DEPTHS = [25, 50, 75, 100] as const;

interface Props {
  /** Which controller this lane carries. */
  readonly controller: number;
}

export function CcLane({ controller }: Props) {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<Palette | null>(null);
  /** The fleet pen's colours (`plot.css`), read with the palette and again on a theme change. */
  const pen = useRef<CanvasInks | null>(null);
  /** ⛔ What a drag has drawn so far, committed as ONE operation on release. */
  const pending = useRef(new Map<number, EditorCcPoint>());
  const dragging = useRef(false);
  // ⛔ TASK-679D: the lane paints when its picture changed — see `frame`.
  const gate = usePaintGate();

  const view = useEditor((state) => state.view);
  // ⛔ TASK-437T: the lanes' LFO — one choice for every lane, as a stamp is.
  const lfo = useEditor((state) => state.lfo);
  const spanned = useEditor((state) => state.timeSelection !== null);
  const scrollTicks = useEditor((state) => state.scrollTicks);
  const pixelsPerTick = useEditor((state) => state.pixelsPerTick);

  // ⛔ Memoised, or the frame loop below re-registers every render — see
  // `PianoRoll`.
  const layout: TimeAxis = useMemo(
    () => ({ scrollTicks, pixelsPerTick }),
    [scrollTicks, pixelsPerTick],
  );

  const lane = view?.ccLanes.find((each) => each.controller === controller);

  const frame = useCallback((): void => {
    const element = canvas.current;
    const holder = box.current;
    if (element === null || holder === null || view === undefined) return;
    const prepared = prepareCanvas(element, holder);
    if (prepared === null) return;
    const { ctx, width, height } = prepared;
    if (palette.current === null) {
      palette.current = readPalette(holder);
      pen.current = readInks(holder);
    }
    const colours = palette.current;
    const inks = pen.current ?? readInks(holder);
    // ⛔ TASK-679D: painted only when the picture changed. ⚠ The drag's points move only
    // under a pointer, which the gate hears; everything else is `frame`'s own.
    if (!gate.due([width, height, window.devicePixelRatio, colours])) return;

    ctx.clearRect(0, 0, width, height);
    ctx.fillStyle = colours.surface;
    ctx.fillRect(0, 0, width, height);
    ctx.fillStyle = colours.border;
    ctx.fillRect(GUTTER_WIDTH - 1, 0, 1, height);

    // ⚠ What is on screen is the committed lane with the drag painted over it,
    // so a sweep shows while it happens rather than on release.
    const drawn = mergeByTick(lane?.points ?? [], pending.current);
    if (drawn.length === 0) return;

    // ⛔ TASK-679I (the fleet display): **in the fleet's pen** — filled with light under it (the
    // accent, strong at the top and gone by the foot) and its line lit, the pen's green ink as a
    // line (`--plot-accent`, the lime only a fill). ⚠ Straight from point to point: each segment
    // is the lane's own, and smoothing it would draw a value the lane never sends.
    const along = drawn.map(({ tick, value }) => ({
      x: GUTTER_WIDTH + tickToX(tick, layout),
      y: height - (Math.min(127, Math.max(0, value)) / 127) * (height - 4) - 2,
    }));
    if (along.length > 1) {
      ctx.fillStyle = canvasInk(ctx, inks.accent, 'body', 0, height);
      ctx.fill(new Path2D(areaTo(along, height)));
    }
    strokeLit(ctx, inks, new Path2D(straightThrough(along)), 2);
  }, [view, lane, layout, gate]);

  useFrameLoop(frame, gate);

  useEffect(() => {
    const observer = new MutationObserver(() => {
      palette.current = null;
    });
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme'],
    });
    return () => {
      observer.disconnect();
    };
  }, []);

  if (view === undefined) return null;

  const paint = (event: React.PointerEvent<HTMLDivElement>): void => {
    const rect = event.currentTarget.getBoundingClientRect();
    const x = event.clientX - rect.left - GUTTER_WIDTH;
    if (x < 0) return;
    // ⚠ Quantised by `tracedTick`, so a slow sweep does not write a point per
    // pixel and blow past the model's own bound on a lane.
    const tick = tracedTick(xToTick(x, layout));
    const value = Math.min(
      127,
      Math.max(0, Math.round(((rect.height - (event.clientY - rect.top)) / rect.height) * 127)),
    );
    pending.current.set(tick, { tick, value });
  };

  const commit = (): void => {
    if (!dragging.current) return;
    dragging.current = false;
    const drawn = pending.current;
    pending.current = new Map();
    if (drawn.size === 0) return;

    const points = [...mergeByTick(lane?.points ?? [], drawn)];
    void editNotes((source) => ({ do: 'setCcLane', source, controller, points }));
  };

  return (
    <div className="wavelyne-roll-cc" data-testid={`roll-cc-${controller}`}>
      <div className="wavelyne-roll-cc-head">
        {/* ⚠ The number, plus a name for the two every producer knows. A
            table of 128 controller names would be 128 strings in eighteen
            catalogues for a list most of which nobody reads. */}
        <span className="wavelyne-roll-cc-name">{ccName(t, controller)}</span>
        {/* ⛔⛔ **IT IS NOT PLAYED, AND THE LANE SAYS SO.**

            ▶ Wiring review, 2026-09-17: a producer draws a mod-wheel curve
            here, it is committed through `setCcLane`, it is saved into the
            `.wavelyne`, it is projected back when the clip reopens — and **not
            one sample of audio changes**. `graph.rs` drops `Message::Control`
            outright, with its own note saying why: *"nothing downstream could
            act on one"*. `NoteMessage` has no variant for it and no device has
            a control to map it onto.

            ⛔ **Said rather than deleted.** Deleting the lane would destroy
            curves producers have already drawn, and this product already has
            the honest shape for a control whose half is unbuilt — the audio
            editor's *Stretch (not built yet)*, offered and disabled with a
            reason. The lane still edits, still saves, still reloads. What it
            does not do is pretend to be heard. */}
        <span
          className="wavelyne-field-description"
          data-testid={`roll-cc-unplayed-${controller}`}
        >
          {t('editor.ccNotPlayed')}
        </span>
        {/* ⛔⛔ TASK-437T — AN LFO FOR THE LANE (FL Studio's event editor has one): its wave,
            its rate in notes and its depth, written as points over the time selection (or the
            whole pattern) — ONE edit. */}
        <span className="wavelyne-roll-cc-lfo" role="group" aria-label={t('editor.lfo.label')}>
          <Dropdown
            label={t('editor.lfo.wave')}
            hideLabel
            value={lfo.wave}
            width="7em"
            testId={`roll-cc-lfo-wave-${controller}`}
            options={LFO_WAVES.map((wave) => ({
              value: wave,
              label: t(`editor.lfo.waves.${wave}`),
            }))}
            onChange={(wave: LfoWave) => {
              setLfo({ wave });
            }}
          />
          <Dropdown
            label={t('editor.lfo.rate')}
            hideLabel
            value={String(lfo.beats)}
            width="6.5em"
            testId={`roll-cc-lfo-rate-${controller}`}
            options={LFO_RATES.map((each) => ({
              value: String(each.beats),
              label: t(`editor.snaps.${each.key}`),
            }))}
            onChange={(beats) => {
              setLfo({ beats: Number(beats) });
            }}
          />
          <Dropdown
            label={t('editor.lfo.depth')}
            hideLabel
            value={String(lfo.depth)}
            width="5.5em"
            testId={`roll-cc-lfo-depth-${controller}`}
            options={LFO_DEPTHS.map((depth) => ({
              value: String(depth),
              label: t('editor.lfo.depthPercent', { percent: depth }),
            }))}
            onChange={(depth) => {
              setLfo({ depth: Number(depth) });
            }}
          />
          <IconButton
            size="sm"
            glyph="lfo"
            label={t(spanned ? 'editor.lfo.writeSpan' : 'editor.lfo.write')}
            testId={`roll-cc-lfo-${controller}`}
            onClick={() => {
              void writeLfo(controller);
            }}
          />
        </span>
        <button
          type="button"
          className="wavelyne-roll-button"
          data-testid={`roll-cc-clear-${controller}`}
          title={t('editor.clearLane')}
          onClick={() => {
            void removeCcLane(controller);
          }}
        >
          ×
        </button>
      </div>
      <div
        ref={box}
        className="wavelyne-roll-cc-surface"
        role="application"
        aria-label={t('editor.ccLane', { controller })}
        data-hint={t('hints.ccLane')}
        onPointerDown={(event) => {
          event.currentTarget.setPointerCapture(event.pointerId);
          dragging.current = true;
          paint(event);
        }}
        onPointerMove={(event) => {
          if (dragging.current) paint(event);
        }}
        onPointerUp={commit}
        onPointerCancel={() => {
          // ⛔ A cancelled sweep changes nothing.
          dragging.current = false;
          pending.current = new Map();
        }}
      >
        <canvas ref={canvas} className="wavelyne-roll-surface" />
      </div>
    </div>
  );
}
