/**
 * ⛔⛔ **WAVELYNE TAPE'S FACE** — TASK-654 (the machine raised in TASK-641). An original layout in
 * THE LAYOUT PASS's look: the machine's path, speed and stock at the head with the transport's
 * stop key (the hardware set's toggle key); the six controls a producer reaches for, large; the
 * machine's own meters live; and the detail behind one rail — the machine and its heads, the
 * equalisation, the motion of the tape, its noise and noise reduction, and the echo.
 *
 * ⛔ **Measured, live** (`Wavelyne Tape`'s `readings()`, read while shown): the level in and out,
 * how hard the tape and the circuits are hit against their knees — the circuits' lamp lit when
 * they bend — and how fast the reels turn against their speed. The panel above draws its transfer
 * curve, measured through the device. ⚠ Nothing here moves on its own.
 */

import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import { Glyph } from '../../glyphs/Glyph';
import { HardToggle } from '../../hardware/HardButton';
import { LedWord } from '../../kit/Panel';

import { ControlFace, type FaceLayout } from './ControlFace';
import { useControlLabel, type ControlOptions } from './FaceControl';
import { LevelMeter, LiveStrip } from './Meters';
import { readingAt, useDeviceReadings } from './useDeviceReadings';

/** ⛔ Where each of the Tape's readings is — `wavelyne_dsp::devices::amp::tape::reading`. */
export const TAPE_READING = {
  inputDb: 0,
  outputDb: 1,
  circuitsDb: 2,
  tapeDb: 3,
  transport: 4,
} as const;

/** The Echo selector's Off, and the Encoder's. */
const OFF = 0;

/** ⛔ Every control of Wavelyne Tape, once. */
export const TAPE_LAYOUT: FaceLayout = {
  head: ['path', 'speed', 'formulation', 'transport'],
  main: ['input', 'saturation', 'bias', 'head_bump', 'mix', 'output', 'auto_gain'],
  rails: [
    {
      key: 'tapeDetail',
      tabs: [
        {
          key: 'machine',
          sections: [
            { key: 'machine', ids: ['varispeed', 'calibration', 'headroom', 'soft_clip', 'wear'] },
            {
              key: 'heads',
              ids: [
                'hf_loss',
                'gap_width',
                'left_azimuth',
                'right_azimuth',
                'stereo_tracks',
                'crosstalk',
              ],
            },
          ],
        },
        {
          key: 'equalisation',
          sections: [{ key: 'equalisation', ids: ['record_eq', 'playback_eq', 'pre_emphasis'] }],
        },
        {
          key: 'tapeMotion',
          sections: [
            { key: 'wowFlutter', ids: ['wow', 'wow_rate', 'flutter', 'flutter_rate'] },
            { key: 'transport', ids: ['stop_time'] },
          ],
        },
        {
          key: 'noise',
          sections: [
            { key: 'hiss', ids: ['hiss', 'modulation_noise', 'auto_mute'] },
            {
              key: 'noiseReduction',
              ids: ['encoder', 'decoder', 'compander_mix'],
              inUse: (value) => value('encoder') !== OFF || value('decoder') >= 2,
            },
          ],
        },
        {
          key: 'echo',
          sections: [
            {
              key: 'echo',
              ids: [
                'echo',
                'echo_routing',
                'echo_time',
                'echo_sync',
                'echo_mix',
                'echo_feedback',
                'echo_offset',
              ],
              inUse: (value) => value('echo') !== OFF,
            },
            { key: 'echoTone', ids: ['echo_low_cut', 'echo_high_cut'] },
          ],
        },
      ],
    },
  ],
};

/** ⛔ The transport, as the hardware set's toggle key: lit while the tape is stopped. */
function TransportKey({
  param,
  index,
  onParam,
}: {
  readonly param: PanelParam;
  readonly index: number;
  readonly onParam: (index: number, value: number) => void;
}) {
  const { t } = useTranslation();
  const label = useControlLabel(param);
  const stopped = param.value >= 0.5;
  return (
    <span className="wavelyne-kit-field wavelyne-fp-switch">
      <span className="wavelyne-kit-eng" aria-hidden="true">
        {label}
      </span>
      <HardToggle
        on={stopped}
        label={t('m13Faces.tapeStop')}
        data-tip={t('m13Faces.tapeStop')}
        data-testid="tape-param-transport"
        onClick={() => onParam(index, stopped ? 0 : 1)}
      >
        <Glyph name="stop" size={16} />
      </HardToggle>
    </span>
  );
}

/** ⛔ The Tape's live strip, read while shown — its own component, so each read redraws it alone. */
function TapeLive({ device }: { readonly device: string }) {
  const { t } = useTranslation();
  const values = useDeviceReadings(device);
  const circuits = readingAt(values, TAPE_READING.circuitsDb);
  const transport = readingAt(values, TAPE_READING.transport);
  return (
    <LiveStrip label={t('m13Faces.live')} testId="tape-live">
      <LevelMeter
        label={t('m13Faces.in')}
        db={readingAt(values, TAPE_READING.inputDb)}
        testId="tape-in"
      />
      <LevelMeter
        label={t('m13Faces.out')}
        db={readingAt(values, TAPE_READING.outputDb)}
        testId="tape-out"
      />
      <LevelMeter
        label={t('m13Faces.tapeHit')}
        db={readingAt(values, TAPE_READING.tapeDb)}
        floor={-36}
        top={12}
        mark={0}
        testId="tape-hit"
      />
      <LevelMeter
        label={t('m13Faces.circuitsHit')}
        db={circuits}
        floor={-36}
        top={12}
        mark={0}
        testId="tape-circuits"
      />
      {circuits !== null && (
        <LedWord state={circuits > 0 ? 'warn' : 'off'} testId="tape-circuits-lamp">
          {circuits > 0 ? t('m13Faces.circuitsBending') : t('m13Faces.circuitsClean')}
        </LedWord>
      )}
      {transport !== null && (
        <LedWord state={transport > 0.001 ? 'on' : 'off'} testId="tape-reels">
          {t('m13Faces.reels', { percent: Math.round(transport * 100) })}
        </LedWord>
      )}
    </LiveStrip>
  );
}

interface Props {
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
}

export function TapeFace({ device, params, onParam }: Props) {
  const options: ControlOptions = {
    glyphs: { auto_gain: 'loudness', soft_clip: 'bolt', auto_mute: 'silence' },
    custom: {
      transport: (found) => (
        <TransportKey
          key="transport"
          param={found.param}
          index={found.index}
          onParam={onParam}
        />
      ),
    },
  };
  return (
    <ControlFace
      type="tape"
      params={params}
      onParam={onParam}
      layout={TAPE_LAYOUT}
      options={options}
      live={<TapeLive device={device} />}
    />
  );
}
