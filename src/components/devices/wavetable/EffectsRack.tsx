/**
 * ⛔⛔ **THE EFFECTS RACKS, THEIR DEVICES AS CARDS** — TASK-674 (TASK-671's racks, the face's
 * half): the master's, bus 1's and bus 2's, one at a time. Each module a card: its name, its
 * switch, its place (earlier, later), its removal, its controls on the fleet knob (a dropdown or
 * a switch where it is one); a splitter's bands each a row of cards of its own. Wavelyne's own
 * devices hosted inside are named as on the rack (bit-identical inside, TASK-671); the rack's
 * own four units (splitter, convolver, frequency shifter, the synth's filter) by their own names.
 *
 * ⛔ Every change is one edit of the patch (`wavetable_edit`), one undo step; a knob's drag is
 * sent at most every 120 ms and once more where it stops. A convolver's own impulses are four
 * files on the synth's slots (`fx_impulse1` …), chosen here.
 *
 * ⛔ **A module's routes** (TASK-674): behind a disclosure on its card, each route a source (a
 * macro, the mod wheel, pressure — the rack's own list), the module's control it moves, and how
 * far (−100 to +100 % of the control's sweep); added and removed there, at most sixteen. Every
 * change replaces the module's routes whole (`moduleRoutes`), one undo step.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';

import type { ModulePath } from '../../../bindings/ModulePath';
import type { ModuleView } from '../../../bindings/ModuleView';
import type { PanelParam } from '../../../bindings/PanelParam';
import type { PatchEdit } from '../../../bindings/PatchEdit';
import type { PatchView } from '../../../bindings/PatchView';
import type { RouteView } from '../../../bindings/RouteView';
import type { WavetableCatalogue } from '../../../bindings/WavetableCatalogue';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton, IconToggle } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { LedWord } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';
import { ParamKnob } from '../ParamKnob';
import { travelFromValue } from '../taper';
import { useDeviceSamples } from '../useDeviceSamples';
import { kindOf, useFace } from './face';
import { SlotFile } from './Sources';
import { useThrottled } from './throttle';

/** The three racks. */
const RACKS = ['master', 'bus1', 'bus2'] as const;

/** A rack unit's name in the producer's language; a hosted device keeps its own. */
function unitName(t: TFunction, kind: string, name: string): string {
  switch (kind) {
    case 'rack.split':
      return t('wavetable.effects.units.split');
    case 'rack.convolver':
      return t('wavetable.effects.units.convolver');
    case 'rack.shifter':
      return t('wavetable.effects.units.shifter');
    case 'rack.filter':
      return t('wavetable.effects.units.filter');
    default:
      return name;
  }
}

/** A band's name, by the splitter's mode and its place. */
function bandName(t: TFunction, mode: number, band: number): string {
  if (mode === 2) return band === 0 ? t('wavetable.effects.left') : t('wavetable.effects.right');
  if (mode === 3) return band === 0 ? t('wavetable.effects.mid') : t('wavetable.effects.side');
  if (mode === 0) return band === 0 ? t('wavetable.effects.low') : t('wavetable.effects.high');
  return (
    [t('wavetable.effects.low'), t('wavetable.effects.middle'), t('wavetable.effects.high')][
      band
    ] ?? ''
  );
}

/** How many bands a splitter's mode has. */
function bandsOf(mode: number): number {
  return mode === 1 ? 3 : 2;
}

/** ⛔ One control of a module, drawn as what it is. */
function ModuleControl({
  param,
  testId,
  onChange,
}: {
  readonly param: PanelParam;
  readonly testId: string;
  readonly onChange: (value: number) => void;
}) {
  const { t } = useTranslation();
  const label = t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
  switch (kindOf(param)) {
    case 'toggle':
      return (
        <div className="wavelyne-wt-switch">
          <IconToggle
            glyph="confirm"
            size="sm"
            label={label}
            testId={testId}
            on={param.value >= 0.5}
            onChange={(on) => onChange(on ? 1 : 0)}
          />
          <span className="wavelyne-wt-switch-name" aria-hidden="true">
            {label}
          </span>
        </div>
      );
    case 'segmented':
      return (
        <Segmented
          label={label}
          showLabel
          testId={testId}
          value={String(Math.round(param.value))}
          options={param.choices.map((choice, at) => ({ value: String(at), label: choice }))}
          onChange={(value) => onChange(Number(value))}
        />
      );
    case 'dropdown':
      return (
        <Dropdown
          label={label}
          testId={testId}
          value={String(Math.round(param.value))}
          options={param.choices.map((choice, at) => ({ value: String(at), label: choice }))}
          onChange={(value) => onChange(Number(value))}
        />
      );
    default:
      return <DraftKnob param={param} label={label} testId={testId} onChange={onChange} />;
  }
}

/** ⛔ A module's knob: drawn where the hand is while its edits are on their way. */
function DraftKnob({
  param,
  label,
  testId,
  onChange,
}: {
  readonly param: PanelParam;
  readonly label: string;
  readonly testId: string;
  readonly onChange: (value: number) => void;
}) {
  const [draft, setDraft] = useState<number | null>(null);
  useEffect(() => setDraft(null), [param.value]);
  const send = useThrottled(onChange);
  const shown =
    draft === null ? param : { ...param, value: draft, travel: travelFromValue(param, draft) };
  return (
    <ParamKnob
      param={shown}
      label={label}
      size={40}
      testId={testId}
      onChange={(value) => {
        setDraft(value);
        send(value);
      }}
    />
  );
}

/** The most routes a module holds (`MAX_ROUTES`). */
export const MOST_ROUTES = 16;

/** ⛔ **A module's routes**: each its source, its control and its depth, behind a disclosure. */
function RouteList({
  module,
  name,
  at,
  testId,
  sources,
  edit,
}: {
  readonly module: ModuleView;
  readonly name: string;
  readonly at: ModulePath;
  readonly testId: string;
  readonly sources: readonly string[];
  readonly edit: (edit: PatchEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const routes = module.routes;
  // ⚠ Only a continuous control can be moved by a route.
  const movable = module.controls
    .map((param, control) => ({ param, control }))
    .filter(({ param }) => kindOf(param) === 'knob');
  const send = (next: RouteView[]) => void edit({ op: 'moduleRoutes', at, routes: next });
  const listId = `${testId}-routes-list`;
  if (movable.length === 0 || sources.length === 0) return null;
  return (
    <div className="wavelyne-wt-routes" data-testid={`${testId}-routes`}>
      <button
        type="button"
        className="wavelyne-wt-disclosure"
        aria-expanded={open}
        aria-controls={listId}
        data-testid={`${testId}-routes-toggle`}
        onClick={() => setOpen((was) => !was)}
      >
        {t('wavetable.routes.label', { count: routes.length })}
      </button>
      {open && (
        <div
          id={listId}
          className="wavelyne-wt-route-list"
          role="group"
          aria-label={t('wavetable.routes.of', { name })}
        >
          {routes.length === 0 && (
            <p className="wavelyne-wt-note">{t('wavetable.routes.empty')}</p>
          )}
          {routes.map((route, index) => {
            const change = (next: Partial<RouteView>) =>
              send(routes.map((each, place) => (place === index ? { ...each, ...next } : each)));
            const n = index + 1;
            return (
              <div
                key={index}
                className="wavelyne-wt-controls"
                data-testid={`${testId}-route-${String(n)}`}
              >
                <Dropdown
                  label={t('wavetable.routes.source', { n })}
                  testId={`${testId}-route-${String(n)}-source`}
                  value={String(route.source)}
                  options={sources.map((source, place) => ({
                    value: String(place),
                    label: source,
                  }))}
                  onChange={(value) => change({ source: Number(value) })}
                />
                <Dropdown
                  label={t('wavetable.routes.control', { n })}
                  testId={`${testId}-route-${String(n)}-control`}
                  value={String(route.control)}
                  options={movable.map(({ param, control }) => ({
                    value: String(control),
                    label: t(`controlLabels.${param.labelKey}`, { defaultValue: param.name }),
                  }))}
                  onChange={(value) => change({ control: Number(value) })}
                />
                <NumberField
                  label={t('wavetable.routes.depth', { n })}
                  value={Math.round(route.amount * 100)}
                  min={-100}
                  max={100}
                  unit="%"
                  width="7em"
                  testId={`${testId}-route-${String(n)}-depth`}
                  onCommit={(depth) => change({ amount: depth / 100 })}
                />
                <IconButton
                  glyph="trash"
                  size="sm"
                  label={t('wavetable.routes.remove', { n })}
                  testId={`${testId}-route-${String(n)}-remove`}
                  onClick={() => send(routes.filter((_, place) => place !== index))}
                />
              </div>
            );
          })}
          <IconButton
            glyph="add"
            size="sm"
            label={t('wavetable.routes.add', { name })}
            testId={`${testId}-route-add`}
            disabled={routes.length >= MOST_ROUTES}
            disabledReason={t('wavetable.routes.full')}
            onClick={() =>
              send([...routes, { control: movable[0]?.control ?? 0, source: 0, amount: 0.5 }])
            }
          />
        </div>
      )}
    </div>
  );
}

/** ⛔ One module's card. */
function ModuleCard({
  module,
  at,
  count,
  testId,
  catalogue,
  edit,
}: {
  readonly module: ModuleView;
  readonly at: ModulePath;
  readonly count: number;
  readonly testId: string;
  readonly catalogue: WavetableCatalogue | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  const name = unitName(t, module.kind, module.name);
  const place = at.band === undefined ? at.module : at.band[1];
  const mode = Math.round(module.controls[0]?.value ?? 0);
  return (
    <article
      className="wavelyne-wt-card"
      aria-label={name}
      data-on={module.on ? 'true' : 'false'}
      data-testid={testId}
    >
      <header className="wavelyne-wt-card-head">
        <IconToggle
          glyph="confirm"
          size="sm"
          label={t('wavetable.effects.on', { name })}
          testId={`${testId}-on`}
          on={module.on}
          onChange={(on) => void edit({ op: 'moduleOn', at, on })}
        />
        <h3 className="wavelyne-wt-card-title">{name}</h3>
        {!module.known && <LedWord state="warn">{t('wavetable.effects.unknown')}</LedWord>}
        <IconButton
          glyph="nudgeEarlier"
          size="sm"
          label={t('wavetable.effects.earlier', { name })}
          testId={`${testId}-earlier`}
          disabled={place === 0}
          onClick={() => void edit({ op: 'moveModule', at, to: place - 1 })}
        />
        <IconButton
          glyph="nudgeLater"
          size="sm"
          label={t('wavetable.effects.later', { name })}
          testId={`${testId}-later`}
          disabled={place >= count - 1}
          onClick={() => void edit({ op: 'moveModule', at, to: place + 1 })}
        />
        <IconButton
          glyph="trash"
          size="sm"
          label={t('wavetable.effects.remove', { name })}
          testId={`${testId}-remove`}
          onClick={() => void edit({ op: 'removeModule', at })}
        />
      </header>
      <div className="wavelyne-wt-controls">
        {module.controls.map((param, control) => (
          <ModuleControl
            key={param.id}
            param={param}
            testId={`${testId}-${param.id}`}
            onChange={(value) => void edit({ op: 'moduleControl', at, control, value })}
          />
        ))}
      </div>
      <RouteList
        module={module}
        name={name}
        at={at}
        testId={testId}
        sources={catalogue?.rackSources ?? []}
        edit={edit}
      />
      {module.kind === 'rack.split' && at.band === undefined && (
        <div className="wavelyne-wt-bands">
          {Array.from({ length: bandsOf(mode) }, (_, band) => {
            const modules = module.bands[band] ?? [];
            return (
              <section
                key={band}
                className="wavelyne-wt-band"
                aria-label={bandName(t, mode, band)}
                data-testid={`${testId}-band-${String(band + 1)}`}
              >
                <span className="wavelyne-kit-eng">{bandName(t, mode, band)}</span>
                {modules.map((inner, innerAt) => (
                  <ModuleCard
                    key={`${inner.kind}-${String(innerAt)}`}
                    module={inner}
                    at={{ rack: at.rack, module: at.module, band: [band, innerAt] }}
                    count={modules.length}
                    testId={`${testId}-band-${String(band + 1)}-${String(innerAt + 1)}`}
                    catalogue={catalogue}
                    edit={edit}
                  />
                ))}
                <AddModule
                  rack={at.rack}
                  band={[at.module, band]}
                  catalogue={catalogue}
                  edit={edit}
                  testId={`${testId}-band-${String(band + 1)}-add`}
                />
              </section>
            );
          })}
        </div>
      )}
    </article>
  );
}

/** ⛔ *Add an effect*: what a rack holds, the rack's own units first. */
function AddModule({
  rack,
  band,
  catalogue,
  edit,
  testId,
}: {
  readonly rack: number;
  readonly band?: readonly [number, number];
  readonly catalogue: WavetableCatalogue | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
  readonly testId: string;
}) {
  const { t } = useTranslation();
  const units = (catalogue?.units ?? []).filter(
    (unit) => band === undefined || unit.kind !== 'rack.split',
  );
  return (
    <Dropdown
      label={t('wavetable.effects.add')}
      testId={testId}
      value=""
      options={[
        { value: '', label: t('wavetable.effects.addOne'), disabled: true },
        ...units.map((unit) => ({
          value: unit.kind,
          label: unitName(t, unit.kind, unit.name),
          ...(unit.unit ? { detail: t('wavetable.effects.rackUnit') } : {}),
        })),
      ]}
      onChange={(kind) =>
        void edit({
          op: 'addModule',
          rack,
          kind,
          ...(band === undefined ? {} : { band: [band[0], band[1]] as [number, number] }),
        })
      }
    />
  );
}

/** ⛔⛔ **The effects section.** */
export function EffectsSection({
  patch,
  catalogue,
  edit,
}: {
  readonly patch: PatchView | null;
  readonly catalogue: WavetableCatalogue | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  const { track, device } = useFace();
  const { slots, refusal, answered } = useDeviceSamples(track, device);
  const [rack, setRack] = useState<(typeof RACKS)[number]>('master');
  const index = RACKS.indexOf(rack);
  const modules = patch?.racks[index] ?? [];
  const convolving = (patch?.racks ?? []).some((chain) =>
    chain.some(
      (module) =>
        module.kind === 'rack.convolver' ||
        module.bands.some((band) => band.some((inner) => inner.kind === 'rack.convolver')),
    ),
  );
  return (
    <div className="wavelyne-wt-effects" data-testid="wt-effects">
      <div className="wavelyne-wt-source-head">
        <Segmented
          label={t('wavetable.effects.which')}
          showLabel
          testId="wt-effects-rack"
          value={rack}
          options={[
            { value: 'master', label: t('wavetable.effects.master') },
            { value: 'bus1', label: t('wavetable.effects.bus1') },
            { value: 'bus2', label: t('wavetable.effects.bus2') },
          ]}
          onChange={setRack}
        />
        <AddModule rack={index} catalogue={catalogue} edit={edit} testId="wt-effects-add" />
      </div>
      {modules.length === 0 && (
        <p className="wavelyne-wt-note" data-testid="wt-effects-empty">
          {t('wavetable.effects.empty')}
        </p>
      )}
      <div className="wavelyne-wt-cards" data-testid={`wt-rack-${rack}`}>
        {modules.map((module, at) => (
          <ModuleCard
            key={`${module.kind}-${String(at)}`}
            module={module}
            at={{ rack: index, module: at }}
            count={modules.length}
            testId={`wt-card-${rack}-${String(at + 1)}`}
            catalogue={catalogue}
            edit={edit}
          />
        ))}
      </div>
      {convolving && (
        <div className="wavelyne-wt-impulses" data-testid="wt-impulses">
          {[1, 2, 3, 4].map((n) => (
            <SlotFile
              key={n}
              slotId={`fx_impulse${String(n)}`}
              label={t('wavetable.effects.impulse', { n })}
              slots={slots}
              answered={answered}
            />
          ))}
          {refusal !== undefined && (
            <p className="wavelyne-field-warning" role="alert">
              {refusal}
            </p>
          )}
        </div>
      )}
    </div>
  );
}
