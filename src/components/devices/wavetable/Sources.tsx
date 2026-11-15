/**
 * ⛔⛔ **THE SOURCES** — TASK-674: the three oscillators, the sub and the noise, one opened at a
 * time (a segmented switch of the five), each laid out the same way: its switch, kind and table
 * at the head; its table drawn our way beside its main knobs; its pitch, warps, unison, phase and
 * output in groups under them; and its kind's own controls and files — a sample's region, loop
 * and slices; a multisample's library instrument; a granular cloud; a spectral resynthesis and
 * its picture.
 *
 * ⛔ The table's view is the table's own samples (`wavetable_table`), its lit frame the newest
 * voice's position, measured (`wavetable_live`). The wavetable editor opens from the head
 * (`TableEditor`).
 *
 * ⛔ TASK-674's second half: a Sample or Granular oscillator's waveform with its region, loop and
 * slices dragged over it and its slicing (`SampleWave`); a Spectral oscillator's drawn mask over
 * its measured spectrum (`MaskDraw`); and a warp slot set to *Curve Map* its curve drawn, the
 * engine's own transfer under the points (`ShapePad`).
 */

import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { CurvesView } from '../../../bindings/CurvesView';
import type { DeviceSampleSlot } from '../../../bindings/DeviceSampleSlot';
import type { PatchEdit } from '../../../bindings/PatchEdit';
import type { PatchView } from '../../../bindings/PatchView';
import type { SamplesAdded } from '../../../bindings/SamplesAdded';
import type { WavetableCatalogue } from '../../../bindings/WavetableCatalogue';
import { callBackendResult } from '../../../lib/backend';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { Group, LedWord } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';
import { picked } from '../samplers';
import { useDeviceSamples } from '../useDeviceSamples';
import { Cluster, Ctl } from './controls';
import { useFace, valueOf } from './face';
import {
  KINDS,
  NOISE_BLOCKS,
  NOISE_HEAD,
  SUB_BLOCKS,
  SUB_HEAD,
  VOICES,
  kindBlocks,
  osc,
  oscBlocks,
  type Block,
  type OscKind,
  type VoiceSource,
} from './layout';
import { useBlockLabel } from './labels';
import { useLive } from './live';
import { MaskDraw } from './MaskDraw';
import { SampleWave } from './SampleWave';
import { ShapePad } from './ShapePad';
import type { ShapePointView } from '../../../bindings/ShapePointView';
import { TableEditor } from './TableEditor';
import { useTable } from './reads';
import { WaveView } from './WaveView';

/** The warp the face draws a curve for (its place in the warps' list is its name). */
const CURVE_MAP = 'Curve Map';
/** ⚠ One empty drawing, so a slot with none is not a new list each render. */
const UNDRAWN: readonly ShapePointView[] = [];
/** ⛔ What a Curve Map's drawing starts from: the fixed S-curve's own points (input along). */
export const S_CURVE: readonly ShapePointView[] = [-1, -0.5, 0, 0.5, 1].map((y, at) => ({
  t: at / 4,
  y: 0.5 * y * (3 - y * y),
  curve: 0,
  step: false,
}));

/** ⛔ A warp slot's Curve Map, drawn — shown while the slot's warp is Curve Map. */
function CurveMapPad({
  n,
  slot,
  curves,
  patch,
  edit,
}: {
  readonly n: number;
  readonly slot: number;
  readonly curves: CurvesView | null;
  readonly patch: PatchView | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  const { byId } = useFace();
  const warp = byId.get(osc(n, `warp${String(slot + 1)}`))?.param;
  if (warp?.choices[Math.round(warp.value)] !== CURVE_MAP) return null;
  const at = (n - 1) * 2 + slot;
  return (
    <Group
      label={t('wavetable.curveMap.label', { n: slot + 1 })}
      testId={`wt-osc${String(n)}-curve${String(slot + 1)}-group`}
    >
      <ShapePad
        points={patch?.warpCurves[at] ?? UNDRAWN}
        base={S_CURVE}
        line={curves?.warpCurves[at]}
        label={t('wavetable.curveMap.pad', { n: slot + 1 })}
        clearLabel={t('wavetable.curveMap.clear', { n: slot + 1 })}
        testId={`wt-osc${String(n)}-curve${String(slot + 1)}`}
        onDraw={(points) => void edit({ op: 'drawWarpCurve', oscillator: n - 1, slot, points })}
      />
    </Group>
  );
}

/** ⛔ Groups of controls, each under its name. */
export function Blocks({
  blocks,
  testId,
}: {
  readonly blocks: readonly Block[];
  readonly testId: string;
}) {
  const label = useBlockLabel();
  return (
    <div className="wavelyne-wt-blocks" data-testid={testId}>
      {blocks.map((block) => (
        <Cluster
          key={block.key}
          label={label(block.key)}
          ids={block.ids}
          main={block.main === true}
          testId={`${testId}-${block.key}`}
        />
      ))}
    </div>
  );
}

/** ⛔ A file slot's row: the file on it (or none), *Choose…* and *Take off*. */
export function SlotFile({
  slotId,
  label,
  slots,
  answered,
}: {
  readonly slotId: string;
  readonly label: string;
  readonly slots: readonly DeviceSampleSlot[];
  readonly answered: ReturnType<typeof useDeviceSamples>['answered'];
}) {
  const { t } = useTranslation();
  const { track, device } = useFace();
  const slot = slots.find((each) => each.id === slotId);
  if (slot === undefined) return null;
  return (
    <div
      className="wavelyne-wt-file"
      role="group"
      aria-label={label}
      data-testid={`wt-file-${slotId}`}
    >
      <span className="wavelyne-kit-eng" aria-hidden="true">
        {label}
      </span>
      {slot.file === null ? (
        <LedWord state="off">{t('wavetable.files.none')}</LedWord>
      ) : (
        <LedWord state="on">{slot.file}</LedWord>
      )}
      <IconButton
        glyph="importAudio"
        size="sm"
        label={t('wavetable.files.choose', { slot: label })}
        testId={`wt-file-${slotId}-choose`}
        onClick={() =>
          void answered(() =>
            picked(
              callBackendResult<SamplesAdded>('device_samples_pick', {
                track,
                device,
                slot: slot.slot,
              }),
            ),
          )
        }
      />
      <IconButton
        glyph="cancel"
        size="sm"
        label={t('wavetable.files.takeOff', { slot: label })}
        testId={`wt-file-${slotId}-off`}
        disabled={slot.file === null}
        onClick={() =>
          void answered(() =>
            callBackendResult<DeviceSampleSlot[]>('device_sample_clear', {
              track,
              device,
              slot: slot.slot,
            }),
          )
        }
      />
    </div>
  );
}

/** ⛔ A sample's root and its edits (Sample and Granular kinds). */
function SampleEdits({
  oscillator,
  patch,
  edit,
}: {
  readonly oscillator: number;
  readonly patch: PatchView | null;
  readonly edit: (edit: PatchEdit) => void;
}) {
  const { t } = useTranslation();
  const held = patch?.samples[oscillator];
  if (held === undefined) return null;
  const edits = held.edits;
  const set = (changes: Partial<typeof edits>) =>
    edit({ op: 'sampleEdits', oscillator, edits: { ...edits, ...changes } });
  return (
    <Group label={t('wavetable.sample.edits')} testId={`wt-osc${String(oscillator + 1)}-edits`}>
      <div className="wavelyne-wt-controls">
        <NumberField
          label={t('wavetable.sample.root')}
          value={held.root === 0 ? null : held.root}
          min={0}
          max={127}
          step={0.01}
          mixed={t('wavetable.sample.rootUnset')}
          width="7em"
          testId={`wt-osc${String(oscillator + 1)}-root`}
          onCommit={(root) => edit({ op: 'sampleRoot', oscillator, root })}
        />
        <NumberField
          label={t('wavetable.sample.fadeIn')}
          value={edits.fadeIn}
          min={0}
          max={10}
          step={0.01}
          unit="s"
          width="7em"
          onCommit={(fadeIn) => set({ fadeIn })}
        />
        <NumberField
          label={t('wavetable.sample.fadeOut')}
          value={edits.fadeOut}
          min={0}
          max={10}
          step={0.01}
          unit="s"
          width="7em"
          onCommit={(fadeOut) => set({ fadeOut })}
        />
        <Segmented
          label={t('wavetable.sample.normalise')}
          showLabel
          value={edits.normalise ? 'on' : 'off'}
          options={[
            { value: 'off', label: t('wavetable.sample.asItCame') },
            { value: 'on', label: t('wavetable.sample.fullScale') },
          ]}
          onChange={(value) => set({ normalise: value === 'on' })}
        />
        <Segmented
          label={t('wavetable.sample.direction')}
          showLabel
          value={edits.reverse ? 'back' : 'forward'}
          options={[
            { value: 'forward', label: t('wavetable.sample.forward') },
            { value: 'back', label: t('wavetable.sample.backward') },
          ]}
          onChange={(value) => set({ reverse: value === 'back' })}
        />
      </div>
    </Group>
  );
}

/** ⛔ A Multisample oscillator's library instrument and how it is rendered into zones. */
function Instrument({
  oscillator,
  patch,
  catalogue,
  edit,
}: {
  readonly oscillator: number;
  readonly patch: PatchView | null;
  readonly catalogue: WavetableCatalogue | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  const held = patch?.samples[oscillator];
  const [family, setFamily] = useState('');
  const [chosen, setChosen] = useState('');
  const [preparing, setPreparing] = useState(false);
  const instruments = useMemo(() => catalogue?.instruments ?? [], [catalogue]);
  const families = useMemo(
    () => [...new Set(instruments.map((each) => each.family))].sort(),
    [instruments],
  );
  const current = instruments.find((each) => each.id === held?.instrument);
  const shownFamily = family !== '' ? family : (current?.family ?? '');
  const inFamily = instruments.filter((each) => each.family === shownFamily);
  if (held === undefined) return null;
  const layout = held.layout;
  const send = async (instrument: string, next = layout) => {
    setPreparing(true);
    try {
      await edit({ op: 'instrument', oscillator, instrument, layout: next });
    } finally {
      setPreparing(false);
    }
  };
  const n = oscillator + 1;
  return (
    <Group label={t('wavetable.multisample.label')} testId={`wt-osc${String(n)}-instrument`}>
      <div className="wavelyne-wt-controls">
        <Dropdown
          label={t('wavetable.multisample.family')}
          testId={`wt-osc${String(n)}-family`}
          value={shownFamily}
          options={[
            { value: '', label: t('wavetable.multisample.chooseFamily'), disabled: true },
            ...families.map((name) => ({ value: name, label: name })),
          ]}
          onChange={setFamily}
        />
        <Dropdown
          label={t('wavetable.multisample.instrument')}
          testId={`wt-osc${String(n)}-instrument-pick`}
          value={chosen !== '' ? chosen : (held.instrument ?? '')}
          options={[
            { value: '', label: t('wavetable.multisample.chooseInstrument'), disabled: true },
            ...inFamily.map((each) => ({ value: each.id, label: each.name })),
          ]}
          onChange={setChosen}
        />
        {(
          [
            ['step', 1, 12, t('wavetable.multisample.step')],
            ['low', 0, 127, t('wavetable.multisample.low')],
            ['high', 0, 127, t('wavetable.multisample.high')],
            ['layers', 1, 4, t('wavetable.multisample.layers')],
            ['takes', 1, 4, t('wavetable.multisample.takes')],
          ] as const
        ).map(([field, min, max, name]) => (
          <NumberField
            key={field}
            label={name}
            value={layout[field]}
            min={min}
            max={max}
            width="6em"
            testId={`wt-osc${String(n)}-layout-${field}`}
            onCommit={(value) => {
              if (held.instrument !== '') void send(held.instrument, { ...layout, [field]: value });
            }}
          />
        ))}
        <NumberField
          label={t('wavetable.multisample.hold')}
          value={layout.hold}
          min={0.25}
          max={8}
          step={0.25}
          unit="s"
          width="6em"
          testId={`wt-osc${String(n)}-layout-hold`}
          onCommit={(hold) => {
            if (held.instrument !== '') void send(held.instrument, { ...layout, hold });
          }}
        />
      </div>
      <div className="wavelyne-wt-key">
        <IconButton
          glyph="confirm"
          label={t('wavetable.multisample.render')}
          testId={`wt-osc${String(n)}-render`}
          disabled={preparing || (chosen === '' && held.instrument === '')}
          disabledReason={
            preparing
              ? t('wavetable.multisample.preparing')
              : t('wavetable.multisample.chooseFirst')
          }
          onClick={() => void send(chosen !== '' ? chosen : held.instrument)}
        />
        {held.instrument !== '' && (
          <>
            <LedWord state="on" testId={`wt-osc${String(n)}-playing-instrument`}>
              {held.instrumentName}
            </LedWord>
            <IconButton
              glyph="cancel"
              size="sm"
              label={t('wavetable.multisample.takeOff')}
              testId={`wt-osc${String(n)}-instrument-off`}
              onClick={() => void send('')}
            />
          </>
        )}
      </div>
      {preparing && (
        <p className="wavelyne-wt-note" role="status">
          {t('wavetable.multisample.preparingNote')}
        </p>
      )}
    </Group>
  );
}

/** ⛔ A Spectral oscillator's picture: the patch's image, chosen or taken off. */
function SpectralPicture({
  patch,
  ask,
  edit,
}: {
  readonly patch: PatchView | null;
  readonly ask: (command: string) => Promise<void>;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  const columns = patch?.imageColumns ?? 0;
  return (
    <Group label={t('wavetable.spectral.picture')} testId="wt-spectral-picture">
      <div className="wavelyne-wt-key">
        {columns > 0 ? (
          <LedWord state="on">{t('wavetable.spectral.pictureHeld', { columns })}</LedWord>
        ) : (
          <LedWord state="off">{t('wavetable.spectral.noPicture')}</LedWord>
        )}
        <IconButton
          glyph="picker"
          size="sm"
          label={t('wavetable.spectral.choosePicture')}
          testId="wt-spectral-picture-choose"
          onClick={() => void ask('wavetable_image_pick')}
        />
        <IconButton
          glyph="cancel"
          size="sm"
          label={t('wavetable.spectral.takePictureOff')}
          testId="wt-spectral-picture-off"
          disabled={columns === 0}
          onClick={() => void edit({ op: 'clearImage' })}
        />
      </div>
    </Group>
  );
}

/** ⛔ A Granular oscillator's X/Y point: the control its second axis drives. */
function XyTarget({
  oscillator,
  patch,
  edit,
}: {
  readonly oscillator: number;
  readonly patch: PatchView | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  const { byId, destinations } = useFace();
  const options = useMemo(() => {
    const out: { value: string; label: string }[] = [];
    for (const { param, index } of byId.values()) {
      if (destinations.has(index)) {
        out.push({
          value: String(index),
          label: t(`controlLabels.${param.labelKey}`, { defaultValue: param.name }),
        });
      }
    }
    return out;
  }, [byId, destinations, t]);
  const target = patch?.xyTargets[oscillator] ?? null;
  return (
    <Dropdown
      label={t('wavetable.granular.xyTarget')}
      testId={`wt-osc${String(oscillator + 1)}-xy`}
      value={target === null ? '' : String(target)}
      options={[{ value: '', label: t('wavetable.granular.noTarget') }, ...options]}
      onChange={(value) =>
        void edit({
          op: 'xyTarget',
          oscillator,
          ...(value === '' ? {} : { target: Number(value) }),
        })
      }
    />
  );
}

/** ⛔⛔ **One oscillator, opened.** */
function Oscillator({
  n,
  curves,
  patch,
  catalogue,
  edit,
  ask,
}: {
  readonly n: number;
  readonly curves: CurvesView | null;
  readonly patch: PatchView | null;
  readonly catalogue: WavetableCatalogue | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
  readonly ask: (command: string) => Promise<void>;
}) {
  const { t } = useTranslation();
  const face = useFace();
  const { track, device, byId, onParam } = face;
  const [mode, setMode] = useState<'3d' | '2d'>('3d');
  const [editing, setEditing] = useState(false);
  const { slots, refusal, answered } = useDeviceSamples(track, device);
  const oscillator = n - 1;
  const kind: OscKind = KINDS[Math.round(valueOf(byId, osc(n, 'kind')))] ?? 'wavetable';
  const tableSlot = slots.find((slot) => slot.id === `osc${String(n)}_table`);
  // ⚠ The table is read again when what it is drawn from moves: its selector or its file.
  const revision = `${String(valueOf(byId, osc(n, 'table')))}|${tableSlot?.file ?? ''}`;
  const view = useTable(track, device, oscillator, revision);
  const positionHeld = byId.get(osc(n, 'position'));
  const playing = useLive(device, (live) => live.positions[oscillator] ?? undefined);
  const tableFromFile = Math.round(valueOf(byId, osc(n, 'table'), 1)) === 0;

  return (
    <div className="wavelyne-wt-source" data-testid={`wt-osc${String(n)}`} data-kind={kind}>
      <div className="wavelyne-wt-source-head">
        <Ctl id={osc(n, 'on')} />
        <Ctl id={osc(n, 'kind')} />
        <Ctl id={osc(n, 'table')} />
        <Segmented
          label={t('wavetable.view.mode')}
          testId={`wt-osc${String(n)}-view-mode`}
          value={mode}
          options={[
            { value: '3d', label: t('wavetable.view.stack') },
            { value: '2d', label: t('wavetable.view.frame') },
          ]}
          onChange={setMode}
        />
        <IconButton
          glyph="pencil"
          label={t('wavetable.editor.open', { n })}
          testId={`wt-osc${String(n)}-edit`}
          onClick={() => setEditing(true)}
        />
      </div>
      <div className="wavelyne-wt-source-main">
        {/* ⚠ The table is drawn where it is what plays: a wavetable, or a spectral resynthesis of
            it. A sample's oscillator plays its file, not its table. */}
        {(kind === 'wavetable' || kind === 'spectral') && (
          <WaveView
            view={view}
            oscillator={oscillator}
            position={(positionHeld?.param.value ?? 0) / 100}
            playing={playing}
            mode={mode}
            onPosition={(position) => {
              if (positionHeld !== undefined) onParam(positionHeld.index, position * 100);
            }}
          />
        )}
        <Blocks blocks={oscBlocks(n).slice(0, 1)} testId={`wt-osc${String(n)}-main`} />
      </div>
      {tableFromFile && (
        <SlotFile
          slotId={`osc${String(n)}_table`}
          label={t('wavetable.files.table')}
          slots={slots}
          answered={answered}
        />
      )}
      {editing && <TableEditor oscillator={oscillator} onClose={() => setEditing(false)} />}
      <Blocks blocks={oscBlocks(n).slice(1)} testId={`wt-osc${String(n)}-detail`} />
      <CurveMapPad n={n} slot={0} curves={curves} patch={patch} edit={edit} />
      <CurveMapPad n={n} slot={1} curves={curves} patch={patch} edit={edit} />
      {kind !== 'wavetable' && (
        <section
          className="wavelyne-wt-kind"
          aria-label={t('wavetable.kinds.label')}
          data-testid={`wt-osc${String(n)}-kind-${kind}`}
        >
          {(kind === 'sample' || kind === 'granular') && (
            <>
              <SlotFile
                slotId={`osc${String(n)}_sample`}
                label={t('wavetable.files.sample')}
                slots={slots}
                answered={answered}
              />
              <SampleWave
                n={n}
                file={slots.find((slot) => slot.id === `osc${String(n)}_sample`)?.file ?? null}
                patch={patch}
                edit={edit}
              />
              <SampleEdits oscillator={oscillator} patch={patch} edit={(e) => void edit(e)} />
            </>
          )}
          {kind === 'multisample' && (
            <Instrument oscillator={oscillator} patch={patch} catalogue={catalogue} edit={edit} />
          )}
          {kind === 'granular' && <XyTarget oscillator={oscillator} patch={patch} edit={edit} />}
          {kind === 'spectral' && (
            <>
              <SlotFile
                slotId={`osc${String(n)}_spectral`}
                label={t('wavetable.files.spectral')}
                slots={slots}
                answered={answered}
              />
              <SpectralPicture patch={patch} ask={ask} edit={edit} />
              <MaskDraw
                n={n}
                revision={[
                  valueOf(byId, osc(n, 'spectral_source')),
                  valueOf(byId, osc(n, 'spectral_cutoff')),
                  valueOf(byId, osc(n, 'position')),
                  valueOf(byId, osc(n, 'table')),
                  slots.find((slot) => slot.id === `osc${String(n)}_spectral`)?.file ?? '',
                  tableSlot?.file ?? '',
                ].join('|')}
                patch={patch}
                edit={edit}
              />
            </>
          )}
          <Blocks blocks={kindBlocks(n, kind)} testId={`wt-osc${String(n)}-${kind}`} />
        </section>
      )}
      {refusal !== undefined && (
        <p className="wavelyne-field-warning" role="alert">
          {refusal}
        </p>
      )}
    </div>
  );
}

/** ⛔⛔ **The sources section.** */
export function SourcesSection({
  curves,
  patch,
  catalogue,
  edit,
  ask,
}: {
  readonly curves: CurvesView | null;
  readonly patch: PatchView | null;
  readonly catalogue: WavetableCatalogue | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
  readonly ask: (command: string) => Promise<void>;
}) {
  const { t } = useTranslation();
  const { byId } = useFace();
  const [open, setOpen] = useState<VoiceSource>('osc1');
  const name = (id: string, fallback: string) => {
    const held = byId.get(id);
    return held === undefined
      ? fallback
      : t(`controlLabels.${held.param.labelKey}`, { defaultValue: held.param.name });
  };
  const options = VOICES.map((source) => ({
    value: source,
    label:
      source === 'sub'
        ? name('sub_on', 'Sub')
        : source === 'noise'
          ? t('wavetable.sources.noise')
          : name(`${source}_on`, source),
  }));
  return (
    <div className="wavelyne-wt-sources" data-testid="wt-sources">
      <Segmented
        label={t('wavetable.sources.which')}
        testId="wt-sources-which"
        value={open}
        options={options}
        onChange={setOpen}
      />
      {open === 'osc1' && (
        <Oscillator
          n={1}
          curves={curves}
          patch={patch}
          catalogue={catalogue}
          edit={edit}
          ask={ask}
        />
      )}
      {open === 'osc2' && (
        <Oscillator
          n={2}
          curves={curves}
          patch={patch}
          catalogue={catalogue}
          edit={edit}
          ask={ask}
        />
      )}
      {open === 'osc3' && (
        <Oscillator
          n={3}
          curves={curves}
          patch={patch}
          catalogue={catalogue}
          edit={edit}
          ask={ask}
        />
      )}
      {open === 'sub' && (
        <div className="wavelyne-wt-source" data-testid="wt-sub">
          <div className="wavelyne-wt-source-head">
            {SUB_HEAD.map((id) => (
              <Ctl key={id} id={id} />
            ))}
          </div>
          <Blocks blocks={SUB_BLOCKS} testId="wt-sub-blocks" />
        </div>
      )}
      {open === 'noise' && (
        <div className="wavelyne-wt-source" data-testid="wt-noise">
          <div className="wavelyne-wt-source-head">
            {NOISE_HEAD.map((id) => (
              <Ctl key={id} id={id} />
            ))}
          </div>
          <Blocks blocks={NOISE_BLOCKS} testId="wt-noise-blocks" />
        </div>
      )}
    </div>
  );
}
