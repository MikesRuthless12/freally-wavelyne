/**
 * ⛔⛔ **THE NETWORK, AS THE DEVICE WIRES IT, AND WHAT IT HOLDS NOW** — TASK-654: Wavelyne Echo
 * Reverb's sixteen lines for the mode chosen (`echo_reverb_view`: the device's own table, at the
 * Warp and Density stored) and each four lines' energy from its readings (`device_readings`).
 *
 * ⛔ Drawn only from what the engine answered: no wiring before the device has said it, no meter
 * before a reading — never a resting picture that looks live. Every shape is said in words too
 * (§ 9: no meaning that lives only in a picture), and a side is told by shape (filled, hollow),
 * never by colour alone.
 */

import { useTranslation } from 'react-i18next';

import type { EchoReverbView } from '../../../bindings/EchoReverbView';

import {
  APART,
  HEIGHT,
  WIDTH,
  X,
  barEnd,
  linkPath,
  linksOf,
  meterBox,
  stagePath,
  stagesOf,
  yOfLine,
} from './network';
import { GROUP, READINGS, energies, levelText, meterFill, readingAt } from './readings';
import { cutsSaid, mixedSaid, networkSentence, orderSaid } from './said';

/** ⛔ A side's mark: the left filled, the right hollow — a shape as well as a colour. */
function SideMark({
  kind,
  side,
  line,
}: {
  readonly kind: 'fed' | 'heard';
  readonly side: number;
  readonly line: number;
}) {
  const y = yOfLine(line);
  const filled = side === 0;
  if (kind === 'fed') {
    const x = X.fed;
    return (
      <path
        className="wavelyne-echoreverb-mark"
        data-side={filled ? 'left' : 'right'}
        d={`M${String(x - 3)} ${(y - 3).toFixed(1)}L${String(x + 3)} ${y.toFixed(1)}L${String(x - 3)} ${(y + 3).toFixed(1)}Z`}
      />
    );
  }
  return (
    <circle
      className="wavelyne-echoreverb-mark"
      data-side={filled ? 'left' : 'right'}
      cx={X.heard}
      cy={y}
      r={2.5}
    />
  );
}

export function NetworkPicture({
  view,
  readings,
  mode,
  testId,
}: {
  /** The device's wiring, or `null` before it has answered. */
  readonly view: EchoReverbView | null;
  /** Its readings, or `null` before any. */
  readonly readings: readonly number[] | null;
  /** The mode's name, as the Mode control shows it. */
  readonly mode: string;
  readonly testId: string;
}) {
  const { t } = useTranslation();
  if (view === null || view.lengths.length === 0) return null;
  const levels = energies(readings);
  const delayMs = readingAt(readings, READINGS.delayMs);
  const stages = stagesOf(view);

  return (
    <figure className="wavelyne-echoreverb-network" data-testid={testId}>
      <figcaption className="wavelyne-kit-eng">{t('echoReverbFace.network')}</figcaption>
      <svg
        viewBox={`0 0 ${String(WIDTH)} ${String(HEIGHT)}`}
        role="img"
        aria-label={networkSentence(t, view, mode, delayMs, levels)}
        data-testid={`${testId}-picture`}
      >
        {linksOf(view.order).map((link) => (
          <path
            key={`${String(link.from)}-${String(link.to)}`}
            className="wavelyne-echoreverb-link"
            d={linkPath(link)}
            data-testid={`${testId}-link-${String(link.from)}`}
          />
        ))}
        {view.lengths.map((share, line) => (
          <line
            key={line}
            className="wavelyne-echoreverb-bar"
            x1={X.bars}
            x2={barEnd(share)}
            y1={yOfLine(line)}
            y2={yOfLine(line)}
            data-testid={`${testId}-line-${String(line)}`}
          />
        ))}
        {view.fed.map((side, line) =>
          side === null ? null : (
            <SideMark key={`f${String(line)}`} kind="fed" side={side} line={line} />
          ),
        )}
        {view.heard.map((side, line) =>
          side === null ? null : (
            <SideMark key={`h${String(line)}`} kind="heard" side={side} line={line} />
          ),
        )}
        {stages.map((stage) => (
          <path
            key={stage.stage}
            className="wavelyne-echoreverb-stage"
            data-apart={stage.turn < APART}
            d={stagePath(stage)}
            data-testid={`${testId}-stage-${String(stage.stage)}`}
          />
        ))}
        {levels?.map((level, group) => {
          const box = meterBox(group, meterFill(level));
          return (
            <g key={group} data-testid={`${testId}-meter-${String(group)}`}>
              <title>
                {t('echoReverbFace.groupLevel', {
                  from: group * GROUP + 1,
                  to: group * GROUP + GROUP,
                  level: levelText(level) ?? '—',
                })}
              </title>
              <rect
                className="wavelyne-echoreverb-well"
                x={box.x}
                y={box.y}
                width={box.width}
                height={box.height}
              />
              <rect
                className="wavelyne-echoreverb-fill"
                x={box.x}
                y={box.fillY}
                width={box.width}
                height={box.fillHeight}
                data-testid={`${testId}-fill-${String(group)}`}
              />
            </g>
          );
        })}
      </svg>
      <p className="wavelyne-echoreverb-said" data-testid={`${testId}-said`}>
        {[orderSaid(t, view.order), mixedSaid(t, view), cutsSaid(t, view.cuts)].join(' · ')}
      </p>
      <ul className="wavelyne-echoreverb-legend" aria-hidden="true">
        <li>
          <svg viewBox="0 0 12 12" className="wavelyne-echoreverb-key">
            <path className="wavelyne-echoreverb-mark" data-side="left" d="M3 3L9 6L3 9Z" />
          </svg>
          {t('echoReverbFace.legendFedLeft')}
        </li>
        <li>
          <svg viewBox="0 0 12 12" className="wavelyne-echoreverb-key">
            <path className="wavelyne-echoreverb-mark" data-side="right" d="M3 3L9 6L3 9Z" />
          </svg>
          {t('echoReverbFace.legendFedRight')}
        </li>
        <li>
          <svg viewBox="0 0 12 12" className="wavelyne-echoreverb-key">
            <circle className="wavelyne-echoreverb-mark" data-side="left" cx={6} cy={6} r={2.5} />
          </svg>
          {t('echoReverbFace.legendHeardLeft')}
        </li>
        <li>
          <svg viewBox="0 0 12 12" className="wavelyne-echoreverb-key">
            <circle className="wavelyne-echoreverb-mark" data-side="right" cx={6} cy={6} r={2.5} />
          </svg>
          {t('echoReverbFace.legendHeardRight')}
        </li>
        {levels !== null && (
          <li>
            <svg viewBox="0 0 12 12" className="wavelyne-echoreverb-key">
              <rect className="wavelyne-echoreverb-fill" x={3} y={2} width={6} height={8} />
            </svg>
            {t('echoReverbFace.legendEnergy')}
          </li>
        )}
      </ul>
    </figure>
  );
}
