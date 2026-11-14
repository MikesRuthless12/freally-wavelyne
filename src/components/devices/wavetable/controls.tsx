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
 * matrix wears a ring of its depths under it (`ModRing`).
 */

import { createContext, useContext, useMemo, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { create } from 'zustand';

import type { MatrixSlotView } from '../../../bindings/MatrixSlotView';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { SourceEntry } from '../../../bindings/SourceEntry';
import { Dropdown } from '../../kit/Dropdown';
import { IconToggle } from '../../kit/IconButton';
import { Group } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';
import type { GlyphName } from '../../glyphs/geometry';
import { ParamKnob } from '../ParamKnob';

/** ⚠ A choice of this many or fewer, each this short, is a segmented switch; else a dropdown. */
export const SEGMENTS = 5;
export const SHORT = 9;
/** The knobs' sizes, px. */
export const MAIN_KNOB = 56;
export const DETAIL_KNOB = 40;

/** One control and its place in the device's list. */
export interface Held {
  readonly param: PanelParam;
  readonly index: number;
}

/** ⛔ What every part of the face reads: the device, its controls, its routes. */
export interface FaceState {
  readonly track: string;
  readonly device: string;
  /** Every control, by id. */
  readonly byId: ReadonlyMap<string, Held>;
  /** Turns a control, in its own units. */
  readonly onParam: (index: number, value: number) => void;
  /** The matrix's slots that move each control, by its index. */
  readonly routes: ReadonlyMap<number, readonly MatrixSlotView[]>;
  /** The modulation sources, by id. */
  readonly sources: ReadonlyMap<number, SourceEntry>;
  /** The controls the matrix can move, by index. */
  readonly destinations: ReadonlySet<number>;
}

const FaceContext = createContext<FaceState | null>(null);

export function FaceProvider({
  value,
  children,
}: {
  readonly value: FaceState;
  readonly children: ReactNode;
}) {
  return <FaceContext.Provider value={value}>{children}</FaceContext.Provider>;
}

/** ⛔ The face's state; ⚠ only inside `FaceProvider`. */
export function useFace(): FaceState {
  const face = useContext(FaceContext);
  if (face === null) throw new Error('a wavetable control outside its face');
  return face;
}

/** ⛔ The controls by id, built once a list. */
export function useById(params: readonly PanelParam[]): ReadonlyMap<string, Held> {
  return useMemo(
    () => new Map(params.map((param, index) => [param.id, { param, index }] as const)),
    [params],
  );
}

/** A control's value by id, or `fallback` for one the list does not hold. */
export function valueOf(byId: ReadonlyMap<string, Held>, id: string, fallback = 0): number {
  return byId.get(id)?.param.value ?? fallback;
}

/** ⛔ The dragged source and the knob under it — the dock's drag, which every knob watches. */
interface DragState {
  readonly source: SourceEntry | null;
  readonly over: number | null;
}

export const useModDrag = create<DragState>(() => ({ source: null, over: null }));

/** The kind of control a parameter is drawn as. */
export type Kind = 'toggle' | 'segmented' | 'dropdown' | 'knob';

/** ⛔ **What a control is drawn as** (rule 2). */
export function kindOf(param: PanelParam): Kind {
  if (param.choices.length === 2 && param.choices[0] === 'Off') return 'toggle';
  if (param.choices.length > 0) {
    return param.choices.length <= SEGMENTS && param.choices.every((c) => c.length <= SHORT)
      ? 'segmented'
      : 'dropdown';
  }
  return 'knob';
}

/** The control's label in the producer's language — `controlLabels.<key>`, English as the fallback. */
export function useLabel(param: PanelParam | undefined): string {
  const { t } = useTranslation();
  if (param === undefined) return '';
  return t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
}

/** ⛔ The ring of depths under a knob the matrix moves: one tick a route, its amount its length. */
export function ModRing({ index, label }: { readonly index: number; readonly label: string }) {
  const { t } = useTranslation();
  const { routes, sources } = useFace();
  const moving = routes.get(index);
  if (moving === undefined || moving.length === 0) return null;
  const said = moving
    .map((slot) =>
      t('wavetable.matrix.depth', {
        source: sources.get(slot.source)?.name ?? String(slot.source),
        amount: Math.round(slot.amount * 100),
      }),
    )
    .join(', ');
  return (
    <span
      className="wavelyne-wt-ring"
      role="img"
      aria-label={t('wavetable.matrix.movedBy', { control: label, sources: said })}
      data-tip={said}
      data-testid={`wt-ring-${String(index)}`}
    >
      {moving.map((slot, at) => (
        <span
          key={at}
          className="wavelyne-wt-ring-tick"
          data-sign={slot.amount < 0 ? 'down' : 'up'}
          data-bypass={slot.bypass ? 'true' : undefined}
          style={{ inlineSize: `${String(Math.max(8, Math.round(Math.abs(slot.amount) * 100)))}%` }}
        />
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
