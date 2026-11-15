/**
 * ⛔⛔ **WAVELYNE LO-FI'S FACE** — TASK-647's device, TASK-654's face (Phase M13), an original
 * layout in THE LAYOUT PASS's look (direction C, Hardware Modern): never another product's panel,
 * colours, module art or display.
 *
 * - **The head**: the medium, and the three a producer reaches for first, large — Amount (every
 *   module and the finish, dry to full), Age, Mix — with the levels in and out, the record's speed
 *   and where the drift's head sits, live.
 * - **The six modules in a row, in the order they run**: each one's switch and amount, its own
 *   movement as the ENGINE is moving it now, its place (run earlier, run later) and its lock.
 * - **The sections**, one at a time — each module's detail with a line on what it does, then the
 *   Finish, the Echo and the Setup.
 *
 * ⛔ Every control the device has is drawn here exactly once (`OWN_CONTROLS`), each through the
 * one door the knobs use (`onParam`). ⛔ The order of the five movable modules and the six locks
 * are the device's own data: read from it (`lo_fi_modules`), each move one undo step
 * (`lo_fi_edit`). ⚠ Surface runs first or last — its Noise Routing control, Before or After — so
 * moving it is that control's move. A locked module keeps its controls when a factory preset
 * loads.
 */

import { useCallback, useEffect, useId, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { LoFiEdit } from '../../../bindings/LoFiEdit';
import type { LoFiModulesView } from '../../../bindings/LoFiModulesView';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { ParamChanged } from '../../../bindings/ParamChanged';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { landParamChanged } from '../../../state/plugins';
import type { GlyphName } from '../../glyphs/geometry';
import { MultiDropdown } from '../../kit/Dropdown';
import { IconButton, IconToggle } from '../../kit/IconButton';
import { Display, Group } from '../../kit/Panel';
import { ltr } from '../../controls/figure';
import { whenOpenPanelFollows } from '../openPanel';

import { Control, Controls } from './Control';
import { useControlLabel, useFound, type Found } from './controls';
import { useLive } from './live';
import { Meter, Sections } from './parts';
import { LO_FI, at, peakDb, percentText } from './readings';
import { runOrder } from './seams';

import './m13c.css';

/** The device's type id. */
const TYPE = 'lo_fi';

/** ⛔ The six modules, in the device's own order (each one's switch, amount and movement). */
export const LO_FI_MODULES = ['surface', 'drift', 'grit', 'crush', 'ambience', 'loss'] as const;
export type LoFiModule = (typeof LO_FI_MODULES)[number];

/** ⛔ The face's sections: a module's detail, the finish, the echo, the setup. */
export type LoFiSection = LoFiModule | 'finish' | 'echo' | 'setup';

/** ⛔ **Every control, where the face draws it** — each id exactly once. */
export const LO_FI_LAYOUT = {
  head: ['medium'],
  main: ['amount', 'age', 'mix'],
  /** Each module's switch and amount, in the row. */
  modules: {
    surface: ['surface', 'surface_amount'],
    drift: ['drift', 'drift_amount'],
    grit: ['grit', 'grit_amount'],
    crush: ['crush', 'crush_amount'],
    ambience: ['ambience', 'ambience_amount'],
    loss: ['loss', 'loss_amount'],
  },
  sections: {
    surface: [
      'surface_movement',
      'crackle',
      'noise_bed',
      'noise_level',
      'noise_tone',
      'noise_follow',
      'noise_duck',
      'noise_cut',
      'noise_routing',
      'scratches',
      'hum',
      'mains',
      'motor_rumble',
    ],
    drift: [
      'drift_movement',
      'wow',
      'flutter',
      'drift_range',
      'record_speed',
      'drift_stereo',
      'drift_mix',
      'drift_sync',
      'drift_shape',
      'drift_warp',
      'drift_spread',
    ],
    grit: [
      'grit_movement',
      'wear_khz',
      'grit_type',
      'grit_drive',
      'overload',
      'grit_low',
      'grit_high',
      'grit_cut',
    ],
    crush: [
      'crush_movement',
      'bits',
      'dither',
      'sample_rate',
      'crush_smooth',
      'crush_drive',
      'cut_out',
      'crush_low',
      'crush_high',
      'crush_cut',
    ],
    ambience: [
      'ambience_movement',
      'ambience_type',
      'decay',
      'pre_delay',
      'ambience_focus',
      'ambience_width',
      'ambience_pan',
      'tail_stretch',
      'ambience_duck',
    ],
    loss: ['loss_movement', 'dropouts', 'wander', 'level_flutter', 'codec', 'loss_stereo'],
    finish: [
      'finish_eq',
      'low_cut',
      'high_cut',
      'cut_slope',
      'tone',
      'tone_voicing',
      'era',
      'glue',
      'soft_clip',
      'width',
      'level_match',
      'varispeed',
      'spin_down',
      'record_stop',
    ],
    echo: ['echo_mix', 'echo_time', 'echo_sync', 'echo_feedback', 'echo_pitch', 'echo_reverse'],
    setup: ['input', 'output', 'oversampling', 'seed'],
  },
  /** ⛔ The echo's loop: which modules its repeats run back through, a bit each. */
  echoLoop: 'echo_loop',
} as const;

/** ⛔ The echo loop's bits, in the device's order: Drift, Grit, Crush, Ambience, Loss. */
export const ECHO_LOOP_MODULES = ['drift', 'grit', 'crush', 'ambience', 'loss'] as const;

/** ⚠ A switch's glyph, from the app's own family. */
const GLYPHS: Readonly<Record<string, GlyphName>> = {
  surface: 'bolt',
  drift: 'bolt',
  grit: 'bolt',
  crush: 'bolt',
  ambience: 'bolt',
  loss: 'bolt',
  finish_eq: 'bolt',
  dither: 'chance',
  grit_cut: 'blade',
  crush_cut: 'blade',
  soft_clip: 'loudness',
  level_match: 'compare',
  record_stop: 'stop',
  echo_reverse: 'reverse',
};

interface Props {
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
}

/** ⛔ Noise Routing's Before: Surface runs ahead of every other module. */
const SURFACE_BEFORE = 1;

/**
 * ⛔ **The order and the locks, as the device holds them** — read as the face opens, after each
 * of its own moves, and whenever the open panel is read again (an undo, a redo, a peer's edit).
 * ⚠ Only the newest read lands.
 */
function useModules(track: string, device: string) {
  const [modules, setModules] = useState<LoFiModulesView | null>(null);
  const ticket = useRef(0);
  const read = useCallback(async () => {
    ticket.current += 1;
    const asked = ticket.current;
    const answer = await callBackend<LoFiModulesView | null>('lo_fi_modules', { track, device });
    if (asked === ticket.current && answer !== undefined) setModules(answer);
  }, [track, device]);
  useEffect(() => {
    void read();
    return whenOpenPanelFollows(read);
  }, [read]);
  return [modules, read] as const;
}

/** ⛔ The echo loop's modules as a multi-select: each a bit of its mask. */
function EchoLoop({
  found,
  onParam,
  names,
}: {
  readonly found: Found;
  readonly onParam: (index: number, value: number) => void;
  readonly names: Readonly<Record<LoFiModule, string>>;
}) {
  const label = useControlLabel(found.param);
  const mask = Math.round(found.param.value);
  const chosen = ECHO_LOOP_MODULES.filter((_, bit) => (mask & (1 << bit)) !== 0);
  return (
    <MultiDropdown
      label={label}
      testId={`${TYPE}-param-${found.param.id}`}
      value={chosen}
      options={ECHO_LOOP_MODULES.map((module) => ({ value: module, label: names[module] }))}
      onChange={(next) => {
        const bits = ECHO_LOOP_MODULES.reduce(
          (sum, module, bit) => (next.includes(module) ? sum | (1 << bit) : sum),
          0,
        );
        onParam(found.index, bits);
      }}
    />
  );
}

export function LoFiFace({ track, device, params, onParam }: Props) {
  const { t } = useTranslation();
  const found = useFound(params);
  const live = useLive(device);
  const panelId = `${useId()}-lo-fi`;
  const [section, setSection] = useState<LoFiSection>('surface');
  const [modules, read] = useModules(track, device);
  const [refusal, setRefusal] = useState<string | null>(null);
  const routing = found.get('noise_routing');
  const surfaceFirst = Math.round(routing?.param.value ?? 0) === SURFACE_BEFORE;
  const order = runOrder(LO_FI_MODULES, modules, surfaceFirst);

  /** ⛔ One of the face's moves — one undo step, or why not, in the backend's words. */
  const edit = async (move: LoFiEdit): Promise<void> => {
    const { value, error } = await callBackendResult<ParamChanged | null>('lo_fi_edit', {
      track,
      device,
      edit: move,
    });
    setRefusal(error ?? null);
    if (value !== undefined && value !== null) landParamChanged(device, value);
    await read();
  };
  /**
   * ⛔ Module `module` run one place earlier (`by` −1) or later (+1): among the five, one undo step
   * on the block; Surface, its Noise Routing turned (before them all, or after the finish).
   */
  const move = (module: LoFiModule, by: -1 | 1) => {
    if (module === 'surface') {
      if (routing !== undefined) onParam(routing.index, by < 0 ? SURFACE_BEFORE : 0);
      return;
    }
    const place = (modules?.order ?? []).indexOf(LO_FI_MODULES.indexOf(module));
    if (place < 0) return;
    void edit({ do: 'move', module: LO_FI_MODULES.indexOf(module), place: place + by });
  };
  /** Whether `module` can run one place earlier (`by` −1) or later (+1). */
  const canMove = (module: LoFiModule, by: -1 | 1): boolean => {
    if (module === 'surface') return routing !== undefined && by < 0 !== surfaceFirst;
    const place = (modules?.order ?? []).indexOf(LO_FI_MODULES.indexOf(module));
    return place >= 0 && place + by >= 0 && place + by < (modules?.order.length ?? 0);
  };
  const reading = (slot: number) => at(live.readings, slot);
  const moduleNames = {
    surface: t('controlLabels.surface'),
    drift: t('controlLabels.drift'),
    grit: t('controlLabels.grit'),
    crush: t('controlLabels.crush'),
    ambience: t('controlLabels.ambience'),
    loss: t('controlLabels.loss'),
  } satisfies Record<LoFiModule, string>;
  const names = {
    ...moduleNames,
    finish: t('m13cFaces.loFi.sections.finish'),
    echo: t('m13cFaces.loFi.sections.echo'),
    setup: t('m13cFaces.loFi.sections.setup'),
  } satisfies Record<LoFiSection, string>;
  const about = {
    surface: t('m13cFaces.loFi.about.surface'),
    drift: t('m13cFaces.loFi.about.drift'),
    grit: t('m13cFaces.loFi.about.grit'),
    crush: t('m13cFaces.loFi.about.crush'),
    ambience: t('m13cFaces.loFi.about.ambience'),
    loss: t('m13cFaces.loFi.about.loss'),
    finish: t('m13cFaces.loFi.about.finish'),
    echo: t('m13cFaces.loFi.about.echo'),
    setup: t('m13cFaces.loFi.about.setup'),
  } satisfies Record<LoFiSection, string>;
  const platter = reading(LO_FI.platter);
  const head = reading(LO_FI.head);
  const echoLoop = found.get(LO_FI_LAYOUT.echoLoop);

  return (
    <div className="wavelyne-m13c-face" data-testid={`face-${TYPE}`}>
      <div className="wavelyne-m13c-stage">
        <div className="wavelyne-m13c-head">
          <Controls ids={LO_FI_LAYOUT.head} found={found} onParam={onParam} prefix={TYPE} />
        </div>
        <div className="wavelyne-m13c-main" data-testid="lo-fi-main">
          <Controls ids={LO_FI_LAYOUT.main} found={found} onParam={onParam} prefix={TYPE} main />
        </div>
        {live.readings !== null || live.levelIn !== null ? (
          <Display
            label={t('m13cFaces.readings')}
            testId="lo-fi-readouts"
            readouts={[
              ...(live.levelIn === null
                ? []
                : [
                    { label: t('lowEnd.in'), value: ltr(peakDb(live.levelIn)), testId: 'lo-fi-in' },
                    {
                      label: t('lowEnd.out'),
                      value: ltr(peakDb(live.levelOut)),
                      testId: 'lo-fi-out',
                    },
                  ]),
              ...(platter === null
                ? []
                : [
                    {
                      label: t('m13cFaces.loFi.speed'),
                      value: ltr(percentText(platter * 100)),
                      testId: 'lo-fi-speed',
                    },
                  ]),
            ]}
          />
        ) : null}
        <Meter
          value={head}
          bipolar
          label={t('m13cFaces.loFi.head')}
          text={percentText(head === null ? null : head * 100, true)}
          testId="lo-fi-head"
        />
      </div>
      <p className="wavelyne-m13c-note" data-testid="lo-fi-order-about">
        {t('m13cSeams.loFi.orderAbout', { surface: moduleNames.surface })}
      </p>
      <ol className="wavelyne-m13c-modules" data-testid="lo-fi-modules">
        {order.map((module, place) => {
          const moving = reading(LO_FI[module]);
          const name = moduleNames[module];
          const number = LO_FI_MODULES.indexOf(module);
          const locked = modules?.locked[number] === true;
          return (
            <li
              key={module}
              className="wavelyne-m13c-module"
              data-testid={`lo-fi-module-${module}`}
              data-place={place}
            >
              <Group label={name}>
                {modules === null ? null : (
                  <span className="wavelyne-m13c-module-tools">
                    <IconButton
                      glyph="nudgeEarlier"
                      size="sm"
                      label={t('m13cSeams.loFi.earlier', { module: name })}
                      testId={`lo-fi-earlier-${module}`}
                      disabled={!canMove(module, -1)}
                      onClick={() => move(module, -1)}
                    />
                    <IconButton
                      glyph="nudgeLater"
                      size="sm"
                      label={t('m13cSeams.loFi.later', { module: name })}
                      testId={`lo-fi-later-${module}`}
                      disabled={!canMove(module, 1)}
                      onClick={() => move(module, 1)}
                    />
                    <IconToggle
                      glyph="scaleLock"
                      size="sm"
                      label={t('m13cSeams.loFi.lock', { module: name })}
                      testId={`lo-fi-lock-${module}`}
                      on={locked}
                      onChange={(on) => void edit({ do: 'lock', module: number, locked: on })}
                    />
                  </span>
                )}
                <div className="wavelyne-m13c-row">
                  <Controls
                    ids={LO_FI_LAYOUT.modules[module]}
                    found={found}
                    onParam={onParam}
                    prefix={TYPE}
                    glyphs={GLYPHS}
                    bare
                  />
                </div>
                <Meter
                  value={moving}
                  bipolar
                  label={t('m13cFaces.loFi.movingNow', { module: moduleNames[module] })}
                  text={percentText(moving === null ? null : moving * 100, true)}
                  testId={`lo-fi-moving-${module}`}
                />
              </Group>
            </li>
          );
        })}
      </ol>
      {refusal !== null ? (
        <p className="wavelyne-m13c-said" role="alert" data-testid="lo-fi-refusal">
          {refusal}
        </p>
      ) : null}
      <Sections
        label={t('m13cFaces.sections')}
        value={section}
        onChange={setSection}
        panelId={panelId}
        testId="lo-fi-sections"
        sections={(Object.keys(names) as LoFiSection[]).map((value) => ({
          value,
          label: names[value],
        }))}
      >
        <p className="wavelyne-m13c-note" data-testid="lo-fi-about">
          {about[section]}
        </p>
        <div className="wavelyne-m13c-row">
          {LO_FI_LAYOUT.sections[section].map((id) => {
            const control = found.get(id);
            return control === undefined ? null : (
              <Control
                key={id}
                found={control}
                onParam={onParam}
                prefix={TYPE}
                glyph={GLYPHS[id]}
              />
            );
          })}
          {section === 'echo' && echoLoop !== undefined ? (
            <EchoLoop found={echoLoop} onParam={onParam} names={moduleNames} />
          ) : null}
        </div>
      </Sections>
    </div>
  );
}
