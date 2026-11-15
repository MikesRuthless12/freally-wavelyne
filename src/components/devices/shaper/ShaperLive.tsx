/**
 * ⛔⛔ **WHAT WAVELYNE SHAPER IS DOING NOW** — TASK-654: its own readings in a display strip (the
 * volume's gain, the pan's place, the filter's cutoff, the width, the time shaper's reach, the
 * bank slot last loaded, and a restart landing), a scope of the shown shaper's reading over the
 * last few seconds, and — for the pan and the width — the stereo field it leaves.
 *
 * ⛔ **Every figure is a measurement** the device reported after its block (`device_readings`) or
 * the engine measured (`useLiveFace`). Before the engine answers, nothing is drawn — never a resting
 * value that looks live. ⚠ With reduced motion the scope does not scroll; the strip's numbers carry
 * the reading.
 */

import { useTranslation } from 'react-i18next';

import { NEED_STEREO } from '../../../lib/faceBridge';
import { useLiveFace } from '../../../state/faces';
import { Display, LedWord } from '../../kit/Panel';
import { Vectorscope } from '../LiveFace';
import { SLOT_NOTES, unit } from './curveMath';
import { READING, readingAt, useReading, useShaperLiveOf } from './live';

/** The scope's box. */
const WIDE = 300;
const TALL = 60;

/** A gain as decibels. */
function decibels(gain: number): string {
  return gain <= 1e-6 ? '−∞ dB' : `${(20 * Math.log10(gain)).toFixed(1)} dB`;
}

/** A frequency, in hertz or kilohertz. */
function hertz(hz: number): string {
  return hz >= 1000 ? `${(hz / 1000).toFixed(2)} kHz` : `${Math.round(hz)} Hz`;
}

/** ⛔ Which reading is the shown kind's, and where it sits on the scope (0 → 1). */
const SCOPED: Readonly<Record<string, { at: number; level: (value: number) => number }>> = {
  volume: {
    at: READING.volume,
    level: (gain) => unit((20 * Math.log10(Math.max(gain, 1e-6)) + 48) / 60),
  },
  pan: { at: READING.pan, level: (place) => unit((place + 1) / 2) },
  filter: {
    at: READING.cutoff,
    level: (hz) => unit(Math.log(Math.max(hz, 20) / 20) / Math.log(1000)),
  },
  width: { at: READING.width, level: (width) => unit(width / 2) },
  time: { at: READING.time, level: unit },
};

/** ⛔ The scope of one reading over its recent past, oldest at the start. */
function ReadingScope({
  past,
  at,
  level,
  label,
}: {
  readonly past: readonly (readonly number[])[];
  readonly at: number;
  readonly level: (value: number) => number;
  readonly label: string;
}) {
  const values = past.map((values) => readingAt(values, at));
  if (values.every((value) => value === null) || values.length < 2) return null;
  const last = values.length - 1;
  // ⚠ A block with no reading breaks the line rather than bridging it.
  let pen = 'M';
  const steps: string[] = [];
  values.forEach((value, index) => {
    if (value === null) {
      pen = 'M';
      return;
    }
    const x = ((index / last) * WIDE).toFixed(1);
    const y = ((1 - level(value)) * TALL).toFixed(1);
    steps.push(`${pen}${x},${y}`);
    pen = 'L';
  });
  const path = steps.join(' ');
  return (
    <svg
      className="wavelyne-shaper-scope"
      viewBox={`0 0 ${WIDE} ${TALL}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
      data-testid="shaper-scope"
    >
      <path
        className="wavelyne-shaper-scope-line"
        d={path}
        vectorEffect="non-scaling-stroke"
        data-testid="shaper-scope-line"
      />
    </svg>
  );
}

export function ShaperLiveView({
  device,
  kind,
  reduced,
}: {
  readonly device: string;
  /** The kind the editor shows. */
  readonly kind: string;
  readonly reduced: boolean;
}) {
  const { t } = useTranslation();
  const stereo = kind === 'pan' || kind === 'width';
  // ⚠ The stereo field is asked for only while the pan or the width is shown.
  const field = useLiveFace(stereo ? device : undefined, NEED_STEREO);
  const live = useShaperLiveOf(device);
  if (live === null) return null;
  const now = live.now;
  const value = (at: number) => readingAt(now, at);
  const volume = value(READING.volume);
  const pan = value(READING.pan);
  const cutoff = value(READING.cutoff);
  const width = value(READING.width);
  const time = value(READING.time);
  const slot = value(READING.bank);
  const hit = value(READING.trigger);
  const dash = '—';
  const readouts = [
    {
      label: t('shaperFace.live.gain'),
      value: volume === null ? dash : decibels(volume),
      testId: 'shaper-live-gain',
    },
    {
      label: t('shaperFace.live.pan'),
      value: pan === null ? dash : `${Math.round(pan * 100)} %`,
      testId: 'shaper-live-pan',
    },
    {
      label: t('shaperFace.live.cutoff'),
      value: cutoff === null ? dash : hertz(cutoff),
      testId: 'shaper-live-cutoff',
    },
    {
      label: t('shaperFace.live.width'),
      value: width === null ? dash : `${Math.round(width * 100)} %`,
      testId: 'shaper-live-width',
    },
    {
      label: t('shaperFace.live.time'),
      value: time === null ? dash : `${Math.round(unit(time) * 100)} %`,
      testId: 'shaper-live-time',
    },
    {
      label: t('shaperFace.live.slot'),
      value: slot === null || slot < 0 ? dash : (SLOT_NOTES[Math.round(slot)] ?? dash),
      testId: 'shaper-live-slot',
    },
  ];
  const scoped = SCOPED[kind];
  return (
    <div className="wavelyne-shaper-live" data-testid="shaper-live">
      <Display label={t('shaperFace.live.label')} readouts={readouts} testId="shaper-live-strip" />
      <LedWord state={hit !== null && hit >= 0.5 ? 'on' : 'off'} testId="shaper-live-hit">
        {t('shaperFace.live.hit')}
      </LedWord>
      {scoped !== undefined && !reduced ? (
        <ReadingScope
          past={live.past}
          at={scoped.at}
          level={scoped.level}
          label={t('shaperFace.live.scope', { name: t(`shaperFace.kinds.${kind}`) })}
        />
      ) : null}
      {stereo && field !== undefined && field.scope.length > 0 ? (
        <Vectorscope live={field} label={t('shaperFace.live.stereo')} />
      ) : null}
    </div>
  );
}

/** The editor's box, as `CurveEditor` draws it. */
const EDITOR_WIDE = 1000;
const EDITOR_TALL = 400;

/**
 * ⛔ **The playhead: the engine's own phase** of the first shaper on in the chain (its reading),
 * over the editor — drawn again as it moves, alone. ⚠ Nothing before the engine reports one.
 */
export function LivePlayhead({ device }: { readonly device: string }) {
  const at = useReading(device, READING.position);
  if (at === null) return null;
  const x = unit(at) * EDITOR_WIDE;
  return (
    <svg
      className="wavelyne-shaper-plot"
      viewBox={`0 0 ${EDITOR_WIDE} ${EDITOR_TALL}`}
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <line
        className="wavelyne-shaper-playhead"
        x1={x}
        x2={x}
        y1={0}
        y2={EDITOR_TALL}
        vectorEffect="non-scaling-stroke"
        data-testid="shaper-playhead"
      />
    </svg>
  );
}
