/**
 * ⛔⛔ **A SPECTRAL OSCILLATOR'S MASK, DRAWN OVER ITS SPECTRUM** — TASK-674 (TASK-666's drawn
 * mask, the face's half).
 *
 * - **The spectrum** is what the oscillator resynthesises, measured across the mask's ten octaves
 *   around the spectral filter's cutoff (`wavetable_spectrum`): its own sample averaged, or its
 *   table's frame played at middle C. A source whose spectrum moves as it plays (a picture, the
 *   harmonics) has none to draw, and the pad says so.
 * - **The mask** is sixty-four gains across those octaves (`0 ..= 255`, silence to unity). Drag
 *   across the pad to paint it — one edit (`spectralMask`) when the press lets go; a point
 *   chosen and its gain typed is the keyboard's way. *Flat* passes everything; *Take the mask
 *   off* removes it.
 *
 * ⚠ The mask is heard where the oscillator's *Spectral Filter* is *Drawn Mask*; the pad says so
 * while it is not.
 */

import { useEffect, useRef, useState, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';

import type { PatchEdit } from '../../../bindings/PatchEdit';
import type { PatchView } from '../../../bindings/PatchView';
import { IconButton } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { Group } from '../../kit/Panel';
import { useFace, valueOf } from './face';
import { osc } from './layout';
import { useSpectrum } from './reads';

/** Points in a drawn mask (`MASK_POINTS`). */
export const MASK_POINTS = 64;
/** The picture's own units. */
const WIDTH = 512;
const HEIGHT = 140;
/** The spectrum's floor and ceiling, dB. */
const FLOOR_DB = -96;
const CEILING_DB = 0;
/** The *Spectral Filter* choice that hears the mask. */
const DRAWN_MASK = 'Drawn Mask';

/** ⛔ A mask painted from point `from` to point `to` (inclusive), each between `a` and `b`. */
function painted(
  mask: readonly number[],
  from: number,
  to: number,
  a: number,
  b: number,
): number[] {
  const [low, high] = from <= to ? [from, to] : [to, from];
  const [first, last] = from <= to ? [a, b] : [b, a];
  return mask.map((value, at) => {
    if (at < low || at > high) return value;
    const share = high === low ? 1 : (at - low) / (high - low);
    return Math.max(0, Math.min(255, Math.round((last - first) * share + first)));
  });
}

/** The frequency of mask point `at`, Hz. */
function hzOf(cutoff: number, octaves: number, at: number): number {
  return cutoff * 2 ** ((at / (MASK_POINTS - 1) - 0.5) * octaves);
}

interface Props {
  /** Which oscillator, `1 ..= 3`. */
  readonly n: number;
  /** What the spectrum is measured from, so it is read again when it moves. */
  readonly revision: string;
  readonly patch: PatchView | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}

/** ⛔⛔ **The mask.** */
export function MaskDraw({ n, revision, patch, edit }: Props) {
  const { t } = useTranslation();
  const { track, device, byId } = useFace();
  const oscillator = n - 1;
  const stored = patch?.masks[oscillator] ?? null;
  const spectrum = useSpectrum(track, device, oscillator, revision);
  const [held, setHeld] = useState<readonly number[] | null>(stored);
  const [chosen, setChosen] = useState(0);
  const last = useRef<{ readonly at: number; readonly value: number } | null>(null);
  useEffect(() => setHeld(stored), [stored]);
  const stem = `wt-osc${String(n)}-mask`;
  const filter = byId.get(osc(n, 'spectral_filter'))?.param;
  const heard = filter?.choices[Math.round(filter.value)] === DRAWN_MASK;
  const cutoff = spectrum?.cutoff ?? valueOf(byId, osc(n, 'spectral_cutoff'), 1_000);
  const octaves = spectrum?.octaves ?? 10;
  const mask = held ?? Array.from({ length: MASK_POINTS }, () => 255);

  const send = (next: readonly number[] | null) => {
    setHeld(next);
    void edit({
      op: 'spectralMask',
      oscillator,
      ...(next === null ? {} : { mask: [...next] }),
    });
  };
  const under = (event: PointerEvent<SVGSVGElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    if (box.width <= 0 || box.height <= 0) return null;
    const x = (event.clientX - box.left) / box.width;
    const y = 1 - (event.clientY - box.top) / box.height;
    return {
      at: Math.max(0, Math.min(MASK_POINTS - 1, Math.round(x * (MASK_POINTS - 1)))),
      value: Math.max(0, Math.min(255, Math.round(y * 255))),
    };
  };
  const onDown = (event: PointerEvent<SVGSVGElement>) => {
    if (event.button !== 0) return;
    const hit = under(event);
    if (hit === null) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    last.current = hit;
    setChosen(hit.at);
    setHeld(painted(mask, hit.at, hit.at, hit.value, hit.value));
  };
  const onMove = (event: PointerEvent<SVGSVGElement>) => {
    const from = last.current;
    if (from === null) return;
    const hit = under(event);
    if (hit === null) return;
    // ⚠ Painted between the last point and this one, so a quick stroke leaves no gaps.
    setHeld((was) => painted(was ?? mask, from.at, hit.at, from.value, hit.value));
    last.current = hit;
  };
  const onUp = () => {
    if (last.current === null) return;
    last.current = null;
    send(mask);
  };

  const toX = (at: number) => (at / (MASK_POINTS - 1)) * WIDTH;
  const toY = (value: number) => (1 - value / 255) * HEIGHT;
  const dbY = (db: number) =>
    ((CEILING_DB - Math.max(FLOOR_DB, Math.min(CEILING_DB, db))) / (CEILING_DB - FLOOR_DB)) *
    HEIGHT;
  const measured = spectrum !== null && spectrum.db.length >= 2;
  const spectrumPath = measured
    ? `M0,${String(HEIGHT)} ${spectrum.db
        .map(
          (db, k) =>
            `L${((k / (spectrum.db.length - 1)) * WIDTH).toFixed(1)},${dbY(db).toFixed(1)}`,
        )
        .join(' ')} L${String(WIDTH)},${String(HEIGHT)} Z`
    : null;
  const maskPath = `M${mask.map((value, at) => `${toX(at).toFixed(1)},${toY(value).toFixed(1)}`).join(' L')}`;
  const point = mask[chosen] ?? 255;

  return (
    <Group label={t('wavetable.mask.label')} testId={stem}>
      {!heard && (
        <p className="wavelyne-wt-note" data-testid={`${stem}-unheard`}>
          {t('wavetable.mask.unheard')}
        </p>
      )}
      {spectrum !== null && !measured && (
        <p className="wavelyne-wt-note" data-testid={`${stem}-no-spectrum`}>
          {t('wavetable.mask.noSpectrum')}
        </p>
      )}
      <svg
        className="wavelyne-wt-line wavelyne-wt-draw-pad"
        viewBox={`0 0 ${String(WIDTH)} ${String(HEIGHT)}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={`${t('wavetable.mask.pad', {
          n,
          low: Math.round(hzOf(cutoff, octaves, 0)),
          high: Math.round(hzOf(cutoff, octaves, MASK_POINTS - 1)),
        })}. ${t('wavetable.mask.hint')}`}
        data-testid={`${stem}-pad`}
        data-drawn={held === null ? 'false' : 'true'}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
        onPointerCancel={onUp}
      >
        {spectrumPath !== null && (
          <path
            className="wavelyne-wt-spectrum"
            data-testid={`${stem}-spectrum`}
            data-source={spectrum?.source}
            d={spectrumPath}
          />
        )}
        <line
          className="wavelyne-wt-line-mark"
          data-kind="cutoff"
          x1={WIDTH / 2}
          x2={WIDTH / 2}
          y1={0}
          y2={HEIGHT}
        />
        <path className="wavelyne-wt-line-path" data-testid={`${stem}-line`} d={maskPath} />
        <circle className="wavelyne-wt-point" cx={toX(chosen)} cy={toY(point)} r={4} />
      </svg>
      <div className="wavelyne-wt-controls wavelyne-wt-shape-fields">
        <NumberField
          label={t('wavetable.mask.point')}
          value={chosen + 1}
          min={1}
          max={MASK_POINTS}
          width="5em"
          testId={`${stem}-point`}
          onCommit={(value) => setChosen(value - 1)}
        />
        <span className="wavelyne-wt-readout" data-testid={`${stem}-hz`}>
          {t('wavetable.mask.at', { hz: Math.round(hzOf(cutoff, octaves, chosen)) })}
        </span>
        <NumberField
          label={t('wavetable.mask.gain')}
          value={Math.round((point / 255) * 1_000) / 10}
          min={0}
          max={100}
          step={0.1}
          unit="%"
          width="7em"
          testId={`${stem}-gain`}
          onCommit={(value) => {
            const gain = Math.round((value / 100) * 255);
            send(painted(mask, chosen, chosen, gain, gain));
          }}
        />
        <IconButton
          glyph="refresh"
          size="sm"
          label={t('wavetable.mask.flat')}
          testId={`${stem}-flat`}
          onClick={() => send(Array.from({ length: MASK_POINTS }, () => 255))}
        />
        <IconButton
          glyph="erase"
          size="sm"
          label={t('wavetable.mask.takeOff')}
          testId={`${stem}-off`}
          disabled={held === null}
          onClick={() => send(null)}
        />
      </div>
    </Group>
  );
}
