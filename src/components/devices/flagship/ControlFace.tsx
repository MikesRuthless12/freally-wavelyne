/**
 * ⛔⛔ **A FACE THAT DRAWS EVERY CONTROL ITSELF, FROM A LAYOUT** — TASK-654. One renderer for the
 * faces of Phase M13's six (Wavelyne Tape, Clipper, Chorus, Phaser, Flanger and Filter), each
 * DECLARING its layout, as `DeviceFace` turns a declared picture into pixels:
 *
 * 1. **the head**: the switches that change what the device IS (a mode, a style, a path);
 * 2. **the main controls**, large and first — what a producer reaches for;
 * 3. **the live strip** the face measures (its readings), where it has one;
 * 4. **its sections**, each an engraved label over its controls, split by rules (never boxes in
 *    boxes; MASTER.md rule 5), an LED word saying whether what it sets is heard now;
 * 5. **its rails of tabs**, where the detail is deep: one tab's sections at a time, a rail
 *    following what its device is doing (Chorus's Mode, a modulation source) as the producer
 *    switches it.
 *
 * ⛔ Every control the device has is in the layout exactly once (each face's test walks every tab),
 * so the panel's generic grid stands aside (`OWN_CONTROLS`). ⚠ Generic: any face that lists its
 * controls by group can use it.
 */

import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import { LedWord } from '../../kit/Panel';
import { Tabs } from '../../kit/Tabs';

import { FaceControl, type ControlOptions, type Found } from './FaceControl';

/** A control's value by its id — `NaN` for one the device does not have. */
export type ValueOf = (id: string) => number;

/** ⛔ A group of controls under its engraved label. */
export interface FaceSection {
  /** Its label's key, `m13Faces.<key>`, and its test id's tail. */
  readonly key: string;
  readonly ids: readonly string[];
  /** ⚠ Whether what it sets is heard now (a mode's own part) — an LED word says so. */
  readonly inUse?: (value: ValueOf) => boolean;
  /** A picture or an editor the face draws under its controls, by the face's slot name. */
  readonly slot?: string;
}

/** One tab of a rail: its sections. */
export interface FaceTab {
  readonly key: string;
  readonly sections: readonly FaceSection[];
}

/** ⛔ A rail of tabs, for detail too deep to show at once. */
export interface FaceRail {
  readonly key: string;
  readonly tabs: readonly FaceTab[];
  /**
   * ⚠ The tab that shows what the device is doing now (Chorus's Mode, the modulation source), or
   * `null` — the rail opens on it and moves to it when that changes; the producer can still look
   * at any other.
   */
  readonly follow?: (value: ValueOf) => string | null;
}

/** ⛔⛔ **A face's layout**: every control of the device, once. */
export interface FaceLayout {
  readonly head: readonly string[];
  readonly main: readonly string[];
  readonly sections?: readonly FaceSection[];
  readonly rails?: readonly FaceRail[];
}

/** ⛔ Every control id a layout draws, in the order it draws them. */
export function idsOf(layout: FaceLayout): string[] {
  const ofSections = (sections: readonly FaceSection[] | undefined) =>
    (sections ?? []).flatMap((section) => section.ids);
  return [
    ...layout.head,
    ...layout.main,
    ...ofSections(layout.sections),
    ...(layout.rails ?? []).flatMap((rail) => rail.tabs.flatMap((tab) => ofSections(tab.sections))),
  ];
}

/** The controls by id, each with its index in the panel's order. */
export function useControls(params: readonly PanelParam[]) {
  return useMemo(() => {
    const byId = new Map<string, Found>(params.map((param, index) => [param.id, { param, index }]));
    const value: ValueOf = (id) => byId.get(id)?.param.value ?? Number.NaN;
    return { byId, value };
  }, [params]);
}

interface Props {
  /** The device's type id: the face's test ids are `face-<type>` and `<type>-param-<id>`. */
  readonly type: string;
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
  readonly layout: FaceLayout;
  readonly options?: ControlOptions;
  /** The face's live strip, under its main controls. */
  readonly live?: ReactNode;
  /** The pictures and editors its sections name (`FaceSection.slot`). */
  readonly slots?: Readonly<Record<string, ReactNode>>;
}

/** One section: its engraved label, whether it is heard, its controls and its slot. */
function Section({
  type,
  section,
  byId,
  value,
  onParam,
  options,
  slots,
}: {
  readonly type: string;
  readonly section: FaceSection;
  readonly byId: ReadonlyMap<string, Found>;
  readonly value: ValueOf;
  readonly onParam: (index: number, value: number) => void;
  readonly options: ControlOptions | undefined;
  readonly slots: Readonly<Record<string, ReactNode>> | undefined;
}) {
  const { t } = useTranslation();
  const label = t(`m13Faces.${section.key}`);
  const heard = section.inUse?.(value);
  return (
    <section
      className="wavelyne-fp-section"
      aria-label={label}
      data-testid={`${type}-section-${section.key}`}
    >
      <header className="wavelyne-fp-section-head">
        <span className="wavelyne-kit-eng">{label}</span>
        {heard !== undefined && (
          <LedWord state={heard ? 'on' : 'off'} testId={`${type}-heard-${section.key}`}>
            {heard ? t('m13Faces.inUse') : t('m13Faces.notInUse')}
          </LedWord>
        )}
      </header>
      <div className="wavelyne-fp-controls">
        {section.ids.map((id) => {
          const found = byId.get(id);
          return found === undefined ? null : (
            <FaceControl
              key={id}
              found={found}
              onParam={onParam}
              options={options}
              testId={`${type}-param-${id}`}
            />
          );
        })}
      </div>
      {section.slot !== undefined && slots?.[section.slot]}
    </section>
  );
}

/** ⛔ One rail of tabs, the chosen tab's sections under it. */
function Rail({
  type,
  rail,
  value,
  children,
}: {
  readonly type: string;
  readonly rail: FaceRail;
  readonly value: ValueOf;
  readonly children: (tab: FaceTab) => ReactNode;
}) {
  const { t } = useTranslation();
  const followed = rail.follow?.(value) ?? null;
  const first = rail.tabs[0]?.key ?? '';
  const [chosen, setChosen] = useState(followed ?? first);
  // ⚠ Moves to the tab the device now uses when that CHANGES — never back to it on every render,
  // which would take a producer looking at another tab away from it.
  const last = useRef(followed);
  useEffect(() => {
    if (followed !== last.current) {
      last.current = followed;
      if (followed !== null) setChosen(followed);
    }
  }, [followed]);
  const tab = rail.tabs.find((each) => each.key === chosen) ?? rail.tabs[0];
  const panelId = `${type}-rail-${rail.key}`;
  return (
    <div className="wavelyne-fp-rail" data-testid={`${type}-rail-${rail.key}`}>
      <Tabs
        label={t(`m13Faces.${rail.key}`)}
        value={tab?.key ?? first}
        onChange={setChosen}
        testId={`${type}-tabs-${rail.key}`}
        tabs={rail.tabs.map((each) => ({
          value: each.key,
          label: t(`m13Faces.${each.key}`),
          panelId,
          id: `${panelId}-${each.key}`,
        }))}
      />
      <div
        id={panelId}
        role="tabpanel"
        aria-labelledby={`${panelId}-${tab?.key ?? first}`}
        className="wavelyne-fp-tabpanel"
      >
        {tab !== undefined && children(tab)}
      </div>
    </div>
  );
}

export function ControlFace({ type, params, onParam, layout, options, live, slots }: Props) {
  const { t } = useTranslation();
  const { byId, value } = useControls(params);
  const control = (id: string, main: boolean) => {
    const found = byId.get(id);
    return found === undefined ? null : (
      <FaceControl
        key={id}
        found={found}
        onParam={onParam}
        main={main}
        options={options}
        testId={`${type}-param-${id}`}
      />
    );
  };
  const section = (each: FaceSection) => (
    <Section
      key={each.key}
      type={type}
      section={each}
      byId={byId}
      value={value}
      onParam={onParam}
      options={options}
      slots={slots}
    />
  );
  return (
    <div className="wavelyne-fp-face" data-testid={`face-${type}`}>
      {layout.head.length > 0 && (
        <div
          className="wavelyne-fp-head"
          role="group"
          aria-label={t('m13Faces.head')}
          data-testid={`${type}-head`}
        >
          {layout.head.map((id) => control(id, false))}
        </div>
      )}
      <div
        className="wavelyne-fp-main"
        role="group"
        aria-label={t('m13Faces.main')}
        data-testid={`${type}-main`}
      >
        {layout.main.map((id) => control(id, true))}
      </div>
      {live}
      {(layout.sections ?? []).length > 0 && (
        <div className="wavelyne-fp-sections">{(layout.sections ?? []).map(section)}</div>
      )}
      {(layout.rails ?? []).map((rail) => (
        <Rail key={rail.key} type={type} rail={rail} value={value}>
          {(tab) => <div className="wavelyne-fp-sections">{tab.sections.map(section)}</div>}
        </Rail>
      ))}
    </div>
  );
}
