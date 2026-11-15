/**
 * ⛔⛔ **WAVELYNE GRAIN LAYERS' FACE** — TASK-465 and TASK-466 (Freally Stratum's plan, FR-016,
 * FR-017, FR-019, FR-021): the cross-section and every control, its layers' files and its
 * factory presets.
 *
 * - **The cross-section** on top ([[CrossSection]]): the column the solver plays, the drill
 *   dragged or moved by the keys.
 * - **Its factory presets**, one undo step each (`grain_layers_preset`).
 * - **The layers**: one chosen at a time — its file *chosen in the system's dialog*, or *the
 *   explorer's previewed file put on it*, taken off, *found again* when it moved, or *kept inside
 *   the project* — its twelve controls under it; the **1 GiB budget** in a display strip.
 * - **The column, its geology, the grains, the playing and the expression**, then **the
 *   modulation** — four LFOs, two envelopes and the sixteen-slot matrix — behind tabs.
 *
 * ⛔ THE LAYOUT PASS's look (`design-system/freally-wavelyne/MASTER.md`): one of many is a
 * dropdown, two to five a segmented switch, on and off an icon toggle, an action an icon button;
 * the knobs stay the rack's own. Every control named, every one reachable by the keyboard. ⚠ The
 * rack's generic grid is not drawn under it (`OWN_CONTROLS`): this face draws all 199.
 */

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { GrainLayer } from '../../../bindings/GrainLayer';
import type { GrainLayersView } from '../../../bindings/GrainLayersView';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { ParamChanged } from '../../../bindings/ParamChanged';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { usePreview } from '../../../state/preview';
import { landParamChanged } from '../../../state/plugins';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton, IconToggle } from '../../kit/IconButton';
import { Display, Group, LedWord } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';
import { Tabs } from '../../kit/Tabs';
import { choiceOptions } from '../choices';
import { ParamKnob } from '../ParamKnob';
import { whenOpenPanelFollows } from '../openPanel';
import { bytesText } from './bytes';
import { CrossSection } from './CrossSection';
import { LAYERS, section } from './section';

import './grainlayers.css';

/** The twelve controls of a layer, by the suffix of their ids. */
const LAYER_FIELDS = [
  'level',
  'pan',
  'thickness',
  'start',
  'end',
  'size',
  'density',
  'jitter',
  'spray',
  'pitch',
  'reverse',
  'hardness',
] as const;

/** ⛔ The whole device's controls, by group, in the order the face draws them. */
const GROUPS = {
  column: ['drill', 'kernel', 'kernel_width', 'normalise', 'weight_to'],
  geology: [
    'erosion',
    'erosion_time',
    'erosion_bars',
    'erosion_clock',
    'uplift',
    'uplift_rate',
    'fold',
    'fold_count',
    'fault',
    'throw',
    'sharpness',
    'crossfade',
    'crack',
  ],
  grains: ['scan_speed', 'window', 'quality', 'grain_cap'],
  playing: [
    'voices',
    'voice_steal',
    'root_key',
    'attack',
    'decay',
    'sustain',
    'release',
    'seed',
    'level',
  ],
  expression: ['velocity_to_drill', 'slide_to_drill', 'pressure_to', 'pressure_depth'],
} as const;

/** ⚠ A choice of this many or fewer, each short, is a segmented switch; more is a dropdown. */
const SEGMENTS = 5;
const SHORT = 9;

interface Props {
  readonly track: string;
  readonly device: string;
  /** Every control, as the panel holds it. */
  readonly params: readonly PanelParam[];
  /** Turns one of the device's controls, as the panel's knobs do. */
  readonly onParam: (index: number, value: number) => void;
}

/** One control drawn as what it is. */
function Control({
  param,
  index,
  onParam,
}: {
  readonly param: PanelParam;
  readonly index: number;
  readonly onParam: (index: number, value: number) => void;
}) {
  const { t } = useTranslation();
  const label = t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
  const testId = `grain-param-${param.id}`;
  if (param.choices.length === 2 && param.choices[0] === 'Off') {
    return (
      <IconToggle
        glyph="blade"
        label={label}
        testId={testId}
        on={param.value >= 1}
        onChange={(on) => onParam(index, on ? 1 : 0)}
      />
    );
  }
  if (param.choices.length > 0) {
    // ⛔ Each choice in the producer's language (`choices.ts`), its INDEX still the value.
    const options = choiceOptions(t, param);
    const value = String(Math.round(param.value));
    if (
      param.choices.length <= SEGMENTS &&
      param.choices.every((choice) => choice.length <= SHORT)
    ) {
      return (
        <Segmented
          label={label}
          showLabel
          tip={label}
          testId={testId}
          value={value}
          options={options}
          onChange={(next) => onParam(index, Number(next))}
        />
      );
    }
    return (
      <Dropdown
        label={label}
        testId={testId}
        value={value}
        options={options}
        onChange={(next) => onParam(index, Number(next))}
      />
    );
  }
  return (
    <ParamKnob
      param={param}
      label={label}
      onChange={(value) => onParam(index, value)}
      testId={testId}
    />
  );
}

/** The status of a layer, as its LED word. */
function LayerState({ layer }: { readonly layer: GrainLayer }) {
  const { t } = useTranslation();
  if (layer.missing) return <LedWord state="warn">{t('grainLayers.missing')}</LedWord>;
  if (layer.file !== null) {
    return (
      <LedWord state="on">
        {layer.embedded ? t('grainLayers.embedded') : t('grainLayers.linked')}
      </LedWord>
    );
  }
  return (
    <LedWord state="off">
      {layer.factory ? t('grainLayers.preset') : t('grainLayers.empty')}
    </LedWord>
  );
}

export function GrainLayersFace({ track, device, params, onParam }: Props) {
  const { t } = useTranslation();
  const [view, setView] = useState<GrainLayersView | null>(null);
  const [chosen, setChosen] = useState(0);
  const [tab, setTab] = useState<'lfos' | 'envelopes' | 'matrix'>('lfos');
  const [lfo, setLfo] = useState('0');
  const [envelope, setEnvelope] = useState('0');
  const [said, setSaid] = useState<string | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  const previewed = usePreview((state) =>
    state.loaded?.kind === 'file' ? state.loaded.path : undefined,
  );
  const ticket = useRef(0);

  const read = useCallback(async () => {
    ticket.current += 1;
    const asked = ticket.current;
    const answer = await callBackend<GrainLayersView>('grain_layers_view', { track, device });
    if (asked === ticket.current && answer !== undefined) setView(answer);
  }, [track, device]);
  useEffect(() => {
    void read();
    return whenOpenPanelFollows(read);
  }, [read]);

  /** ⛔ A gesture whose answer is the layers as they now stand — or why not, in words. */
  const answered = async (command: string, args: Record<string, unknown>) => {
    ticket.current += 1;
    const asked = ticket.current;
    const { value, error } = await callBackendResult<GrainLayersView>(command, args);
    setRefusal(error ?? null);
    if (asked === ticket.current && value !== undefined) setView(value);
  };

  const byId = useMemo(
    () => new Map(params.map((param, index) => [param.id, { param, index }])),
    [params],
  );
  const value = useCallback((id: string) => byId.get(id)?.param.value ?? 0, [byId]);
  // ⛔ C6 (488.2): a layer is in the column where the device has audio for it — the bridge's
  // `sounds` (its own file's, else the preset's under it), never a named file that is gone.
  const present = useMemo(() => (view?.layers ?? []).map((layer) => layer.sounds), [view]);
  const column = useMemo(() => section(value, present, 0, 0), [value, present]);
  const look = useMemo(
    () => ({
      fold: value('fold') / 100,
      foldCount: value('fold_count'),
      fault: value('fault') / 100,
      throw: value('throw') / 100,
      width: value('kernel_width') / 100,
    }),
    [value],
  );

  const control = (id: string) => {
    const found = byId.get(id);
    return found === undefined ? null : (
      <Control key={id} param={found.param} index={found.index} onParam={onParam} />
    );
  };

  const putPreset = async (id: string) => {
    const changed = await callBackend<ParamChanged>('grain_layers_preset', {
      track,
      device,
      preset: id,
    });
    if (changed === undefined) return;
    landParamChanged(device, changed);
    const name = view?.presets.find((preset) => preset.id === id)?.name ?? id;
    setSaid(t('grainLayers.presetLoaded', { name }));
    void read();
  };

  const layer = view?.layers[chosen];
  const slot = chosen;
  const presetName = view?.presets.find((preset) => preset.id === view.preset)?.name ?? '';
  const layerOptions = Array.from({ length: LAYERS }, (_, at) => {
    const held = view?.layers[at];
    return {
      value: String(at),
      label: t('grainLayers.layerN', { n: at + 1 }),
      detail:
        held?.file ??
        (held?.factory === true
          ? t('grainLayers.factoryLayer', { preset: presetName })
          : t('grainLayers.empty')),
    };
  });

  return (
    <div className="wavelyne-grain-face" data-testid={`grain-layers-face-${device}`}>
      <Group label={t('grainLayers.presets')}>
        <Dropdown
          label={t('grainLayers.preset')}
          testId="grain-layers-preset"
          value={view?.preset ?? ''}
          options={[
            { value: '', label: t('grainLayers.choosePreset'), disabled: true },
            ...(view?.presets ?? []).map((preset) => ({ value: preset.id, label: preset.name })),
          ]}
          onChange={(id) => {
            void putPreset(id);
          }}
        />
      </Group>
      <CrossSection
        section={column}
        look={look}
        device={device}
        drill={value('drill')}
        onDrill={(percent) => {
          const drill = byId.get('drill');
          if (drill !== undefined) onParam(drill.index, percent);
        }}
      />
      {view !== null ? (
        <Display
          label={t('grainLayers.budget')}
          testId="grain-layers-budget"
          readouts={[
            {
              label: t('grainLayers.used'),
              value: bytesText(view.used),
              testId: 'grain-layers-used',
            },
            {
              label: t('grainLayers.limit'),
              value: bytesText(view.limit),
              testId: 'grain-layers-limit',
            },
          ]}
        />
      ) : null}
      {view !== null && view.used > view.limit ? (
        <LedWord state="warn">{t('grainLayers.over')}</LedWord>
      ) : null}
      {said !== null ? (
        <p className="wavelyne-grain-note" role="status" data-testid="grain-layers-said">
          {said}
        </p>
      ) : null}
      {refusal !== null ? (
        <p className="wavelyne-field-warning" role="alert" data-testid="grain-layers-refusal">
          {refusal}
        </p>
      ) : null}
      <Group label={t('grainLayers.layers')} testId="grain-layers-layers">
        <Dropdown
          label={t('grainLayers.which')}
          testId="grain-layers-which"
          value={String(chosen)}
          options={layerOptions}
          onChange={(next) => setChosen(Number(next))}
        />
        <div className="wavelyne-grain-layer-actions">
          <IconButton
            glyph="importAudio"
            label={t('grainLayers.chooseFile')}
            testId="grain-layers-choose"
            onClick={() => void answered('grain_layers_pick', { track, device, slot })}
          />
          <IconButton
            glyph="place"
            label={t('grainLayers.takePreviewed')}
            testId="grain-layers-take"
            disabled={previewed === undefined}
            disabledReason={t('grainLayers.noPreviewed')}
            onClick={() => {
              if (previewed !== undefined)
                void answered('grain_layers_take', { track, device, slot, path: previewed });
            }}
          />
          <IconButton
            glyph="cancel"
            label={t('grainLayers.takeOff')}
            testId="grain-layers-off"
            disabled={layer?.file === null || layer === undefined}
            onClick={() => {
              void callBackendResult('device_sample_clear', { track, device, slot }).then(
                ({ error }) => {
                  setRefusal(error ?? null);
                  void read();
                },
              );
            }}
          />
          <IconToggle
            glyph="embed"
            label={t('grainLayers.embed')}
            testId="grain-layers-embed"
            disabled={layer?.file === null || layer === undefined}
            on={layer?.embedded === true}
            onChange={(embed) =>
              void answered('grain_layers_embed', { track, device, slot, embed })
            }
          />
          {layer?.missing === true ? (
            <IconButton
              glyph="refresh"
              label={t('grainLayers.find')}
              testId="grain-layers-find"
              onClick={() => {
                void callBackendResult<[boolean, GrainLayersView]>('grain_layers_find', {
                  track,
                  device,
                  slot,
                }).then(({ value: found, error }) => {
                  setRefusal(error ?? null);
                  if (!Array.isArray(found)) return;
                  setSaid(found[0] ? t('grainLayers.found') : t('grainLayers.notFound'));
                  setView(found[1]);
                });
              }}
            />
          ) : null}
          {layer !== undefined ? <LayerState layer={layer} /> : null}
        </div>
        <div className="wavelyne-grain-controls" data-testid="grain-layers-layer-controls">
          {LAYER_FIELDS.map((field) => control(`layer${chosen + 1}_${field}`))}
        </div>
      </Group>
      {(
        [
          [t('grainLayers.column'), GROUPS.column],
          [t('grainLayers.geology'), GROUPS.geology],
          [t('grainLayers.grains'), GROUPS.grains],
          [t('grainLayers.playing'), GROUPS.playing],
          [t('grainLayers.expression'), GROUPS.expression],
        ] as const
      ).map(([label, ids]) => (
        <Group key={ids[0]} label={label}>
          <div className="wavelyne-grain-controls">{ids.map(control)}</div>
        </Group>
      ))}
      <Group label={t('grainLayers.modulation')}>
        <Tabs
          label={t('grainLayers.modulation')}
          value={tab}
          onChange={(next) => setTab(next)}
          tabs={[
            { value: 'lfos', label: t('grainLayers.lfos'), panelId: `grain-mod-${device}` },
            {
              value: 'envelopes',
              label: t('grainLayers.envelopes'),
              panelId: `grain-mod-${device}`,
            },
            { value: 'matrix', label: t('grainLayers.matrix'), panelId: `grain-mod-${device}` },
          ]}
          testId="grain-layers-tabs"
        />
        <div
          id={`grain-mod-${device}`}
          role="tabpanel"
          className="wavelyne-grain-controls"
          data-testid="grain-layers-mod"
        >
          {tab === 'lfos' ? (
            <>
              <Segmented
                label={t('grainLayers.whichLfo')}
                showLabel
                testId="grain-layers-which-lfo"
                value={lfo}
                options={['1', '2', '3', '4'].map((n, at) => ({ value: String(at), label: n }))}
                onChange={setLfo}
              />
              {['shape', 'rate', 'sync'].map((field) => control(`lfo${Number(lfo) + 1}_${field}`))}
            </>
          ) : null}
          {tab === 'envelopes' ? (
            <>
              <Segmented
                label={t('grainLayers.whichEnvelope')}
                showLabel
                testId="grain-layers-which-envelope"
                value={envelope}
                options={['1', '2'].map((n, at) => ({ value: String(at), label: n }))}
                onChange={setEnvelope}
              />
              {['attack', 'decay', 'sustain', 'release'].map((field) =>
                control(`env${Number(envelope) + 1}_${field}`),
              )}
            </>
          ) : null}
          {tab === 'matrix' ? (
            <ol className="wavelyne-grain-matrix" data-testid="grain-layers-matrix">
              {Array.from({ length: 16 }, (_, at) => (
                <li
                  key={at}
                  className="wavelyne-grain-slot"
                  aria-label={t('grainLayers.slotN', { n: at + 1 })}
                >
                  {['source', 'target', 'amount'].map((field) => control(`mod${at + 1}_${field}`))}
                </li>
              ))}
            </ol>
          ) : null}
        </div>
      </Group>
    </div>
  );
}
