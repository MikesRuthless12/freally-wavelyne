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

import { useMemo, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import { useLiveFace } from '../../../state/faces';
import { useReducedMotion } from '../../../state/motion';
import { needsOf } from '../liveReadings';
import { byId, isOn, revisionOf, type Found } from '../m13b/controls';
import { HoldSwitch } from '../HoldSwitch';
import { ImpulseMatch } from '../m13b/ImpulseMatch';
import { readingAt, useReadings } from '../m13b/readings';

import { Cell, CellName, Cells, SyncedCell } from './Cell';
import { DevicePicture } from './DevicePicture';
import { DELAY, REVERB, type Look } from './layouts';
import { FieldPicture, ReductionPicture } from './LivePictures';
import { DELAY_READINGS, type LookFaceProps } from './parts';
import { pictureAsked } from './pictureRule';
import { PresetMenu } from './PresetMenu';
import { Sections } from './Sections';

import './look.css';

/** A reading by its slot, or `null`. */
function at(readings: readonly number[] | null, slot: number): number | null {
  return readings === null ? null : readingAt(readings, slot);
}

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
          // ⚠ Wavelyne Delay's own reading (where its first line reads now): another
          // device's readings sit in other places, and its synced time shows no live figure.
          const live =
            look.type === 'delay' && cell.id === 'time'
              ? at(readings, DELAY_READINGS.line1S)
              : null;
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
  domain = 'audio',
  visual = 'scope',
}: LookFaceProps & {
  readonly look: Look;
  /** What a section carries beside its controls (the reverb's impulse match). */
  readonly extras?: { readonly match?: ReactNode };
}) {
  const { t } = useTranslation();
  const found = useMemo(() => byId(params), [params]);
  // ⛔ Every control's move goes through the one door; whether it left the device's preset
  // edited is the door's answer (the project's record, `presetMark.ts`).
  const onParam = send;
  // ⛔ Shown to the engine while mounted, so it copies the device's readings each block — and
  // its spectrum, where the picture it declares is drawn against one (`needsOf`).
  const live = useLiveFace(device, needsOf(visual) ?? 0);
  const latest = live?.latest ?? null;
  const reduced = useReducedMotion();
  const readings = useReadings(device);
  const freeze = found.get('freeze');
  return (
    <div
      className="wavelyne-look-face"
      data-family={look.family}
      data-pictured={pictureAsked(look.type, domain, visual) === 'none' ? 'false' : 'true'}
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
      {/* ⛔ The device's own picture, large: by the one rule (`pictureRule.ts`), asked again as
          a control moves; the level coming out now beside it. */}
      <DevicePicture
        typeId={look.type}
        domain={domain}
        visual={visual}
        track={track}
        device={device}
        found={found}
        readings={readings}
        outLevel={latest?.levelOut ?? null}
        live={
          latest === null
            ? null
            : {
                input: latest.levelIn,
                output: latest.levelOut,
                bandsIn: live?.bandsIn ?? null,
                bandsOut: live?.bandsOut ?? null,
              }
        }
        revision={revisionOf(params)}
        size="face"
        testId={`${look.type}-picture`}
      />
      {/* ⛔⛔ **What the device is doing NOW, under what it does** — TASK-414's live pictures,
          which the plain panel drew and the look's still picture replaced, in the look's own
          pen (`LivePictures.tsx`): a dynamics device's reduction over the last seconds with
          its figure, a stereo device's goniometer and correlation. Each draws only what the
          engine measures as the device plays, and nothing at rest. */}
      {visual === 'gainReduction' && (
        <ReductionPicture
          live={live}
          family={look.family}
          reduced={reduced}
          testId={`${look.type}-reduction`}
        />
      )}
      {visual === 'stereoField' && (
        <FieldPicture
          live={live}
          family={look.family}
          reduced={reduced}
          testId={`${look.type}-field`}
        />
      )}
      {/* ⚠ A device with no knob among its controls (every one a choice) has no main row: an
          empty group named *Main controls* would be a place that holds nothing. */}
      {look.main.length > 0 && (
        <div
          className="wavelyne-look-main"
          role="group"
          aria-label={t('look.mainControls')}
          data-testid={`${look.type}-main`}
        >
          <MainRow look={look} found={found} onParam={onParam} size="main" readings={readings} />
        </div>
      )}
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
