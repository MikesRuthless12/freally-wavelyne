/**
 * ⛔⛔ **WAVELYNE TUNE'S FACE** — TASK-1340.8 (Freally Takelight's tuner, remade in Wavelyne).
 *
 * What the panel's knobs cannot say: the note the voice is singing and how far off it is, and the
 * note Tune pulls it to — read live (`tune_view`) on the faces' one loop while the face is shown
 * (`usePolled`: drawn again only when the answer changes, never in a hidden window).
 *
 * - **Never a number made up**: nothing sung says so; a note is the nearest of the key the producer
 *   chose (no key is heard from audio, 2026-12-05).
 * - ⛔ **Accessibility, really good**: every figure is text, and the cents bar (a picture) carries
 *   the same words as its label; a cent's sign is a word as well as a colour.
 */

import { useTranslation } from 'react-i18next';

import type { TuneView } from '../../bindings/TuneView';
import { pitchName } from '../../lib/notes';
import { usePolled } from './m12faces/live';

import './tune.css';

/** The cents bar's reach either way. */
const REACH = 50;
/** The bar's drawn width and height. */
const WIDTH = 200;
const HEIGHT = 16;

/** Cents between the pitch sung and the note it is pulled to, rounded. */
function centsOff(sung: number, target: number): number {
  return Math.round((sung - target) * 100);
}

export function TuneFace({ device }: { readonly device: string }) {
  const { t } = useTranslation();
  const view = usePolled<TuneView | null>('tune_view', { device });
  const heard = view !== null && view.voiced && view.sung !== null;
  const target = view?.target ?? null;
  const cents = heard && target !== null ? centsOff(view.sung ?? target, target) : null;
  const sungNote = heard ? pitchName(Math.round(view.sung ?? 0)) : null;
  const targetNote = target === null ? null : pitchName(target);
  const said =
    cents === null || targetNote === null
      ? t('tuneFace.nothing')
      : t('tuneFace.off', { cents: Math.abs(cents), note: targetNote, way: wayOf(t, cents) });
  // ⚠ Where the mark sits across the bar: 0 in the middle, ±50 cents at the ends.
  const x =
    cents === null
      ? WIDTH / 2
      : ((Math.max(-REACH, Math.min(REACH, cents)) + REACH) / (2 * REACH)) * WIDTH;

  return (
    <div className="wavelyne-tune-face" data-testid="tune-face">
      <p className="wavelyne-tune-sung" data-testid="tune-sung">
        {sungNote === null ? t('tuneFace.nothing') : t('tuneFace.sung', { note: sungNote })}
      </p>
      <p className="wavelyne-tune-target" data-testid="tune-target">
        {targetNote === null ? t('tuneFace.noTarget') : t('tuneFace.target', { note: targetNote })}
      </p>
      <svg
        className="plot-screen wavelyne-tune-bar"
        viewBox={`0 0 ${String(WIDTH)} ${String(HEIGHT)}`}
        role="img"
        aria-label={said}
        data-testid="tune-bar"
        data-cents={cents === null ? '' : String(cents)}
      >
        <line className="plot-grid" x1={WIDTH / 2} y1={0} x2={WIDTH / 2} y2={HEIGHT} />
        {cents === null ? null : (
          <rect
            className="plot-line"
            x={Math.round(x) - 1}
            y={2}
            width={2}
            height={HEIGHT - 4}
            data-testid="tune-mark"
          />
        )}
      </svg>
      <p className="wavelyne-tune-said" data-testid="tune-said">
        {said}
      </p>
    </div>
  );
}

/** ⛔ The sign of a cent as a word, never by colour alone. */
function wayOf(t: (key: string) => string, cents: number): string {
  if (cents > 0) return t('tuneFace.sharp');
  if (cents < 0) return t('tuneFace.flat');
  return t('tuneFace.onIt');
}
