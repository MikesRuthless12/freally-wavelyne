/**
 * ⛔⛔ **WAVELYNE ECHO REVERB'S FACE** — TASK-654 (the device, TASK-651): one original layout in
 * THE LAYOUT PASS's look (direction C, Hardware Modern), every control of the device in it once.
 *
 * - **The head**: what the network IS — its mode, of twenty-two, and how it shimmers — and the
 *   performance switches: Freeze, Input Mute, Mono Input, and a hold-to-freeze that is a
 *   performance, never an edit (`../HoldSwitch`: no undo step, nothing written).
 * - **Large**: Mix, Delay (its Sync and Dotted beside it), Feedback and Density.
 * - **Live**: the device's own readings in a display strip — the Delay and pre-delay as they
 *   play, the decay it is asked for, how far Freeze has arrived — and a picture of the network
 *   itself: the mode's wiring, asked of the device (`echo_reverb_view`), and how much each four
 *   of its sixteen lines holds now (`NetworkPicture`).
 * - **The detail** behind a tab rail: Space, Modulation, Shimmer, Swell and Freeze, Pre-Delay,
 *   Cuts, Output.
 *
 * ⛔ The panel's generic picture above stays (the level scope); nothing here repeats it. Every
 * figure is the engine's, and nothing is drawn before it answers.
 */

import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import { Display, LedWord, type Readout } from '../../kit/Panel';
import { HoldSwitch } from '../HoldSwitch';

import { Controls } from './Control';
import { byId, choiceOf, isOn, valueOf, wiringRevision } from './controls';
import { DELAY_TIMING, HEAD } from './layout';
import { NetworkPicture } from './NetworkPicture';
import {
  READINGS,
  decayText,
  isFrozen,
  readingAt,
  shareText,
  timeText,
  useEchoReadings,
} from './readings';
import { SectionRail } from './SectionRail';
import { useNetworkView } from './useNetworkView';

export interface EchoReverbFaceProps {
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
}

/** A reading's figure, or a dash for a slot the engine could not make a number of. */
function shown(text: string | null): string {
  return text ?? '—';
}

/** ⛔ The network's figures, each read from its own place. */
function readouts(t: TFunction, readings: readonly number[]): readonly Readout[] {
  const at = (slot: number) => readingAt(readings, slot);
  return [
    {
      label: t('controlLabels.delay'),
      value: shown(timeText(at(READINGS.delayMs))),
      testId: 'echo-reverb-delay',
    },
    {
      label: t('controlLabels.preDelay'),
      value: shown(timeText(at(READINGS.predelayMs))),
      testId: 'echo-reverb-predelay',
    },
    {
      label: t('controlLabels.decay'),
      // ⚠ The generic `device_readings` carries a figure that is not finite as no number, and
      // the only one this slot holds is the endless decay (Freeze, or Feedback at 100 %).
      value: shown(decayText(at(READINGS.decayS) ?? Infinity)),
      testId: 'echo-reverb-decay',
    },
    {
      label: t('controlLabels.freeze'),
      value: shown(shareText(at(READINGS.freeze))),
      testId: 'echo-reverb-freeze',
    },
  ];
}

/** ⛔⛔ **Wavelyne Echo Reverb's face.** */
export function EchoReverbFace({ track, device, params, onParam }: EchoReverbFaceProps) {
  const { t } = useTranslation();
  const found = useMemo(() => byId(params), [params]);
  const readings = useEchoReadings(device);
  const view = useNetworkView(track, device, wiringRevision(found));
  const latched = isOn(found.get('freeze')?.param);
  const mode = found.get('mode')?.param;
  const modeName = mode === undefined ? '' : (mode.choices[choiceOf(mode)] ?? '');
  // ⚠ Synced, the Delay knob's milliseconds wait; the device says what it plays instead.
  const played = timeText(readingAt(readings, READINGS.delayMs));
  const synced = Math.round(valueOf(found, 'sync', 0)) > 0;
  const frozen = isFrozen(readings);

  return (
    <div className="wavelyne-echoreverb-face" data-testid="face-echo_reverb">
      <div className="wavelyne-echoreverb-head" data-testid="echo-reverb-head">
        <Controls ids={HEAD} found={found} onParam={onParam} />
        <HoldSwitch
          track={track}
          device={device}
          control="freeze"
          latched={latched}
          words={{
            label: t('echoReverbFace.holdFreeze'),
            hint: t('echoReverbFace.holdFreezeHint'),
            latched: t('echoReverbFace.holdFreezeLatched'),
          }}
          glyph="pause"
          testId="echo-reverb-hold-freeze"
          className="wavelyne-echoreverb-switch"
        />
      </div>
      <div className="wavelyne-echoreverb-main" data-testid="echo-reverb-main">
        <Controls ids={['mix']} found={found} onParam={onParam} main />
        <div className="wavelyne-echoreverb-delay" data-testid="echo-reverb-delay-group">
          <Controls ids={['delay']} found={found} onParam={onParam} main />
          <div className="wavelyne-echoreverb-timing">
            <Controls ids={DELAY_TIMING} found={found} onParam={onParam} />
            {synced && played !== null && (
              <p className="wavelyne-echoreverb-note" data-testid="echo-reverb-plays-at">
                {t('echoReverbFace.playsAt', { time: played })}
              </p>
            )}
          </div>
        </div>
        <Controls ids={['feedback', 'density']} found={found} onParam={onParam} main />
      </div>
      {(readings !== null || view !== null) && (
        <div className="wavelyne-echoreverb-live" data-testid="echo-reverb-live">
          {readings !== null && (
            <div className="wavelyne-echoreverb-figures">
              <Display
                label={t('echoReverbFace.readings')}
                testId="echo-reverb-readouts"
                readouts={readouts(t, readings)}
              />
              <LedWord state={frozen ? 'on' : 'off'} testId="echo-reverb-frozen">
                {t('echoReverbFace.frozen')}
              </LedWord>
            </div>
          )}
          <NetworkPicture
            view={view}
            readings={readings}
            mode={modeName}
            testId="echo-reverb-network"
          />
        </div>
      )}
      <SectionRail
        found={found}
        onParam={onParam}
        extra={{
          swellFreeze: (
            <p className="wavelyne-echoreverb-note">{t('echoReverbFace.freezeWhere')}</p>
          ),
        }}
      />
    </div>
  );
}
