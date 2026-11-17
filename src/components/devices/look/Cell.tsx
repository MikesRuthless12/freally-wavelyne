/**
 * ⛔⛔ **ONE CONTROL OF A LOOK FACE OR CARD, NAMED, ITS VALUE SHOWN** — TASK-679C.
 *
 * ▶ The owner's bar: *every knob named and its value shown, the name always visible, the value in
 * the mono readout.* So every control is a cell on the look's one grid: its name above in the
 * control type (12 px, Title Case, never over the control), then the control — the fleet knob, an
 * icon toggle, a segmented switch or a dropdown by THE LAYOUT PASS's rule 2 (`kindOf`) — and for a
 * knob its value in a recessed mono window under it.
 *
 * ⛔ Every change goes through the one door the panel's knobs use (`onParam`, the control's own
 * index and units). Its test id is the panel's: `param-<id>` (a card's: `device-knob-<card>-<id>`).
 */

import { useEffect, useRef, type ReactNode } from 'react';
import type { TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import type { GlyphName } from '../../glyphs/geometry';
import { Dropdown } from '../../kit/Dropdown';
import { IconToggle } from '../../kit/IconButton';
import { Segmented } from '../../kit/Segmented';
import { choiceOptions } from '../choices';
import { ParamKnob } from '../ParamKnob';
import type { ControlKind } from '../faceControl';
import { choiceOf, isOn, kindOf, type Found } from '../m13b/controls';

import { readoutTime } from './geometry';
import { KNOB_PX, useControlLabel, type CellSize } from './parts';

/** ⚠ A switch's glyph, where the family has one that says what it does; else the tick. */
const GLYPHS: Readonly<Record<string, GlyphName>> = {
  freeze: 'repeat',
  link: 'link',
  mirror: 'mirror',
  auto_gain: 'loudness',
  auto_gate: 'silence',
  oscillation_mute: 'silence',
  analog: 'bolt',
  bypass: 'stop',
};

/**
 * The name over a cell, in a row of one height across the row of cells, so every control below
 * it sits on one line. ⚠ Two lines at most; the whole name in the tooltip when it is cut.
 * `accessory` sits beside the name (the Time cell's tempo switch).
 */
export function CellName({
  text,
  accessory,
}: {
  readonly text: string;
  readonly accessory?: ReactNode;
}) {
  return (
    <span className="wavelyne-look-label">
      <span className="wavelyne-look-name" title={text} aria-hidden="true">
        {text}
      </span>
      {accessory}
    </span>
  );
}

/**
 * The divisions a synced time offers: every choice but the first (*Free*), each in the producer's
 * language (`choices.ts`).
 */
function divisions(t: TFunction, param: PanelParam): readonly { value: string; label: string }[] {
  return choiceOptions(t, param).slice(1);
}

/** ⚠ The division a time is synced to when its switch is first turned on: an eighth. */
function firstDivision(param: PanelParam): number {
  const eighth = param.choices.indexOf('1/8');
  return eighth > 0 ? eighth : 1;
}

/**
 * ⛔⛔ **A TIME AND ITS TEMPO, ONE CELL** — a delay's Time knob with its Sync riding under it.
 * Free, the knob; synced, the division in the knob's place and the time the engine reads now
 * (`liveSeconds`) in its window. ⚠ The switch beside the name turns the sync on (an eighth, or the
 * division last chosen) and off (*Free*): both are the Sync control's own values.
 */
export function SyncedCell({
  knob,
  sync,
  onParam,
  size,
  liveSeconds,
  testId,
}: {
  readonly knob: Found;
  readonly sync: Found;
  readonly onParam: (index: number, value: number) => void;
  readonly size: CellSize;
  readonly liveSeconds: number | null;
  readonly testId?: string;
}) {
  const { t } = useTranslation();
  const label = useControlLabel(knob.param);
  const syncLabel = useControlLabel(sync.param);
  const chosen = choiceOf(sync.param);
  const synced = chosen > 0;
  const last = useRef(synced ? chosen : firstDivision(sync.param));
  useEffect(() => {
    if (chosen > 0) last.current = chosen;
  }, [chosen]);
  const id = testId ?? `param-${knob.param.id}`;
  return (
    <div
      className="wavelyne-look-cell"
      data-size={size}
      data-kind="knob"
      data-control={knob.param.id}
      data-synced={synced ? 'true' : 'false'}
    >
      <CellName
        text={label}
        accessory={
          // ⚠ On a card the switch is the face's: the card shows what the time is, either way.
          size === 'card' ? undefined : (
            <IconToggle
              glyph="link"
              size="sm"
              label={t('look.syncToTempo', { name: label })}
              testId={`${id}-sync`}
              on={synced}
              onChange={(on) => onParam(sync.index, on ? last.current : 0)}
            />
          )
        }
      />
      {synced ? (
        <div className="wavelyne-look-synced">
          <div className="wavelyne-look-synced-dial">
            <Dropdown
              label={syncLabel}
              hideLabel
              testId={testId === undefined ? `param-${sync.param.id}` : `${testId}-division`}
              value={String(chosen)}
              options={divisions(t, sync.param)}
              onChange={(next) => onParam(sync.index, Number(next))}
            />
          </div>
          {/* ⚠ A card reads no readings: its window waits for none. */}
          {(liveSeconds !== null || size !== 'card') && (
            <span className="wavelyne-look-value" dir="ltr" data-testid={`${id}-now`}>
              {readoutTime(liveSeconds)}
            </span>
          )}
        </div>
      ) : (
        <ParamKnob
          param={knob.param}
          label={label}
          testId={id}
          size={KNOB_PX[size]}
          onChange={(value) => onParam(knob.index, value)}
        />
      )}
    </div>
  );
}

/** What a cell may be told by the face that draws it. */
export interface CellOptions {
  /** ⚠ The control's test id, where it is not the panel's `param-<id>` (a card's knobs). */
  readonly testId?: string | undefined;
  /**
   * ⚠ What it is drawn as, where the face that draws it decides (a family of faces built before
   * the rule keeps its own room for a segmented switch: `choices.ts`'s `SEGMENT_ROOM`).
   */
  readonly kind?: ControlKind | undefined;
  /** A toggle's glyph, where the face names one; else the family's, else the tick. */
  readonly glyph?: GlyphName | undefined;
  /** ⚠ A toggle's own drawing in place of a glyph (a face with icons of its own). */
  readonly icon?: ReactNode | undefined;
  /** ⚠ Without its name: a toggle whose group already says it (a module's own switch). */
  readonly bare?: boolean | undefined;
  /** ⚠ A shorter name than the control's own (a band's *Threshold*, not *Band 1 Threshold*). */
  readonly label?: string | undefined;
  /** ⚠ The choices offered, where they are not the control's own (a count as its numbers). */
  readonly choices?: readonly { readonly value: string; readonly label: string }[] | undefined;
}

/**
 * ⛔⛔ **A control as a cell of the look's grid, by itself** — the same cell for a look face and
 * for an older face of its own (`OwnFrame`): its name above, then the fleet knob with its value
 * in its window, an icon toggle, a segmented switch or a dropdown.
 */
export function ParamCell({
  param,
  index,
  onParam,
  size,
  testId,
  kind: asked,
  glyph,
  icon,
  bare = false,
  label: named,
  choices: offered,
}: CellOptions & {
  readonly param: PanelParam;
  /** Its place in the device's own order: what the one door takes. */
  readonly index: number;
  readonly onParam: (index: number, value: number) => void;
  readonly size: CellSize;
}) {
  const { t } = useTranslation();
  const own = useControlLabel(param);
  const label = named ?? own;
  const id = testId ?? `param-${param.id}`;
  const kind = asked ?? kindOf(param);
  // ⛔ The choices in the producer's language (`choices.ts`), never `param.choices` as they come.
  const choices = offered ?? choiceOptions(t, param);
  const choose = (next: string) => onParam(index, Number(next));
  return (
    <div
      className="wavelyne-look-cell"
      data-size={size}
      data-kind={kind}
      data-control={param.id}
      data-bare={bare ? 'true' : undefined}
    >
      {!bare && <CellName text={label} />}
      {kind === 'knob' ? (
        <ParamKnob
          param={param}
          label={label}
          testId={id}
          size={KNOB_PX[size]}
          onChange={(value) => onParam(index, value)}
        />
      ) : kind === 'toggle' ? (
        <IconToggle
          {...(icon === undefined ? { glyph: glyph ?? GLYPHS[param.id] ?? 'confirm' } : { icon })}
          label={label}
          testId={id}
          on={isOn(param)}
          size={size === 'main' ? 'md' : 'sm'}
          onChange={(on) => onParam(index, on ? 1 : 0)}
        />
      ) : kind === 'segmented' ? (
        <Segmented
          label={label}
          tip={label}
          testId={id}
          value={String(choiceOf(param))}
          options={[...choices]}
          onChange={choose}
        />
      ) : (
        <Dropdown
          label={label}
          hideLabel
          testId={id}
          value={String(choiceOf(param))}
          options={[...choices]}
          onChange={choose}
        />
      )}
    </div>
  );
}

/**
 * ⛔ **The look's cell around a control a face draws itself** (a knob with its modulation ring, a
 * knob whose write waits for the hand to rest): its name above, as every other cell's.
 */
export function CellFrame({
  control,
  kind = 'knob',
  size,
  name,
  children,
}: {
  /** The control's id. */
  readonly control: string;
  readonly kind?: ControlKind;
  readonly size: CellSize;
  readonly name: string;
  readonly children: ReactNode;
}) {
  return (
    <div className="wavelyne-look-cell" data-size={size} data-kind={kind} data-control={control}>
      <CellName text={name} />
      {children}
    </div>
  );
}

/** ⛔ A control found by its id, as a cell: {@link ParamCell} at its own place. */
export function Cell({
  found,
  onParam,
  size,
  ...options
}: CellOptions & {
  readonly found: Found;
  readonly onParam: (index: number, value: number) => void;
  readonly size: CellSize;
}) {
  return (
    <ParamCell param={found.param} index={found.index} onParam={onParam} size={size} {...options} />
  );
}

/** ⛔ **Each of `ids` the device has, as cells**, in order. ⚠ An id it lacks draws nothing. */
export function Cells({
  ids,
  found,
  onParam,
  size,
}: {
  readonly ids: readonly string[];
  readonly found: ReadonlyMap<string, Found>;
  readonly onParam: (index: number, value: number) => void;
  readonly size: CellSize;
}) {
  return (
    <>
      {ids.map((id) => {
        const control = found.get(id);
        return control === undefined ? null : (
          <Cell key={id} found={control} onParam={onParam} size={size} />
        );
      })}
    </>
  );
}
