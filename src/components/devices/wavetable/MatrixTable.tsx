/**
 * ⛔⛔ **THE MATRIX, AS A TABLE** — TASK-674 (TASK-669's matrix: 64 slots, each a source, a
 * destination, a depth, a curve, an aux source and how it is shaped).
 *
 * One row a routing, in the order the synth runs them: its source and destination (dropdowns,
 * the destinations every control the matrix can move, by its name in the producer's language),
 * its depth and curve (the fleet knob), its aux source, and its switches (two-way, bypass, kept
 * across presets) — its finer shaping (one-way, rectify, steps, rise, fall, the aux's curve and
 * turn) behind its own disclosure. A new routing comes from the row at the foot (or a source
 * pressed in the dock, which opens it chosen).
 *
 * ⛔ Every change is one edit of the patch (`wavetable_edit`, `SetSlot`), one undo step; a knob's
 * drag is sent at most every [[SEND_MS]] and once more where it stops.
 */

import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { MatrixSlotView } from '../../../bindings/MatrixSlotView';
import type { PatchEdit } from '../../../bindings/PatchEdit';
import type { SourceEntry } from '../../../bindings/SourceEntry';
import { Knob } from '../../controls/Knob';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton, IconToggle } from '../../kit/IconButton';
import { useFace } from './controls';
import { useThrottled } from './throttle';

/** The most slots. */
export const MAX_SLOTS = 64;

/** A percentage, as a knob reads it. */
const percent = (value: number) => `${String(Math.round(value * 100))} %`;

/** ⛔ One routing's row. */
function SlotRow({
  slot,
  index,
  sourceOptions,
  destinationOptions,
  onEdit,
}: {
  readonly slot: MatrixSlotView;
  readonly index: number;
  readonly sourceOptions: readonly { readonly value: string; readonly label: string }[];
  readonly destinationOptions: readonly { readonly value: string; readonly label: string }[];
  readonly onEdit: (edit: PatchEdit) => void;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState(slot);
  useEffect(() => setDraft(slot), [slot]);
  const set = (changes: Partial<MatrixSlotView>) => {
    const next = { ...draft, ...changes };
    setDraft(next);
    onEdit({ op: 'setSlot', index, slot: next });
  };
  const sendAmount = useThrottled((amount) =>
    onEdit({ op: 'setSlot', index, slot: { ...draft, amount } }),
  );
  const sendCurve = useThrottled((curve) =>
    onEdit({ op: 'setSlot', index, slot: { ...draft, curve } }),
  );
  const n = index + 1;
  return (
    <tr
      className="wavelyne-wt-slot"
      data-testid={`wt-slot-${String(n)}`}
      data-bypass={draft.bypass ? 'true' : undefined}
    >
      <th scope="row" className="wavelyne-wt-slot-number">
        {n}
      </th>
      <td>
        <Dropdown
          label={t('wavetable.matrix.sourceOf', { n })}
          testId={`wt-slot-${String(n)}-source`}
          value={String(draft.source)}
          options={sourceOptions}
          onChange={(value) => set({ source: Number(value) })}
        />
      </td>
      <td>
        <Dropdown
          label={t('wavetable.matrix.destinationOf', { n })}
          testId={`wt-slot-${String(n)}-destination`}
          value={String(draft.destination)}
          options={destinationOptions}
          onChange={(value) => set({ destination: Number(value) })}
        />
      </td>
      <td>
        <Knob
          label={t('wavetable.matrix.amountOf', { n })}
          value={draft.amount}
          min={-1}
          max={1}
          defaultValue={0}
          detent={0}
          step={0.01}
          size={36}
          format={percent}
          testId={`wt-slot-${String(n)}-amount`}
          onChange={(amount) => {
            setDraft((held) => ({ ...held, amount }));
            sendAmount(amount);
          }}
        />
      </td>
      <td>
        <Knob
          label={t('wavetable.matrix.curveOf', { n })}
          value={draft.curve}
          min={-1}
          max={1}
          defaultValue={0}
          detent={0}
          step={0.01}
          size={36}
          format={percent}
          testId={`wt-slot-${String(n)}-curve`}
          onChange={(curve) => {
            setDraft((held) => ({ ...held, curve }));
            sendCurve(curve);
          }}
        />
      </td>
      <td>
        <Dropdown
          label={t('wavetable.matrix.auxOf', { n })}
          testId={`wt-slot-${String(n)}-aux`}
          value={String(draft.aux)}
          options={[{ value: '0', label: t('wavetable.matrix.noAux') }, ...sourceOptions]}
          onChange={(value) => set({ aux: Number(value) })}
        />
      </td>
      <td className="wavelyne-wt-slot-switches">
        <IconToggle
          glyph="mirror"
          size="sm"
          label={t('wavetable.matrix.bipolar')}
          testId={`wt-slot-${String(n)}-bipolar`}
          on={draft.bipolar}
          onChange={(bipolar) => set({ bipolar })}
        />
        <IconToggle
          glyph="silence"
          size="sm"
          label={t('wavetable.matrix.bypass')}
          testId={`wt-slot-${String(n)}-bypass`}
          on={draft.bypass}
          onChange={(bypass) => set({ bypass })}
        />
        <IconToggle
          glyph="link"
          size="sm"
          label={t('wavetable.matrix.locked')}
          testId={`wt-slot-${String(n)}-locked`}
          on={draft.locked}
          onChange={(locked) => set({ locked })}
        />
        <IconToggle
          glyph="expand"
          size="sm"
          label={t('wavetable.matrix.shaping')}
          testId={`wt-slot-${String(n)}-more`}
          on={open}
          onChange={setOpen}
        />
        <IconButton
          glyph="trash"
          size="sm"
          label={t('wavetable.matrix.remove', { n })}
          testId={`wt-slot-${String(n)}-remove`}
          onClick={() => onEdit({ op: 'removeSlot', index })}
        />
        {open && (
          <div className="wavelyne-wt-slot-more" data-testid={`wt-slot-${String(n)}-shaping`}>
            <IconToggle
              glyph="fold"
              size="sm"
              label={t('wavetable.matrix.unipolar')}
              on={draft.unipolar}
              onChange={(unipolar) => set({ unipolar })}
            />
            <IconToggle
              glyph="invert"
              size="sm"
              label={t('wavetable.matrix.rectify')}
              on={draft.rectify}
              onChange={(rectify) => set({ rectify })}
            />
            <IconToggle
              glyph="invert"
              size="sm"
              label={t('wavetable.matrix.auxInvert')}
              on={draft.auxInvert}
              onChange={(auxInvert) => set({ auxInvert })}
            />
            <Knob
              label={t('wavetable.matrix.quantize')}
              value={draft.quantize}
              min={0}
              max={32}
              defaultValue={0}
              step={1}
              size={32}
              format={(v) =>
                Math.round(v) === 0 ? t('wavetable.matrix.noSteps') : String(Math.round(v))
              }
              onChange={(v) => set({ quantize: Math.round(v) })}
            />
            <Knob
              label={t('wavetable.matrix.rise')}
              value={draft.rise}
              min={0}
              max={10}
              defaultValue={0}
              step={0.01}
              size={32}
              format={(v) => `${v.toFixed(2)} s`}
              onChange={(rise) => set({ rise })}
            />
            <Knob
              label={t('wavetable.matrix.fall')}
              value={draft.fall}
              min={0}
              max={10}
              defaultValue={0}
              step={0.01}
              size={32}
              format={(v) => `${v.toFixed(2)} s`}
              onChange={(fall) => set({ fall })}
            />
            <Knob
              label={t('wavetable.matrix.auxCurve')}
              value={draft.auxCurve}
              min={-1}
              max={1}
              defaultValue={0}
              detent={0}
              step={0.01}
              size={32}
              format={percent}
              onChange={(auxCurve) => set({ auxCurve })}
            />
          </div>
        )}
      </td>
    </tr>
  );
}

/** ⛔⛔ **The matrix.** */
export function MatrixTable({
  matrix,
  sources,
  pending,
  onEdit,
  onPendingDone,
}: {
  readonly matrix: readonly MatrixSlotView[];
  readonly sources: readonly SourceEntry[];
  /** ⛔ A source pressed in the dock: the new routing's source, chosen already. */
  readonly pending: number | null;
  readonly onEdit: (edit: PatchEdit) => void;
  readonly onPendingDone: () => void;
}) {
  const { t } = useTranslation();
  const { byId, destinations } = useFace();
  const [source, setSource] = useState(pending === null ? '' : String(pending));
  const [destination, setDestination] = useState('');
  useEffect(() => {
    if (pending !== null) setSource(String(pending));
  }, [pending]);
  const sourceOptions = useMemo(
    () => sources.map((entry) => ({ value: String(entry.id), label: entry.name })),
    [sources],
  );
  const destinationOptions = useMemo(() => {
    const names = new Map<number, string>();
    for (const { param, index } of byId.values()) {
      if (destinations.has(index)) {
        names.set(index, t(`controlLabels.${param.labelKey}`, { defaultValue: param.name }));
      }
    }
    return [...names.entries()]
      .sort((a, b) => a[0] - b[0])
      .map(([index, label]) => ({ value: String(index), label }));
  }, [byId, destinations, t]);
  const full = matrix.length >= MAX_SLOTS;
  return (
    <div className="wavelyne-wt-matrix" data-testid="wt-matrix">
      <table className="wavelyne-wt-matrix-table">
        <caption className="wavelyne-visually-hidden">{t('wavetable.matrix.label')}</caption>
        <thead>
          <tr>
            <th scope="col">#</th>
            <th scope="col">{t('wavetable.matrix.source')}</th>
            <th scope="col">{t('wavetable.matrix.destination')}</th>
            <th scope="col">{t('wavetable.matrix.amount')}</th>
            <th scope="col">{t('wavetable.matrix.curve')}</th>
            <th scope="col">{t('wavetable.matrix.aux')}</th>
            <th scope="col">{t('wavetable.matrix.switches')}</th>
          </tr>
        </thead>
        <tbody>
          {matrix.map((slot, index) => (
            <SlotRow
              // ⚠ By place: a slot taken out moves the ones after it up, and their rows with them.
              key={index}
              slot={slot}
              index={index}
              sourceOptions={sourceOptions}
              destinationOptions={destinationOptions}
              onEdit={onEdit}
            />
          ))}
        </tbody>
      </table>
      {matrix.length === 0 && (
        <p className="wavelyne-wt-note" data-testid="wt-matrix-empty">
          {t('wavetable.matrix.empty')}
        </p>
      )}
      <div className="wavelyne-wt-matrix-add" role="group" aria-label={t('wavetable.matrix.add')}>
        <Dropdown
          label={t('wavetable.matrix.newSource')}
          testId="wt-matrix-new-source"
          value={source}
          options={[
            { value: '', label: t('wavetable.matrix.chooseSource'), disabled: true },
            ...sourceOptions,
          ]}
          onChange={setSource}
        />
        <Dropdown
          label={t('wavetable.matrix.newDestination')}
          testId="wt-matrix-new-destination"
          value={destination}
          options={[
            { value: '', label: t('wavetable.matrix.chooseDestination'), disabled: true },
            ...destinationOptions,
          ]}
          onChange={setDestination}
        />
        <IconButton
          glyph="add"
          label={t('wavetable.matrix.add')}
          testId="wt-matrix-add"
          disabled={source === '' || destination === '' || full}
          disabledReason={full ? t('wavetable.matrix.full') : t('wavetable.matrix.chooseBoth')}
          onClick={() => {
            onEdit({
              op: 'assign',
              source: Number(source),
              destination: Number(destination),
              amount: 0.5,
            });
            setDestination('');
            onPendingDone();
          }}
        />
      </div>
    </div>
  );
}
