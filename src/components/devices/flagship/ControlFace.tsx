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

import { useEffect, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import { LedWord } from '../../kit/Panel';
import { Tabs } from '../../kit/Tabs';
import { choiceLabel } from '../choices';

import { useControls, type ControlOptions, type Found } from './controls';
import { FaceControl } from './FaceControl';
import type { ChoiceLabel, FaceLayout, FaceRail, FaceSection, FaceTab, ValueOf } from './layout';

/** A section's or a tab's label: its own key's string, or the control's choice it names. */
function useLabelOf(byId: ReadonlyMap<string, Found>) {
  const { t } = useTranslation();
  return (part: { readonly key: string; readonly labelFrom?: ChoiceLabel }): string => {
    if (part.labelFrom !== undefined) {
      const [id, choice] = part.labelFrom;
      const param = byId.get(id)?.param;
      return param?.choices[choice] === undefined ? part.key : choiceLabel(t, param, choice);
    }
    return t(`m13Faces.${part.key}`);
  };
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
  const label = useLabelOf(byId)(section);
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
  byId,
  value,
  children,
}: {
  readonly type: string;
  readonly rail: FaceRail;
  readonly byId: ReadonlyMap<string, Found>;
  readonly value: ValueOf;
  readonly children: (tab: FaceTab) => ReactNode;
}) {
  const { t } = useTranslation();
  const labelOf = useLabelOf(byId);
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
          label: labelOf(each),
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
        <Rail key={rail.key} type={type} rail={rail} byId={byId} value={value}>
          {(tab) => <div className="wavelyne-fp-sections">{tab.sections.map(section)}</div>}
        </Rail>
      ))}
    </div>
  );
}
