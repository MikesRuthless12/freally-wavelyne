/**
 * ⛔ **The automation lane** — TASK-058, FR-021.
 *
 * ⛔ **The curve drawn here is the curve the ENGINE reads.** Both ask
 * `automation::value_at` — the project's own function, once — so the drawing and
 * what is heard cannot disagree. Build Philosophy § 5 is written against exactly
 * the alternative: a panel that interpolated its own preview.
 *
 * ⛔ **One drawn sweep is ONE operation and ONE press of undo**, however many
 * points the pointer laid down. The lane crosses the seam whole, for the same
 * reason a controller lane does.
 *
 * ⚠ **It sits under whichever editor is open, for that clip's TRACK.** A
 * parameter belongs to a track, and the clip a producer has open is the one they
 * are automating around.
 *
 * ⛔⛔ **TWO AXES MEET HERE, AND THEY ARE CONVERTED BOTH WAYS** — CRA3. The roll
 * draws in the PATTERN's ticks; a track's automation is in the SONG's. The lane
 * is drawn on the roll's axis (`onSourceAxis`) and committed on the timeline
 * (`onTimeline`), so a point drawn over a clip at bar 9 lands at bar 9 — it
 * landed at bar 1 before.
 */

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { AutomationMode } from '../../../bindings/AutomationMode';
import type { AutomationPoint } from '../../../bindings/AutomationPoint';
import type { AutomationTarget } from '../../../bindings/AutomationTarget';
import { prepareCanvas, readPalette, type Palette } from '../../arrangement/draw';
import {
  areaTo,
  canvasInk,
  lineThrough,
  readInks,
  strokeLit,
  type CanvasInks,
} from '../../../plot-kit/core/plot';
import { usePaintGate, useFrameLoop } from '../../../lib/paintGate';
import { edit as editorEdit, snapTicks, songOffset, useEditor } from '../../../state/editor';
import { useArrangement } from '../../../state/arrangement';
import { pointKey, pointSaid } from './pointKeys';

import { Toggle } from '../../controls/Toggle';
import { IconButton } from '../../kit/IconButton';
import { stepCount, stepTicksFor } from '../drumgrid/layout';
import { tracedTick } from '../ticks';
import {
  applyTool,
  onSourceAxis,
  onSteps,
  onTimeline,
  pointAt,
  tickToX,
  valueToY,
  xToTick,
  yToValue,
  type AutoLayout,
  type AutoTool,
  type StepsBox,
} from './layout';

/** The tools, in the order FR-021 lists them. */
const TOOLS: readonly AutoTool[] = ['draw', 'pencil', 'line', 'curve'];

/** The modes, in the order every DAW shows them. */
const MODES: readonly AutomationMode[] = ['read', 'write', 'latch', 'touch', 'off'];

/**
 * The parameters the picker offers. ⚠ The TRACK's own only — its fader, pan and
 * mute, the knobs of its strip (Freally Flipcopy's grid, owner 2026-10-06, and
 * Handscore's Granular) and its strip compressor (TASK-423): a device's own
 * parameters are not offered here.
 */
const TARGETS: readonly AutomationTarget[] = [
  { on: 'volume' },
  { on: 'pan' },
  { on: 'mute' },
  { on: 'eqLowDb' },
  { on: 'eqMidDb' },
  { on: 'eqHighDb' },
  { on: 'room' },
  { on: 'echo' },
  { on: 'heat' },
  { on: 'pitchMod' },
  // ⛔ TASK-423: Handscore's Granular and the strip compressor, automatable
  // like the seven.
  { on: 'granular' },
  { on: 'compressorOn' },
  { on: 'compressorThresholdDb' },
  { on: 'compressorRatio' },
  { on: 'compressorAttackMs' },
  { on: 'compressorReleaseMs' },
  { on: 'compressorMakeupDb' },
  // ⛔ TASK-864: Heat's character, a lane across the five of them.
  { on: 'heatCharacter' },
  // ⛔ TASK-867: the compressor's source, a lane across the six of them, and
  // Tame.
  { on: 'compressorSource' },
  { on: 'tame' },
];

/** How far a `curve` drag bends per pixel. */
const BEND_PER_PIXEL = 0.02;

/** What one target is called, for a `key` and a picker value. */
function nameOf(target: AutomationTarget): string {
  return target.on;
}

/**
 * ⛔ **Which horizontal axis the lane shares.**
 *
 * - `roll` — the piano roll's scroll and zoom, which is what it sits under.
 * - `fit` — the drum grid's STEPS. ⛔ The lane used to follow the HIDDEN roll's
 *   scroll, so it drew somewhere nothing above it was — CRA3; and then it
 *   spread the pattern over its whole width, while the steps begin after the
 *   voice column, scroll on their own and span whole steps — review of
 *   2026-09-25. It now measures where the steps are.
 */
export type AutoAxis = 'roll' | 'fit';

/**
 * ⛔ **Where the drum grid beside this lane has its steps**, in client pixels —
 * or `undefined` when there is no laid-out grid to measure.
 *
 * ⚠ The FIRST row's cells: every row draws the same steps. The step size is
 * the grid's own (`data-step-ticks`), so the two cannot disagree about it.
 */
function measureSteps(lane: HTMLElement | null): StepsBox | undefined {
  const root = lane?.closest('.wavelyne-editor') ?? document;
  const steps = root.querySelector<HTMLElement>('.wavelyne-drums-steps');
  if (steps === null) return undefined;
  const stepTicks = Number(steps.dataset.stepTicks);
  const cells = steps.querySelectorAll<HTMLElement>('.wavelyne-drums-cell');
  const first = cells[0];
  const last = cells[cells.length - 1];
  if (!(stepTicks > 0) || first === undefined || last === undefined) return undefined;
  const firstBox = first.getBoundingClientRect();
  // ⚠ Nothing laid out — a hidden window, or a test's document.
  if (firstBox.width <= 0) return undefined;
  return {
    firstLeft: firstBox.left,
    lastLeft: last.getBoundingClientRect().left,
    cellWidth: firstBox.width,
    count: cells.length,
    stepTicks,
  };
}

export function AutomationPanel({ axis = 'roll' }: { readonly axis?: AutoAxis } = {}) {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<Palette | null>(null);
  /** The fleet pen's colours (`plot.css`), read with the palette and again on a theme change. */
  const pen = useRef<CanvasInks | null>(null);
  /** What the pointer has traced so far, committed as ONE operation. */
  const traced = useRef(new Map<number, number>());
  const anchor = useRef<{ tick: number; value: number; y: number } | null>(null);
  const grabbed = useRef<number | undefined>(undefined);
  // ⛔ TASK-679D: the lane paints when its picture changed — see the key in `frame`.
  const gate = usePaintGate();

  const view = useEditor((state) => state.view);
  const [tool, setTool] = useState<AutoTool>('draw');
  const [target, setTarget] = useState<AutomationTarget>({ on: 'volume' });
  const [shown, setShown] = useState(true);
  // ⛔ TASK-1343 (1): the point under the keyboard's cursor — see `pointKeys.ts`.
  const [cursor, setCursor] = useState<number | null>(null);
  const signatures = useArrangement((state) => state.view?.timeSigMap);

  const lane = useMemo(
    () => view?.automation.find((each) => each.target.on === target.on),
    [view?.automation, target],
  );
  // ⛔ CRA3 — the lane's points on the ROLL's axis. Everything drawn, grabbed
  // and merged below is in these ticks; `commit` puts them back on the timeline.
  const clipStartTick = view?.clipStartTick ?? 0;
  const windowStartTick = view?.windowStartTick ?? 0;
  const points = useMemo(
    () => onSourceAxis(lane?.points ?? [], { clipStartTick, windowStartTick }),
    [lane, clipStartTick, windowStartTick],
  );
  // ⛔ **What the lane actually does**, points and Kata stamps together —
  // resolved by the engine's own function and sent with the view. See
  // `EditorView::resolved`.
  const resolved = useMemo(() => {
    const at = view?.automation.findIndex((each) => each.target.on === target.on) ?? -1;
    return at >= 0 ? view?.resolved[at] : undefined;
  }, [view, target]);

  // ⛔ **THE SAME AXIS THE ROLL ABOVE IT DRAWS ON.**
  //
  // ⛔ **A lane under a piano roll shares its timeline or it is lying.** This
  // hardcoded `scrollTicks: 0` and stretched the whole clip across the panel,
  // so the moment a producer scrolled or zoomed the roll, the curve stopped
  // lining up with the notes it belongs under — and an automation lane whose
  // points sit under the wrong notes is worse than no lane. Found by the Phase
  // Gate 5 review.
  //
  // ⚠ Read from the roll's own store, so there is one answer to *where is
  // tick T* rather than two that agree until somebody moves.
  const rollScroll = useEditor((state) => state.scrollTicks);
  const rollPixels = useEditor((state) => state.pixelsPerTick);
  const layout: AutoLayout = useMemo(
    () => ({
      scrollTicks: rollScroll,
      pixelsPerTick: rollPixels,
      width: 1,
      height: 1,
    }),
    [rollScroll, rollPixels],
  );
  const patternTicks = view?.lengthTicks ?? 1;
  const ppq = view?.ppq ?? 960;
  // ⚠ `snapTicks()` reads the snap itself, so naming `snap` below is what
  // re-derives the fallback span when the producer changes it — the same
  // load-bearing dependency `DrumGrid`'s `step` carries, and for its reason.
  const snap = useEditor((state) => state.snap);
  /**
   * The axis for a lane box at `left`, `width` × `height` — the roll's, or the
   * drum grid's steps. ⚠ With no grid laid out to measure, the steps' own span
   * (whole steps, `stepCount`) across the lane.
   */
  const layoutAt = useCallback(
    (left: number, width: number, height: number): AutoLayout => {
      if (axis !== 'fit') return { ...layout, width, height };
      const steps = measureSteps(box.current);
      if (steps !== undefined) return onSteps(steps, left, width, height);
      const step = stepTicksFor(snapTicks(), ppq);
      const span = stepCount(patternTicks, step) * step;
      return { scrollTicks: 0, pixelsPerTick: width / span, width, height };
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [axis, layout, patternTicks, ppq, snap],
  );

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
    const drawn = layoutAt(holder.getBoundingClientRect().left, width, height);
    // ⛔ TASK-679D: painted only when the picture changed. ⚠ The axis is measured above (a
    // drum grid's steps move with the layout, not with React), so it is in the key; the
    // gesture's points move only under a pointer, which the gate hears.
    if (
      !gate.due([
        width,
        height,
        window.devicePixelRatio,
        colours,
        drawn.scrollTicks,
        drawn.pixelsPerTick,
        anchor.current,
        traced.current.size,
        cursor,
      ])
    ) {
      return;
    }

    ctx.clearRect(0, 0, width, height);
    ctx.fillStyle = colours.surface;
    ctx.fillRect(0, 0, width, height);

    // ⚠ The committed lane with the gesture painted over it, so a sweep shows
    // while it happens rather than on release.
    const preview =
      anchor.current === null
        ? points
        : applyTool(
            points,
            tool,
            traced.current,
            anchor.current,
            {
              tick: [...traced.current.keys()].at(-1) ?? anchor.current.tick,
              value: [...traced.current.values()].at(-1) ?? anchor.current.value,
            },
            Math.max(1, (view.ppq ?? 960) / 4),
            0,
          );

    // ⛔ **WHAT THE LANE ACTUALLY DOES, drawn first and underneath.**
    //
    // ⛔ **A Kata stamp overrides the lane's points where it covers them**, and
    // the engine resolves the two through `automation::value_at_with`. Drawing
    // the points alone showed a producer a straight line where the shape they
    // had just stamped was — the shape was saved, counted and played, and
    // invisible. Build Philosophy §5: a readout that can disagree with the
    // engine will, so the seam sends what that same function answered.
    //
    // ⛔ TASK-679I (the fleet display): **in the fleet's pen**, as every measured shape is: filled
    // with light under it (the accent, strong at the top and gone by the foot), its line lit, a
    // smooth curve through every sample the engine answered that never overshoots one (the pen
    // smoothed, never the data).
    if (resolved !== undefined && resolved.length > 1) {
      const along = resolved.map((value, at) => ({
        // ⛔ CRA3 — the samples cover the clip's WINDOW, which starts at
        // `windowStartTick` on this axis. Spreading them over the whole
        // pattern stretched the curve past the notes it belongs under.
        x: tickToX(view.windowStartTick + (view.windowLengthTicks * at) / resolved.length, drawn),
        y: valueToY(value, drawn),
      }));
      ctx.fillStyle = canvasInk(ctx, inks.accent, 'body', 0, height);
      ctx.fill(new Path2D(areaTo(along, height)));
      strokeLit(ctx, inks, new Path2D(lineThrough(along)), 1.5);
    }

    if (preview.length > 0) {
      ctx.strokeStyle = colours.signal;
      ctx.lineWidth = 2;
      // ⚠ The points' own segments, straight (the lane plays them so), joined round.
      ctx.lineJoin = 'round';
      ctx.beginPath();
      preview.forEach((point, at) => {
        const x = tickToX(point.tick, drawn);
        const y = valueToY(point.value, drawn);
        if (at === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      });
      ctx.stroke();

      // ⛔ **A handle on every point**, because FR-021 asks for per-point curve
      // handles and a handle nobody can see is one nobody can drag. ⚠ So the
      // green ink: a six-pixel mark in the lime is 1.6:1 on the light ground.
      ctx.fillStyle = colours.primaryInk;
      for (const point of preview) {
        ctx.fillRect(tickToX(point.tick, drawn) - 3, valueToY(point.value, drawn) - 3, 6, 6);
      }
      // ⛔ TASK-1343 (1): the point under the keyboard's cursor wears a ring, so a producer
      // who moves by keys sees where they are (WCAG 2.4.7) as well as hearing it.
      const focused = cursor === null ? undefined : preview[cursor];
      if (focused !== undefined) {
        ctx.strokeStyle = colours.primaryInk;
        ctx.lineWidth = 2;
        ctx.strokeRect(
          tickToX(focused.tick, drawn) - 6,
          valueToY(focused.value, drawn) - 6,
          12,
          12,
        );
      }
    }
  }, [view, points, resolved, layoutAt, tool, gate, cursor]);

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

  const said = pointSaid(points, cursor, songOffset(view) ?? 0, view.ppq, signatures ?? []);

  const measured = (event: React.PointerEvent<HTMLDivElement>): AutoLayout => {
    const rect = event.currentTarget.getBoundingClientRect();
    return layoutAt(rect.left, rect.width, rect.height);
  };

  /** ⛔ CRA3 — back onto the TIMELINE, where the track keeps its lanes. */
  const commit = (next: AutomationPoint[]): void => {
    void editorEdit({
      do: 'setAutomation',
      track: view.track,
      target,
      points: onTimeline(next, view),
    });
  };

  return (
    <div className="wavelyne-auto" data-testid="automation-panel">
      <div className="wavelyne-auto-head">
        {/* ⚠ Whether the lane is shown is on or off, so it is the rendered
            switch (owner, 2026-10-06); the acts beside it are command keys. */}
        <Toggle
          label={t('editor.automation')}
          checked={shown}
          onChange={setShown}
          testId="auto-show"
        />

        {shown && (
          <>
            <select
              className="wavelyne-roll-select"
              value={nameOf(target)}
              aria-label={t('editor.parameter')}
              data-testid="auto-target"
              onChange={(event) => {
                const found = TARGETS.find((each) => nameOf(each) === event.target.value);
                if (found !== undefined) setTarget(found);
              }}
            >
              {TARGETS.map((each) => (
                <option key={nameOf(each)} value={nameOf(each)}>
                  {t(`editor.parameters.${nameOf(each)}`)}
                </option>
              ))}
            </select>

            <div className="wavelyne-roll-group" role="group" aria-label={t('editor.tool')}>
              {TOOLS.map((each) => (
                <button
                  key={each}
                  type="button"
                  className="wavelyne-roll-button"
                  aria-pressed={tool === each}
                  data-testid={`auto-tool-${each}`}
                  title={t(`editor.autoTools.${each}`)}
                  onClick={() => {
                    setTool(each);
                  }}
                >
                  {t(`editor.autoTools.${each}`)}
                </button>
              ))}
            </div>

            {/* ⛔ **Read / write / latch / touch** — FR-021. A track setting, not
                a global one: a producer writes one part at a time. */}
            <select
              className="wavelyne-roll-select"
              value={view.automationMode}
              aria-label={t('editor.automationMode')}
              data-testid="auto-mode"
              onChange={(event) => {
                void editorEdit({
                  do: 'setAutomationMode',
                  track: view.track,
                  mode: event.target.value as AutomationMode,
                });
              }}
            >
              {MODES.map((mode) => (
                <option key={mode} value={mode}>
                  {t(`editor.automationModes.${mode}`)}
                </option>
              ))}
            </select>

            {/* ⛔ TASK-437G (the owner: *"everything in the editor"* a small icon): the
                lane's three acts are icons; the lane itself stays as it is (*"the
                Automation lanes are great"*). */}
            <IconButton
              size="sm"
              glyph="eraseCurve"
              label={t('editor.clearAutomation')}
              disabled={lane === undefined}
              testId="auto-clear"
              onClick={() => {
                void editorEdit({ do: 'removeAutomation', track: view.track, target });
              }}
            />

            {/* ⛔ **Save as Kata…** — TASK-062, FR-023, § F-12. The drawn curve
                becomes a named shape that can be stamped anywhere, and editing
                it reaches every stamp. */}
            <IconButton
              size="sm"
              glyph="savePreset"
              label={t('editor.saveKata')}
              disabled={lane === undefined || lane.points.length === 0}
              testId="kata-save"
              onClick={() => {
                // ⛔ CRA3 — the span the CLIP covers on the timeline, which is
                // where the lane's points are. `0 … lengthTicks` was the
                // pattern's own span, and saved bar 1 for a clip at bar 9.
                void editorEdit({
                  do: 'saveKata',
                  track: view.track,
                  target,
                  fromTick: view.clipStartTick,
                  toTick: view.clipStartTick + view.windowLengthTicks,
                  // ⚠ Named for the parameter it came from, which is what a
                  // producer would have typed. Renaming is one edit away and a
                  // dialog before every save is a dialog before every save.
                  name: t(`editor.parameters.${nameOf(target)}`),
                  lengthBeats: Math.max(1, view.windowLengthTicks / view.ppq),
                });
              }}
            />

            {/* ⛔ **The Kata browser.** Stamping one is a REFERENCE — editing
                the shape changes every stamp of it, everywhere. */}
            <label className="wavelyne-roll-field">
              <span className="wavelyne-strip-input-label">{t('editor.kata')}</span>
              <select
                className="wavelyne-roll-select"
                value=""
                data-testid="kata-picker"
                onChange={(event) => {
                  const chosen = event.target.value;
                  if (chosen === '') return;
                  void editorEdit({
                    do: 'stampKata',
                    track: view.track,
                    target,
                    // ⛔ CRA3 — over the clip, on the timeline.
                    stamp: {
                      kata: chosen,
                      startTick: view.clipStartTick,
                      lengthTicks: view.windowLengthTicks,
                      amount: 1,
                      offset: 0,
                      variance: 0,
                      // ⛔ **Its own seed, drawn once and STORED.** § F-12:
                      // *"the same project always renders the same
                      // automation."* A seed picked at render time would give a
                      // mix that changed every time it was opened.
                      seed: Math.floor(Math.random() * 0xffff_ffff),
                    },
                  });
                }}
              >
                <option value="">…</option>
                {view.katas.map((kata) => (
                  <option key={kata.id} value={kata.id}>
                    {kata.name}
                  </option>
                ))}
              </select>
            </label>

            {/* ⛔ **Detach** — § F-12. Turns the stamps into plain points that
                render identically, for a producer who wants the shape without
                the link. */}
            <IconButton
              size="sm"
              glyph="detach"
              label={t('editor.detachKata')}
              disabled={(lane?.stamps.length ?? 0) === 0}
              testId="kata-detach"
              onClick={() => {
                void editorEdit({ do: 'detachStamps', track: view.track, target });
              }}
            />
          </>
        )}
      </div>

      {shown && (
        <div
          ref={box}
          className="wavelyne-auto-surface"
          role="application"
          data-testid="auto-surface"
          aria-label={t('editor.automationFor', {
            parameter: t(`editor.parameters.${nameOf(target)}`),
          })}
          data-hint={t('hints.automation')}
          tabIndex={0}
          onKeyDown={(event) => {
            const result = pointKey(
              event.key,
              {
                shift: event.shiftKey,
                ctrl: event.ctrlKey,
                alt: event.altKey,
                meta: event.metaKey,
              },
              points,
              cursor,
            );
            if (result === null) return;
            event.preventDefault();
            setCursor(result.cursor);
            if (result.points !== undefined) commit(result.points);
          }}
          onPointerDown={(event) => {
            if (event.button !== 0) return;
            event.currentTarget.setPointerCapture(event.pointerId);
            const rect = event.currentTarget.getBoundingClientRect();
            const drawn = measured(event);
            const x = event.clientX - rect.left;
            const y = event.clientY - rect.top;

            // ⛔ **A press ON a point with the curve tool grabs its handle.**
            // That is what FR-021's *per-point curve handles* are: a vertical
            // drag on an existing point bends the segment it leaves.
            grabbed.current = tool === 'curve' ? pointAt(points, x, y, drawn) : undefined;

            const held = { tick: tracedTick(xToTick(x, drawn)), value: yToValue(y, drawn), y };
            anchor.current = held;
            traced.current = new Map([[held.tick, held.value]]);
          }}
          onPointerMove={(event) => {
            if (anchor.current === null) return;
            const rect = event.currentTarget.getBoundingClientRect();
            const drawn = measured(event);
            const x = event.clientX - rect.left;
            const y = event.clientY - rect.top;
            if (grabbed.current === undefined) {
              traced.current.set(tracedTick(xToTick(x, drawn)), yToValue(y, drawn));
            }
          }}
          onPointerUp={(event) => {
            const held = anchor.current;
            anchor.current = null;
            const drawn = measured(event);
            const rect = event.currentTarget.getBoundingClientRect();
            const x = event.clientX - rect.left;
            const y = event.clientY - rect.top;
            if (held === null) return;

            const at = grabbed.current;
            grabbed.current = undefined;
            if (at !== undefined) {
              // ⛔ A curve HANDLE: the point stays where it is and only its bend
              // changes. Moving it as well would make one gesture do two things.
              const next = points.map((point, index) =>
                index === at ? { ...point, curve: (held.y - y) * BEND_PER_PIXEL } : point,
              );
              commit(next);
              traced.current = new Map();
              return;
            }

            const last = { tick: tracedTick(xToTick(x, drawn)), value: yToValue(y, drawn) };
            const next = applyTool(
              points,
              tool,
              traced.current,
              held,
              last,
              Math.max(1, view.ppq / 4),
              0,
            );
            traced.current = new Map();
            commit(next);
          }}
          onPointerCancel={() => {
            // ⛔ A cancelled sweep changes nothing.
            anchor.current = null;
            grabbed.current = undefined;
            traced.current = new Map();
          }}
        >
          <canvas ref={canvas} className="wavelyne-roll-surface" />
        </div>
      )}
      {shown && <PointSaidLine said={said} />}
    </div>
  );
}

/** ⛔ TASK-1343 (1): the point under the cursor, said — a polite live region by its role. */
function PointSaidLine({ said }: { readonly said: ReturnType<typeof pointSaid> }) {
  const { t } = useTranslation();
  return (
    <output className="wavelyne-visually-hidden" data-testid="auto-point-said">
      {'params' in said ? t(said.key, said.params) : t(said.key)}
    </output>
  );
}
