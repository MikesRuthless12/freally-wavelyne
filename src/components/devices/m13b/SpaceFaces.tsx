/**
 * ⛔⛔ **THE FACES OF WAVELYNE REVERB, PLATE AND ROOM** — TASK-654 (the devices, TASK-643): one
 * original layout in THE LAYOUT PASS's look (direction C, Hardware Modern), each device's own
 * controls in it.
 *
 * - **The head**: what the space IS — the reverb's mode and era, the plate and its damper, the
 *   chamber — and its switches.
 * - **Large**: the four a producer reaches for.
 * - **Live**: the device's own readings in a display strip — its decay, its levels in and out,
 *   what its dynamics take — and its two curves, asked of the device itself: how long each
 *   frequency rings, and what its tone stages do (`SpaceCurves`).
 * - **The detail** behind a tab rail, an equaliser one band at a time; the reverb's impulse match
 *   in its own section.
 *
 * ⛔ The panel's generic picture above stays (the level scope: the tail falling, live); nothing
 * here repeats it. Every figure is the engine's, and nothing is drawn before it answers.
 */

import { useMemo, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import { useLiveFace } from '../../../state/faces';
import { Display, LedWord, type Readout } from '../../kit/Panel';
import { HoldSwitch } from '../HoldSwitch';

import { Controls } from './Control';
import { byId, isOn, revisionOf, valueOf, type Found } from './controls';
import { ImpulseMatch } from './ImpulseMatch';
import { PLATE, REVERB, ROOM, type Layout, type SectionKey } from './layouts';
import {
  READINGS,
  dbText,
  peakText,
  readingAt,
  secondsText,
  shareText,
  useReadings,
} from './readings';
import { SectionRail } from './SectionRail';
import { SpaceCurves } from './SpaceCurves';
import { useSpaceView } from './useSpaceView';

export interface SpaceFaceProps {
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
}

/** A reading's figure, or a dash for a slot the engine could not make a number of. */
function shown(text: string | null): string {
  return text ?? '—';
}

/** ⛔ The reverb's figures. */
function reverbReadouts(t: TFunction, readings: readonly number[]): readonly Readout[] {
  const slot = READINGS.reverb;
  const at = (index: number) => readingAt(readings, index);
  const taken = at(slot.dynamicsDb);
  return [
    { label: t('m13bFaces.rt60'), value: shown(secondsText(at(slot.rt60))), testId: 'reverb-rt60' },
    { label: t('m13bFaces.early'), value: shown(peakText(at(slot.early))), testId: 'reverb-early' },
    {
      label: t('m13bFaces.dynamics'),
      value: shown(dbText(taken === null ? null : -Math.abs(taken))),
      testId: 'reverb-dynamics',
    },
    { label: t('m13bFaces.gate'), value: shown(shareText(at(slot.gate))), testId: 'reverb-gate' },
    { label: t('m13bFaces.in'), value: shown(peakText(at(slot.inPeak))), testId: 'reverb-in' },
    { label: t('m13bFaces.out'), value: shown(peakText(at(slot.outPeak))), testId: 'reverb-out' },
  ];
}

/** ⛔ The plate's figures. */
function plateReadouts(t: TFunction, readings: readonly number[]): readonly Readout[] {
  const slot = READINGS.plate;
  const at = (index: number) => readingAt(readings, index);
  return [
    { label: t('m13bFaces.rt60'), value: shown(secondsText(at(slot.rt60))), testId: 'plate-rt60' },
    { label: t('m13bFaces.in'), value: shown(peakText(at(slot.inPeak))), testId: 'plate-in' },
    { label: t('m13bFaces.out'), value: shown(peakText(at(slot.outPeak))), testId: 'plate-out' },
    { label: t('m13bFaces.pull'), value: shown(shareText(at(slot.pull))), testId: 'plate-pull' },
    { label: t('m13bFaces.hold'), value: shown(peakText(at(slot.hold))), testId: 'plate-hold' },
  ];
}

/** ⛔ The room's figures. */
function roomReadouts(t: TFunction, readings: readonly number[]): readonly Readout[] {
  const slot = READINGS.room;
  const at = (index: number) => readingAt(readings, index);
  return [
    { label: t('m13bFaces.rt60'), value: shown(secondsText(at(slot.rt60))), testId: 'room-rt60' },
    { label: t('m13bFaces.in'), value: shown(peakText(at(slot.inPeak))), testId: 'room-in' },
    { label: t('m13bFaces.out'), value: shown(peakText(at(slot.outPeak))), testId: 'room-out' },
  ];
}

/** ⛔ **The one face the three spaces share**, each with its own layout, figures and extras. */
function SpaceFace({
  type,
  command,
  layout,
  readouts,
  lights,
  extra,
  note,
  head,
  track,
  device,
  params,
  onParam,
}: SpaceFaceProps & {
  readonly type: 'reverb' | 'plate' | 'room';
  readonly command: 'reverb_view' | 'plate_view' | 'room_view';
  readonly layout: Layout;
  readonly readouts: (t: TFunction, readings: readonly number[]) => readonly Readout[];
  /** ⚠ LEDs beside the figures (the room's clip lights). */
  readonly lights?: (t: TFunction, readings: readonly number[]) => ReactNode;
  readonly extra?: Partial<Record<SectionKey, ReactNode>>;
  readonly note?: (found: ReadonlyMap<string, Found>) => Partial<Record<SectionKey, string>>;
  /** ⚠ What the head draws after its controls (the reverb's momentary freeze). */
  readonly head?: (found: ReadonlyMap<string, Found>) => ReactNode;
}) {
  const { t } = useTranslation();
  const found = useMemo(() => byId(params), [params]);
  // ⛔ Shown to the engine while mounted, so it copies the device's readings.
  useLiveFace(device, 0);
  const readings = useReadings(device);
  const view = useSpaceView(command, track, device, revisionOf(params));

  return (
    <div className="wavelyne-m13b-face" data-testid={`face-${type}`}>
      <div className="wavelyne-m13b-head" data-testid={`${type}-head`}>
        <Controls ids={layout.head} found={found} onParam={onParam} />
        {head?.(found)}
      </div>
      <div className="wavelyne-m13b-main" data-testid={`${type}-main`}>
        <Controls ids={layout.main} found={found} onParam={onParam} main />
      </div>
      {(readings !== null || view !== null) && (
        <div className="wavelyne-m13b-live" data-testid={`${type}-live`}>
          {readings !== null && (
            <>
              <Display
                label={t('m13bFaces.readings')}
                testId={`${type}-readouts`}
                readouts={readouts(t, readings)}
              />
              {lights?.(t, readings)}
            </>
          )}
          <SpaceCurves view={view} testId={`${type}-curves`} />
        </div>
      )}
      <SectionRail
        device={type}
        sections={layout.sections}
        found={found}
        onParam={onParam}
        extra={extra}
        note={note?.(found)}
      />
    </div>
  );
}

/** ⛔⛔ **Wavelyne Reverb's face.** */
export function ReverbFace(props: SpaceFaceProps) {
  const { t } = useTranslation();
  return (
    <SpaceFace
      {...props}
      type="reverb"
      command="reverb_view"
      layout={REVERB}
      readouts={reverbReadouts}
      head={(found) => {
        const freeze = found.get('freeze');
        // ⛔ The momentary freeze (the register's): played while held, never written
        // (`../HoldSwitch`); the latched Freeze beside it is the edit.
        return freeze === undefined ? null : (
          <HoldSwitch
            track={props.track}
            device={props.device}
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
        );
      }}
      extra={{ match: <ImpulseMatch track={props.track} device={props.device} /> }}
    />
  );
}

/** ⛔⛔ **Wavelyne Plate's face.** */
export function PlateFace(props: SpaceFaceProps) {
  return (
    <SpaceFace
      {...props}
      type="plate"
      command="plate_view"
      layout={PLATE}
      readouts={plateReadouts}
    />
  );
}

/** ⛔ The room's clip lights: an LED and its word, each only while it is lit. */
function roomLights(t: TFunction, readings: readonly number[]): ReactNode {
  const slot = READINGS.room;
  const input = readingAt(readings, slot.inClip) === 1;
  const output = readingAt(readings, slot.outClip) === 1;
  return (
    <span className="wavelyne-m13b-lights">
      <LedWord state={input ? 'stop' : 'off'} testId="room-clip-in">
        {t('m13bFaces.clipIn')}
      </LedWord>
      <LedWord state={output ? 'stop' : 'off'} testId="room-clip-out">
        {t('m13bFaces.clipOut')}
      </LedWord>
    </span>
  );
}

/** ⛔⛔ **Wavelyne Room's face.** */
export function RoomFace(props: SpaceFaceProps) {
  const { t } = useTranslation();
  return (
    <SpaceFace
      {...props}
      type="room"
      command="room_view"
      layout={ROOM}
      readouts={roomReadouts}
      lights={roomLights}
      // ⚠ The speaker and microphones are a chamber's: with Your Room chosen they wait.
      note={(found) =>
        Math.round(valueOf(found, 'chamber', 0)) === 0
          ? { chamber: t('m13bFaces.chooseChamber') }
          : {}
      }
    />
  );
}
