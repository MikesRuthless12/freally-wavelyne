/**
 * ⛔⛔ **AN INSTRUMENT'S ENVELOPES, DRAWN BY HAND** — TASK-378, stage 2.
 *
 * ▶ Freally Handscore's envelope editor, merged onto a device instead of a song
 * part: `Crucible`'s Volume, Filter, Pitch and Pan envelopes, each with an A
 * and a B shape. Pick the envelope and the side, then draw on the curve
 * (`Curve`), type the chosen point's numbers, hold a point and loop back to
 * another, or start from one of the starting shapes.
 *
 * ## ⛔ Two doors, and which edit goes through which
 *
 * - **A drawn shape** goes through `onDraw` — `device_draw_envelope`, which
 *   writes the device's drawn block AND turns that side's `Shape` control to
 *   *Drawn*, in one undoable operation. ⚠ Only at a gesture's end: a pointer
 *   let go, a number committed, a key pressed. A drag previews here and sends
 *   nothing until it ends. *Reset* draws nothing (`null`): the drawing goes and
 *   the control is back at `Init`.
 * - **A starting shape, and an envelope switched on or off**, are controls —
 *   the panel's own `onParam`, the door every knob uses.
 *
 * ⚠ The shape drawn is the one the backend answers with (`EnvelopeTrace`'s
 * `a` and `b`: as it PLAYS — a starting shape or the drawn one), so a shape the
 * engine would play differently is never what the curve shows.
 *
 * ## ⚠ What Handscore's editor had and this one does not
 *
 * Its live note dots (they rode Handscore's song clock; the face above is the
 * runtime's own trace), *Copy to* another part (one device here), its own
 * Undo and Redo (Wavelyne's global undo takes each committed draw), the
 * envelope's knobs (depth, time scale, velocity, key, morph, tempo lock and
 * trigger are the panel's controls below, in the grid), and the notice that a
 * hosted plugin shapes its own sound (`Crucible` is Wavelyne's).
 */

import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { EnvelopeTrace } from '../../../bindings/EnvelopeTrace';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { ShapeView } from '../../../bindings/ShapeView';
import { parseTyped } from '../../controls/gesture';
import { Selector } from '../../controls/Selector';
import { Toggle } from '../../controls/Toggle';
import { HardButton, HardToggle } from '../../hardware/HardButton';

import { Curve } from './Curve';
import {
  STARTING,
  useBendName,
  useKindName,
  useLoopName,
  useStartingName,
  type Starting,
} from './names';
import {
  BENDS,
  LOOPS,
  MAX_MS,
  clampTo,
  inBounds,
  shownTime,
  timeFromShown,
  withLoop,
  withLoopStart,
  withPoint,
  withSustain,
  type Bend,
  type LoopMode,
} from './shape';

export interface EnvelopeEditorProps {
  /** The device's name, for the labels a screen reader hears. */
  readonly name: string;
  /** Every envelope, in the instrument's order — the panel's `envelopes`. */
  readonly traces: readonly EnvelopeTrace[];
  /** The panel's controls, to find each envelope's own by id. */
  readonly params: readonly PanelParam[];
  /** Moves one control — the panel's own door. */
  readonly onParam: (index: number, value: number) => void;
  /**
   * ⛔ **Draws one side of one envelope** (`envelope` 0 Volume … 3 Pan, `side`
   * 0 A, 1 B), or takes the drawing away (`null`). One undo step each; return
   * its promise, and the curve shows what it sent until the answer is in.
   */
  readonly onDraw: (envelope: number, side: number, shape: ShapeView | null) => unknown;
}

/** The zoom's reach: a quarter of the shape's room to eight times it. */
const ZOOM_MIN = 0.25;
const ZOOM_MAX = 8;

/** A number on screen at the precision a producer reads it at. */
const rounded = (value: number, places: number): number => {
  const scale = 10 ** places;
  return Math.round(value * scale) / scale;
};

export function EnvelopeEditor({ name, traces, params, onParam, onDraw }: EnvelopeEditorProps) {
  const { t } = useTranslation();
  const kindName = useKindName();
  const bendName = useBendName();
  const loopName = useLoopName();
  const startingName = useStartingName();
  const [which, setWhich] = useState(0);
  const [side, setSide] = useState<0 | 1>(0);
  const [selected, setSelected] = useState<number | null>(null);
  const [zoom, setZoom] = useState(1);
  const [snap, setSnap] = useState(true);
  /**
   * ⚠ What a gesture shows while it moves, and what a kept one shows until the
   * backend's answer is in — for the envelope and side it was drawn on.
   */
  const [moving, setMoving] = useState<{ readonly key: string; readonly shape: ShapeView } | null>(
    null,
  );

  const trace = traces[which];
  if (trace === undefined) return null;
  // ⚠ The traces arrive in the instrument's order, which is the index
  // `device_draw_envelope` takes — so a tab's place IS its envelope.
  const kind = trace.kind;
  const key = `${which}:${side}`;
  const shape = moving?.key === key ? moving.shape : side === 0 ? trace.a : trace.b;
  const point = selected === null ? undefined : shape.points[selected];
  const chosen = point === undefined ? null : selected;

  /** A control of this envelope, by its field: its index into the panel, and the control. */
  const control = (envelope: string, field: string) => {
    const index = params.findIndex((param) => param.id === `env_${envelope}_${field}`);
    const param = params[index];
    return param === undefined ? undefined : { index, param };
  };
  const sync = (control(kind, 'sync')?.param.value ?? 0) >= 1;
  const morph = control(kind, 'morph')?.param.value ?? 0;
  const shapeControl = control(kind, side === 0 ? 'shape_a' : 'shape_b');
  const envelopeName = kindName(kind);

  /** A shape changed: shown now, and — at a gesture's end — drawn. */
  const change = (next: ShapeView, done: boolean) => {
    const shown = { key, shape: inBounds(next) };
    setMoving(shown);
    if (!done) return;
    const settle = () => {
      setMoving((was) => (was === shown ? null : was));
    };
    void Promise.resolve(onDraw(which, side, shown.shape)).then(settle, settle);
  };

  /** The chosen point changed by a typed number — kept only if it moved. */
  const editPoint = (patch: Parameters<typeof withPoint>[2]) => {
    if (chosen === null || point === undefined) return;
    const next = withPoint(shape, chosen, patch);
    const after = next.points[chosen];
    if (
      after !== undefined &&
      after.time === point.time &&
      after.level === point.level &&
      after.tension === point.tension &&
      after.bend === point.bend
    ) {
      return;
    }
    change(next, true);
  };

  const pick = (envelope: number, nextSide: 0 | 1) => {
    setWhich(envelope);
    setSide(nextSide);
    setSelected(null);
  };

  const timeUnit = sync ? t('score:envelope.beats') : t('score:envelope.ms');
  const sustain = shape.sustain;

  return (
    <section
      className="wavelyne-envelope-editor"
      aria-label={t('score:envelope.label', { part: name })}
      data-testid="envelope-editor"
    >
      <div className="wavelyne-envelope-bar">
        <div
          className="wavelyne-envelope-tabs"
          role="group"
          aria-label={t('score:envelope.toggle')}
        >
          {traces.map(({ kind: each }, index) => {
            const on = control(each, 'on');
            const label = kindName(each);
            const onLabel = t('score:envelope.on', { part: name, envelope: label });
            return (
              <span key={each} className="wavelyne-envelope-tab">
                <button
                  type="button"
                  className="wavelyne-envelope-pick"
                  aria-pressed={which === index}
                  data-testid={`envelope-tab-${each}`}
                  onClick={() => pick(index, side)}
                >
                  {label}
                </button>
                {on !== undefined && (
                  <HardToggle
                    on={on.param.value >= 1}
                    label={onLabel}
                    title={onLabel}
                    data-testid={`envelope-on-${each}`}
                    onClick={() => onParam(on.index, on.param.value >= 1 ? 0 : 1)}
                  />
                )}
              </span>
            );
          })}
        </div>
        <div className="wavelyne-envelope-sides" role="group">
          <button
            type="button"
            className="wavelyne-envelope-pick"
            aria-pressed={side === 0}
            data-testid="envelope-side-a"
            onClick={() => pick(which, 0)}
          >
            A
          </button>
          <button
            type="button"
            className="wavelyne-envelope-pick"
            aria-pressed={side === 1}
            data-testid="envelope-side-b"
            onClick={() => pick(which, 1)}
          >
            B
          </button>
        </div>
      </div>

      <div className="wavelyne-envelope-bar">
        {shapeControl !== undefined && (
          <Selector<'' | Starting>
            label={t('score:envelope.start')}
            value=""
            options={[
              { value: '', label: '—' },
              ...STARTING.filter(([, choice]) => shapeControl.param.choices.includes(choice)).map(
                ([each]) => ({ value: each, label: startingName(each) }),
              ),
            ]}
            onChange={(next) => {
              const choice = STARTING.find(([each]) => each === next)?.[1];
              if (choice === undefined) return;
              const at = shapeControl.param.choices.indexOf(choice);
              if (at < 0) return;
              // ⛔ A control, not a drawing: the panel's own door.
              setMoving(null);
              setSelected(null);
              onParam(shapeControl.index, at);
            }}
            testId="envelope-start"
          />
        )}
        <HardButton
          data-testid="envelope-reset"
          onClick={() => {
            setMoving(null);
            setSelected(null);
            void onDraw(which, side, null);
          }}
        >
          {t('score:envelope.reset')}
        </HardButton>
        <Toggle
          label={t('score:envelope.snap')}
          checked={snap}
          onChange={setSnap}
          testId="envelope-snap"
        />
        <HardButton
          aria-label={t('score:envelope.zoomOut')}
          title={t('score:envelope.zoomOut')}
          disabled={zoom <= ZOOM_MIN}
          onClick={() => setZoom((z) => Math.max(ZOOM_MIN, z / 2))}
          data-testid="envelope-zoom-out"
        >
          −
        </HardButton>
        <HardButton
          aria-label={t('score:envelope.zoomIn')}
          title={t('score:envelope.zoomIn')}
          disabled={zoom >= ZOOM_MAX}
          onClick={() => setZoom((z) => Math.min(ZOOM_MAX, z * 2))}
          data-testid="envelope-zoom-in"
        >
          +
        </HardButton>
      </div>

      <Curve
        kind={kind}
        label={t('score:envelope.curve', { envelope: envelopeName, part: name })}
        shape={shape}
        other={morph > 0 || side === 1 ? (side === 0 ? trace.b : trace.a) : null}
        sync={sync}
        zoom={zoom}
        snap={snap}
        selected={chosen}
        onSelect={setSelected}
        onShape={change}
      />
      <p className="wavelyne-envelope-hint">{t('score:envelope.hint')}</p>

      <div className="wavelyne-envelope-fields" data-testid="envelope-fields">
        {point !== undefined && chosen !== null ? (
          <>
            <span className="wavelyne-envelope-which">
              {t('score:envelope.point', { n: chosen + 1 })}
            </span>
            <PointNumber
              label={t('score:envelope.time')}
              unit={timeUnit}
              value={rounded(shownTime(point.time, sync), sync ? 4 : 2)}
              step={sync ? 1 / 16 : 1}
              testId="envelope-time"
              onValue={(typed) =>
                editPoint({ time: clampTo(timeFromShown(typed, sync), 0, MAX_MS) })
              }
            />
            <PointNumber
              label={t('score:envelope.level')}
              value={Math.round(point.level * 100)}
              step={1}
              testId="envelope-level"
              onValue={(typed) => editPoint({ level: clampTo(typed / 100, 0, 1) })}
            />
            <PointNumber
              label={t('score:envelope.tension')}
              value={Math.round(point.tension * 100)}
              step={1}
              testId="envelope-tension"
              onValue={(typed) => editPoint({ tension: clampTo(typed / 100, -1, 1) })}
            />
            <Selector<Bend>
              label={t('score:envelope.bend')}
              value={point.bend}
              options={BENDS.map((each) => ({ value: each, label: bendName(each) }))}
              onChange={(bend) => editPoint({ bend })}
              testId="envelope-bend-kind"
            />
          </>
        ) : (
          <span className="wavelyne-envelope-which">{t('score:envelope.choose')}</span>
        )}
      </div>

      <div className="wavelyne-envelope-fields">
        <Selector<string>
          label={t('score:envelope.sustain')}
          value={sustain === null ? '' : String(sustain)}
          options={[
            { value: '', label: t('score:envelope.none') },
            ...shape.points.map((_, i) => ({
              value: String(i),
              label: t('score:envelope.point', { n: i + 1 }),
            })),
          ]}
          onChange={(next) => change(withSustain(shape, next === '' ? null : Number(next)), true)}
          testId="envelope-sustain"
        />
        <Selector<LoopMode>
          label={t('score:envelope.loop')}
          value={shape.loopMode}
          options={LOOPS.map((each) => ({ value: each, label: loopName(each) }))}
          onChange={(mode) => change(withLoop(shape, mode), true)}
          testId="envelope-loop-mode"
        />
        {shape.loopMode !== 'off' && sustain !== null && shape.loopStart !== null && (
          <Selector<string>
            label={t('devices.envelopeLoopFrom')}
            value={String(shape.loopStart)}
            options={shape.points.slice(0, sustain + 1).map((_, i) => ({
              value: String(i),
              label: t('score:envelope.point', { n: i + 1 }),
            }))}
            onChange={(next) => change(withLoopStart(shape, Number(next)), true)}
            testId="envelope-loop-start"
          />
        )}
      </div>
    </section>
  );
}

/**
 * ⛔ **A number typed for the chosen point: kept on Enter or when the field is
 * left, and only when it changed.** ⚠ Leaving a field untouched sends nothing
 * — every send is a drawing and an undo step.
 */
function PointNumber({
  label,
  unit,
  value,
  step,
  testId,
  onValue,
}: {
  readonly label: string;
  readonly unit?: string;
  readonly value: number;
  readonly step: number;
  readonly testId: string;
  readonly onValue: (value: number) => void;
}) {
  const id = useId();
  return (
    <div className="wavelyne-field-row">
      <span className="wavelyne-field-text">
        <label className="wavelyne-field-label" htmlFor={id}>
          {label}
        </label>
      </span>
      <span className="wavelyne-number-wrap">
        <input
          // ⚠ Keyed by the value, so a shape that moved under the field — a
          // drag, a peer's edit, the backend's answer — shows its new number.
          key={value}
          id={id}
          type="number"
          inputMode="decimal"
          className="wavelyne-number"
          defaultValue={value}
          step={step}
          data-testid={testId}
          onBlur={(event) => {
            const typed = parseTyped(event.currentTarget.value);
            // ⚠ Back to what is held; a kept number comes back as the new value.
            event.currentTarget.value = String(value);
            if (typed !== null && typed !== value) onValue(typed);
          }}
          onKeyDown={(event) => {
            // ⚠ The shortcut dispatcher must not take Delete, Space or a digit
            // out of a number being typed.
            event.stopPropagation();
            if (event.key === 'Enter') event.currentTarget.blur();
            if (event.key === 'Escape') {
              event.currentTarget.value = String(value);
              event.currentTarget.blur();
            }
          }}
        />
        {unit !== undefined && (
          <span className="wavelyne-number-unit" aria-hidden="true">
            {unit}
          </span>
        )}
      </span>
    </div>
  );
}
