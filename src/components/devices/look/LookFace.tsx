/**
 * ⛔⛔ **THE LOOK: A STOCK DEVICE'S FACE AT THE BEST PLUGINS' LEVEL** — TASK-679C (the owner,
 * 2026-11-14: *"i want my plugins to look "REALLY GOOD" like Ableton's and FL Studio's not bad
 * looking"*; three samples first — Wavelyne Reverb's face, Wavelyne Delay's face, the card).
 *
 * One renderer, a layout per device (`layouts.ts`), drawn in the panel's body (the generic
 * picture and grid stand aside, `DevicePanel`'s `own`):
 *
 * 1. **the head** — what the device is (its mode and era, its channels and routing), and its
 *    switches at the end;
 * 2. **the picture** — one large display from the engine, in the family's accent, live;
 * 3. **the main row** — four to six fleet knobs, large, each named, each value in its window;
 * 4. **the detail** — titled sections behind a tab rail, every other control in them.
 *
 * ⛔ Every control the device has is somewhere on it (`look.test.tsx`), every change goes through
 * the one door (`onParam`), and every picture is the engine's.
 */

import { useMemo, type ComponentType, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import { useLiveFace } from '../../../state/faces';
import { byId, isOn, revisionOf, type Found } from '../m13b/controls';
import { HoldSwitch } from '../HoldSwitch';
import { ImpulseMatch } from '../m13b/ImpulseMatch';
import { READINGS, readingAt, useReadings } from '../m13b/readings';

import { Cell, CellName, Cells, SyncedCell } from './Cell';
import { dbText, peakText, readoutTime } from './geometry';
import { DELAY, REVERB, type Look } from './layouts';
import { DELAY_READINGS, type LookFaceProps, type PictureInput, type ScreenReadout } from './parts';
import { DelayPicture, ReverbPicture } from './Pictures';
import { PresetMenu } from './PresetMenu';
import { markEdited } from './presetMark';
import { Sections } from './Sections';
import { useTimeView } from './useTimeView';

import './look.css';

/** A reading by its slot, or `null`. */
function at(readings: readonly number[] | null, slot: number): number | null {
  return readings === null ? null : readingAt(readings, slot);
}

/** ⛔ **Wavelyne Reverb's picture**, its live figures on a face's bar. */
export function ReverbPictureFor({ view, readings, found, size, testId }: PictureInput) {
  const { t } = useTranslation();
  const slot = READINGS.reverb;
  const rt60 = at(readings, slot.rt60);
  const taken = at(readings, slot.dynamicsDb);
  const readouts: ScreenReadout[] = [
    { key: 'rt60', label: t('look.rt60'), value: readoutTime(rt60) },
    {
      key: 'duck',
      label: t('look.duck'),
      value: dbText(taken === null || Math.abs(taken) < 0.05 ? null : -Math.abs(taken)),
    },
    { key: 'out', label: t('look.out'), value: peakText(at(readings, slot.outPeak)) },
  ];
  return (
    <ReverbPicture
      view={view}
      rt60={rt60}
      outPeak={at(readings, slot.outPeak)}
      frozen={isOn(found.get('freeze')?.param)}
      size={size}
      readouts={readouts}
      testId={testId}
    />
  );
}

/** ⛔ **Wavelyne Delay's picture**, its live figures on a face's bar. */
export function DelayPictureFor({ view, readings, found, size, testId }: PictureInput) {
  const { t } = useTranslation();
  const slot = DELAY_READINGS;
  const line1 = at(readings, slot.line1S);
  const line2 = at(readings, slot.line2S);
  const feed = at(readings, slot.feed1);
  const duck = at(readings, slot.duckDb);
  const readouts: ScreenReadout[] = [
    { key: 'left', label: t('look.left'), value: readoutTime(line1) },
    { key: 'right', label: t('look.right'), value: readoutTime(line2) },
    {
      key: 'feedback',
      label: t('look.feedback'),
      value: feed === null || !Number.isFinite(feed) ? '—' : `${String(Math.round(feed * 100))} %`,
    },
    {
      key: 'duck',
      label: t('look.duck'),
      value: dbText(duck === null || duck < 0.05 ? null : -duck),
    },
  ];
  return (
    <DelayPicture
      view={view}
      lines={[line1, line2]}
      outPeak={at(readings, slot.echoPeak)}
      frozen={isOn(found.get('freeze')?.param)}
      size={size}
      readouts={readouts}
      testId={testId}
    />
  );
}

/** ⛔ A look device's picture, by its type. */
const PICTURE_OF: Readonly<Record<string, ComponentType<PictureInput>>> = {
  reverb: ReverbPictureFor,
  delay: DelayPictureFor,
};

/** ⛔ The main row's cells: a knob, or a knob with its tempo choice under it. */
export function MainRow({
  look,
  found,
  onParam,
  size,
  readings,
  ids,
  testIdOf,
}: {
  readonly look: Look;
  readonly found: ReadonlyMap<string, Found>;
  readonly onParam: (index: number, value: number) => void;
  readonly size: 'main' | 'card';
  readonly readings: readonly number[] | null;
  /** ⚠ The ids drawn (a card's are the backend's); every main cell when left out. */
  readonly ids?: readonly string[];
  /** ⚠ A control's test id, where it is not the panel's (a card's knobs). */
  readonly testIdOf?: (id: string) => string;
}) {
  const cells = look.main.filter((cell) => ids === undefined || ids.includes(cell.id));
  return (
    <>
      {cells.map((cell) => {
        const knob = found.get(cell.id);
        if (knob === undefined) return null;
        const sync = cell.sync === undefined ? undefined : found.get(cell.sync);
        const testId = testIdOf?.(cell.id);
        if (sync !== undefined) {
          const live = cell.id === 'time' ? at(readings, DELAY_READINGS.line1S) : null;
          return (
            <SyncedCell
              key={cell.id}
              knob={knob}
              sync={sync}
              onParam={onParam}
              size={size}
              liveSeconds={live}
              {...(testId === undefined ? {} : { testId })}
            />
          );
        }
        return (
          <Cell
            key={cell.id}
            found={knob}
            onParam={onParam}
            size={size}
            {...(testId === undefined ? {} : { testId })}
          />
        );
      })}
    </>
  );
}

/** ⛔⛔ **A look face**, drawn from its layout and its picture. */
export function LookFace({
  look,
  track,
  device,
  name,
  params,
  onParam: send,
  extras,
}: LookFaceProps & {
  readonly look: Look;
  /** What a section carries beside its controls (the reverb's impulse match). */
  readonly extras?: { readonly match?: ReactNode };
}) {
  const { t } = useTranslation();
  const found = useMemo(() => byId(params), [params]);
  // ⛔ Every control's move goes through the one door, and marks the device's preset edited.
  const onParam = (index: number, value: number) => {
    markEdited(device);
    send(index, value);
  };
  // ⛔ Shown to the engine while mounted, so it copies the device's readings each block.
  useLiveFace(device, 0);
  const readings = useReadings(device);
  const view = useTimeView(track, device, revisionOf(params));
  const Picture = PICTURE_OF[look.type];
  const freeze = found.get('freeze');
  return (
    <div
      className="wavelyne-look-face"
      data-family={look.family}
      data-testid={`face-${look.type}`}
    >
      <div className="wavelyne-look-head" data-testid={`${look.type}-head`}>
        <div className="wavelyne-look-head-start">
          <Cells ids={look.head} found={found} onParam={onParam} size="main" />
        </div>
        <div className="wavelyne-look-head-end">
          {/* ⛔ The device's factory presets, by category and searchable (TASK-679C). */}
          <div className="wavelyne-look-cell" data-size="main" data-kind="presets">
            <CellName text={t('look.presets')} />
            <PresetMenu
              typeId={look.type}
              track={track}
              device={device}
              deviceName={name ?? look.type}
              size="face"
              testId={`${look.type}-presets`}
            />
          </div>
          <Cells ids={look.switches} found={found} onParam={onParam} size="main" />
          {/* ⛔ The reverb's momentary freeze: played while held, never written (`../HoldSwitch`);
              the latched Freeze beside it is the edit. */}
          {look.type === 'reverb' && freeze !== undefined && (
            <HoldSwitch
              track={track}
              device={device}
              control="freeze"
              latched={isOn(freeze.param)}
              words={{
                label: t('m13bFaces.holdFreeze'),
                hint: t('m13bFaces.holdFreezeHint'),
                latched: t('m13bFaces.holdFreezeLatched'),
              }}
              glyph="pause"
              testId="reverb-hold-freeze"
              className="wavelyne-m13b-switch"
            />
          )}
        </div>
      </div>
      {Picture !== undefined && (
        <Picture
          view={view}
          readings={readings}
          found={found}
          size="face"
          testId={`${look.type}-picture`}
        />
      )}
      <div
        className="wavelyne-look-main"
        role="group"
        aria-label={t('look.mainControls')}
        data-testid={`${look.type}-main`}
      >
        <MainRow look={look} found={found} onParam={onParam} size="main" readings={readings} />
      </div>
      <Sections look={look} found={found} onParam={onParam} extras={extras ?? {}} />
    </div>
  );
}

/** ⛔⛔ **Wavelyne Reverb's face.** */
export function ReverbLookFace(props: LookFaceProps) {
  return (
    <LookFace
      {...props}
      look={REVERB}
      extras={{ match: <ImpulseMatch track={props.track} device={props.device} /> }}
    />
  );
}

/** ⛔⛔ **Wavelyne Delay's face.** */
export function DelayLookFace(props: LookFaceProps) {
  return <LookFace {...props} look={DELAY} />;
}
