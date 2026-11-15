/**
 * ⛔⛔ **EVERY CONTROL OF WAVELYNE WAVETABLE, DRAWN AS WHAT IT IS** — TASK-674, THE LAYOUT PASS's
 * rule 2 (`design-system/freally-wavelyne/MASTER.md`):
 *
 * - a continuous control is **the fleet knob** (`ParamKnob`: the dark graphite knob, the green
 *   pointer and arc, the same in both themes) — larger for a section's main controls;
 * - an on/off control is **an icon toggle** with its name beside it (the toggles' four looks are
 *   the kit cap's own);
 * - two to five short choices are **a segmented switch**; more, or long ones, **a dropdown**.
 *
 * ⛔ Every one turns the synth through the face's one door (`onParam`), as the panel's knobs do.
 * ⛔ **A knob the matrix can move is a drop target**: a modulation source dragged from the dock
 * and let go over it is routed to it (`data-wt-dest`, `ModDock`); a knob already moved by the
 * matrix wears a ring of its depths under it (`ModRing`) — each depth a tick to drag (TASK-674):
 * sideways sets that routing's depth, one undo step when the press lets go; the arrows move it a
 * step at a time.
 */

import { useRef, useState, type KeyboardEvent, type PointerEvent, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import type { MatrixSlotView } from '../../../bindings/MatrixSlotView';

import { Dropdown } from '../../kit/Dropdown';
import { IconToggle } from '../../kit/IconButton';
import { Group } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';
import type { GlyphName } from '../../glyphs/geometry';
import { ParamKnob } from '../ParamKnob';
import {
  DETAIL_KNOB,
  FaceContext,
  MAIN_KNOB,
  kindOf,
  useFace,
  useLabel,
  useModDrag,
  type FaceState,
} from './face';

export function FaceProvider({
  value,
  children,
}: {
  readonly value: FaceState;
  readonly children: ReactNode;
}) {
  return <FaceContext.Provider value={value}>{children}</FaceContext.Provider>;
}

/** How far a tick is dragged for a whole depth, px (the ring's width). */
export const RING_SPAN = 40;
/** A depth step by the arrows. */
const RING_STEP = 0.05;

/** ⛔ **One routing's depth on a knob's ring** — a tick to drag sideways or step with the arrows. */
function RingTick({
  slot,
  index,
  source,
  control,
}: {
  readonly slot: MatrixSlotView;
  readonly index: number;
  readonly source: string;
  readonly control: string;
}) {
  const { t } = useTranslation();
  const { onDepth } = useFace();
  const [draft, setDraft] = useState<number | null>(null);
  const from = useRef<{ readonly x: number; readonly amount: number } | null>(null);
  const amount = draft ?? slot.amount;
  const set = (value: number) =>
    onDepth(index, { ...slot, amount: Math.max(-1, Math.min(1, value)) });
  const onDown = (event: PointerEvent<HTMLSpanElement>) => {
    if (event.button !== 0) return;
    event.stopPropagation();
    event.currentTarget.setPointerCapture(event.pointerId);
    from.current = { x: event.clientX, amount: slot.amount };
  };
  const onMove = (event: PointerEvent<HTMLSpanElement>) => {
    const start = from.current;
    if (start === null) return;
    const next = Math.max(-1, Math.min(1, start.amount + (event.clientX - start.x) / RING_SPAN));
    setDraft(Math.round(next * 100) / 100);
  };
  const onUp = () => {
    const start = from.current;
    from.current = null;
    // ⛔ One edit a drag, and none for a press that never moved.
    if (start !== null && draft !== null && draft !== start.amount) set(draft);
    setDraft(null);
  };
  const onKey = (event: KeyboardEvent<HTMLSpanElement>) => {
    const by =
      event.key === 'ArrowRight' || event.key === 'ArrowUp'
        ? RING_STEP
        : event.key === 'ArrowLeft' || event.key === 'ArrowDown'
          ? -RING_STEP
          : 0;
    if (event.key === 'Home') set(-1);
    else if (event.key === 'End') set(1);
    else if (by !== 0) set(slot.amount + by);
    else return;
    event.preventDefault();
  };
  const percent = Math.round(amount * 100);
  return (
    <span
      role="slider"
      tabIndex={0}
      className="wavelyne-wt-ring-tick"
      aria-label={t('wavetable.ring.depthOf', { source, control })}
      aria-valuemin={-100}
      aria-valuemax={100}
      aria-valuenow={percent}
      aria-valuetext={t('wavetable.matrix.depth', { source, amount: percent })}
      data-sign={amount < 0 ? 'down' : 'up'}
      data-bypass={slot.bypass ? 'true' : undefined}
      data-dragging={draft === null ? undefined : 'true'}
      data-testid={`wt-ring-${String(slot.destination)}-${String(index)}`}
      onPointerDown={onDown}
      onPointerMove={onMove}
      onPointerUp={onUp}
      onPointerCancel={onUp}
      onKeyDown={onKey}
    >
      <span
        className="wavelyne-wt-ring-bar"
        aria-hidden="true"
        style={{ inlineSize: `${String(Math.max(8, Math.round(Math.abs(amount) * 100)))}%` }}
      />
    </span>
  );
}

/** ⛔ The ring of depths under a knob the matrix moves: one tick a route, its amount its length. */
export function ModRing({ index, label }: { readonly index: number; readonly label: string }) {
  const { t } = useTranslation();
  const { routes, sources } = useFace();
  const moving = routes.get(index);
  if (moving === undefined || moving.length === 0) return null;
  const nameOf = (slot: MatrixSlotView) => sources.get(slot.source)?.name ?? String(slot.source);
  const said = moving
    .map(({ slot }) =>
      t('wavetable.matrix.depth', { source: nameOf(slot), amount: Math.round(slot.amount * 100) }),
    )
    .join(', ');
  return (
    <span
      className="wavelyne-wt-ring"
      role="group"
      aria-label={t('wavetable.matrix.movedBy', { control: label, sources: said })}
      data-tip={said}
      data-testid={`wt-ring-${String(index)}`}
    >
      {moving.map(({ slot, index: place }) => (
        <RingTick key={place} slot={slot} index={place} source={nameOf(slot)} control={label} />
      ))}
    </span>
  );
}

/** A switch's glyph, by what it switches. */
function glyphFor(id: string): GlyphName {
  if (id.endsWith('_on') || id === 'arp' || id === 'clips') return 'confirm';
  if (id.includes('reverse')) return 'reverse';
  if (id.includes('loop')) return 'repeat';
  if (id.includes('freeze')) return 'pause';
  if (id.includes('tempo') || id.includes('sync')) return 'follow';
  if (id.includes('latch') || id.includes('lock')) return 'link';
  if (id.includes('legato') || id.includes('glide')) return 'portamento';
  if (id.includes('track')) return 'pianoRoll';
  return 'confirm';
}

/** ⛔⛔ **One control, by its id** — `null` for an id the device does not have. */
export function Ctl({
  id,
  main = false,
  label,
}: {
  readonly id: string;
  /** One of its section's main controls: a larger knob. */
  readonly main?: boolean;
  /** ⚠ A name of its own here, where the panel's is longer than the place needs. */
  readonly label?: string;
}) {
  const { byId, onParam, destinations } = useFace();
  const held = byId.get(id);
  const named = useLabel(held?.param);
  const over = useModDrag((state) => state.over === held?.index);
  const dragging = useModDrag((state) => state.source !== null);
  if (held === undefined) return null;
  const { param, index } = held;
  const name = label ?? named;
  const testId = `wt-param-${id}`;
  switch (kindOf(param)) {
    case 'toggle':
      return (
        <div className="wavelyne-wt-switch">
          <IconToggle
            glyph={glyphFor(id)}
            label={name}
            testId={testId}
            size="sm"
            on={param.value >= 0.5}
            onChange={(on) => onParam(index, on ? 1 : 0)}
          />
          <span className="wavelyne-wt-switch-name" aria-hidden="true">
            {name}
          </span>
        </div>
      );
    case 'segmented':
      return (
        <Segmented
          label={name}
          showLabel
          tip={name}
          testId={testId}
          value={String(Math.round(param.value))}
          options={param.choices.map((choice, at) => ({ value: String(at), label: choice }))}
          onChange={(next) => onParam(index, Number(next))}
        />
      );
    case 'dropdown':
      return (
        <Dropdown
          label={name}
          testId={testId}
          value={String(Math.round(param.value))}
          options={param.choices.map((choice, at) => ({ value: String(at), label: choice }))}
          onChange={(next) => onParam(index, Number(next))}
        />
      );
    default: {
      const target = destinations.has(index);
      return (
        <div
          className="wavelyne-wt-knob"
          data-wt-dest={target ? String(index) : undefined}
          data-over={over ? 'true' : undefined}
          data-armed={target && dragging ? 'true' : undefined}
        >
          <ParamKnob
            param={param}
            label={name}
            size={main ? MAIN_KNOB : DETAIL_KNOB}
            onChange={(value) => onParam(index, value)}
            testId={testId}
          />
          <ModRing index={index} label={name} />
        </div>
      );
    }
  }
}

/** ⛔ A group of controls under its engraved label (rule 5: groups split by rules). */
export function Cluster({
  label,
  ids,
  main = false,
  testId,
  children,
}: {
  readonly label: string;
  readonly ids?: readonly string[];
  readonly main?: boolean;
  readonly testId?: string;
  readonly children?: ReactNode;
}) {
  return (
    <Group label={label} {...(testId === undefined ? {} : { testId })}>
      <div className="wavelyne-wt-controls" data-main={main ? 'true' : undefined}>
        {ids?.map((id) => (
          <Ctl key={id} id={id} main={main} />
        ))}
        {children}
      </div>
    </Group>
  );
}
