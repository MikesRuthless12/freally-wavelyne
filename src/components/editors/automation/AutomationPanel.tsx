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
 */

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { AutomationMode } from '../../../bindings/AutomationMode';
import type { AutomationPoint } from '../../../bindings/AutomationPoint';
import type { AutomationTarget } from '../../../bindings/AutomationTarget';
import { prepareCanvas, readPalette, type Palette } from '../../arrangement/draw';
import { edit as editorEdit, useEditor } from '../../../state/editor';

import {
  applyTool,
  pointAt,
  tickToX,
  tracedTick,
  valueToY,
  xToTick,
  yToValue,
  type AutoLayout,
  type AutoTool,
} from './layout';

/** The tools, in the order FR-021 lists them. */
const TOOLS: readonly AutoTool[] = ['draw', 'pencil', 'line', 'curve'];

/** The modes, in the order every DAW shows them. */
const MODES: readonly AutomationMode[] = ['read', 'write', 'latch', 'touch', 'off'];

/** The parameters the picker offers. ⚠ Device parameters arrive with Phase 6. */
const TARGETS: readonly AutomationTarget[] = [{ on: 'volume' }, { on: 'pan' }, { on: 'mute' }];

/** How far a `curve` drag bends per pixel. */
const BEND_PER_PIXEL = 0.02;

/** What one target is called, for a `key` and a picker value. */
function nameOf(target: AutomationTarget): string {
  return target.on;
}

export function AutomationPanel() {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<Palette | null>(null);
  /** What the pointer has traced so far, committed as ONE operation. */
  const traced = useRef(new Map<number, number>());
  const anchor = useRef<{ tick: number; value: number; y: number } | null>(null);
  const grabbed = useRef<number | undefined>(undefined);
  const [, redraw] = useState(0);

  const view = useEditor((state) => state.view);
  const [tool, setTool] = useState<AutoTool>('draw');
  const [target, setTarget] = useState<AutomationTarget>({ on: 'volume' });
  const [shown, setShown] = useState(true);

  const lane = useMemo(
    () => view?.automation.find((each) => each.target.on === target.on),
    [view?.automation, target],
  );
  const points = useMemo(() => lane?.points ?? [], [lane]);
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

  const frame = useCallback((): void => {
    const element = canvas.current;
    const holder = box.current;
    if (element === null || holder === null || view === undefined) return;
    const prepared = prepareCanvas(element, holder);
    if (prepared === null) return;
    const { ctx, width, height } = prepared;
    if (palette.current === null) palette.current = readPalette(holder);
    const colours = palette.current;
    const drawn: AutoLayout = { ...layout, width, height };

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
    if (resolved !== undefined && resolved.length > 1) {
      ctx.strokeStyle = colours.textMuted;
      ctx.lineWidth = 1;
      ctx.beginPath();
      resolved.forEach((value, at) => {
        const tick = (view.lengthTicks * at) / resolved.length;
        const x = tickToX(tick, drawn);
        const y = valueToY(value, drawn);
        if (at === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      });
      ctx.stroke();
    }

    if (preview.length > 0) {
      ctx.strokeStyle = colours.signal;
      ctx.lineWidth = 2;
      ctx.beginPath();
      preview.forEach((point, at) => {
        const x = tickToX(point.tick, drawn);
        const y = valueToY(point.value, drawn);
        if (at === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      });
      ctx.stroke();

      // ⛔ **A handle on every point**, because FR-021 asks for per-point curve
      // handles and a handle nobody can see is one nobody can drag.
      ctx.fillStyle = colours.primary;
      for (const point of preview) {
        ctx.fillRect(tickToX(point.tick, drawn) - 3, valueToY(point.value, drawn) - 3, 6, 6);
      }
    }
  }, [view, points, resolved, layout, tool]);

  useEffect(() => {
    let handle = 0;
    const tick = (): void => {
      frame();
      handle = requestAnimationFrame(tick);
    };
    handle = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(handle);
    };
  }, [frame]);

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

  const measured = (event: React.PointerEvent<HTMLDivElement>): AutoLayout => {
    const rect = event.currentTarget.getBoundingClientRect();
    return { ...layout, width: rect.width, height: rect.height };
  };

  const commit = (next: AutomationPoint[]): void => {
    void editorEdit({
      do: 'setAutomation',
      track: view.track,
      target,
      points: next,
    });
  };

  return (
    <div className="wavelyne-auto" data-testid="automation-panel">
      <div className="wavelyne-auto-head">
        <button
          type="button"
          className="wavelyne-roll-button"
          aria-pressed={shown}
          data-testid="auto-show"
          title={t('editor.automation')}
          onClick={() => {
            setShown(!shown);
          }}
        >
          {t('editor.automation')}
        </button>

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

            <button
              type="button"
              className="wavelyne-roll-button"
              disabled={lane === undefined}
              data-testid="auto-clear"
              title={t('editor.clearAutomation')}
              onClick={() => {
                void editorEdit({ do: 'removeAutomation', track: view.track, target });
              }}
            >
              {t('editor.clearAutomation')}
            </button>

            {/* ⛔ **Save as Kata…** — TASK-062, FR-023, § F-12. The drawn curve
                becomes a named shape that can be stamped anywhere, and editing
                it reaches every stamp. */}
            <button
              type="button"
              className="wavelyne-roll-button"
              disabled={lane === undefined || lane.points.length === 0}
              data-testid="kata-save"
              title={t('editor.saveKata')}
              onClick={() => {
                void editorEdit({
                  do: 'saveKata',
                  track: view.track,
                  target,
                  fromTick: 0,
                  toTick: view.lengthTicks,
                  // ⚠ Named for the parameter it came from, which is what a
                  // producer would have typed. Renaming is one edit away and a
                  // dialog before every save is a dialog before every save.
                  name: t(`editor.parameters.${nameOf(target)}`),
                  lengthBeats: Math.max(1, view.lengthTicks / view.ppq),
                });
              }}
            >
              {t('editor.saveKata')}
            </button>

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
                    stamp: {
                      kata: chosen,
                      startTick: 0,
                      lengthTicks: view.lengthTicks,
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
            <button
              type="button"
              className="wavelyne-roll-button"
              disabled={(lane?.stamps.length ?? 0) === 0}
              data-testid="kata-detach"
              title={t('editor.detachKata')}
              onClick={() => {
                void editorEdit({ do: 'detachStamps', track: view.track, target });
              }}
            >
              {t('editor.detachKata')}
            </button>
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
            redraw((n) => n + 1);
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
            redraw((n) => n + 1);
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
    </div>
  );
}
