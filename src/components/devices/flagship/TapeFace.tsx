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

import { ControlFace } from './ControlFace';
import { useControlLabel, type ControlOptions } from './controls';
import { TAPE_LAYOUT, TAPE_READING } from './layouts';
import { LevelMeter, LiveStrip } from './Meters';
import { readingAt, useDeviceReadings } from './useDeviceReadings';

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
        <TransportKey key="transport" param={found.param} index={found.index} onParam={onParam} />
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
