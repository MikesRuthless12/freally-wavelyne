/**
 * ⛔ **The network's picture, in words** — TASK-654: everything `NetworkPicture` draws, said (§ 9:
 * no meaning that lives only in a picture) — its accessible name, and the line under it. ⚠ No
 * React: each sentence is tested alone.
 */

import type { TFunction } from 'i18next';

import type { EchoReverbView } from '../../../bindings/EchoReverbView';

import { linesNamed } from './network';
import { GROUP, LINES, levelText, shareText, timeText } from './readings';

/** ⛔ How the lines hand their state on, in words: apart, swapping sides, or a ring of four. */
export function orderSaid(t: TFunction, order: readonly number[]): string {
  if (order.every((to, from) => to === from)) return t('echoReverbFace.orderApart');
  if (order.every((to, from) => to === (from ^ 1))) return t('echoReverbFace.orderSwap');
  return t('echoReverbFace.orderRing');
}

/** ⛔ How far the mix reaches and turns, in words. */
export function mixedSaid(t: TFunction, view: EchoReverbView): string {
  const turn = shareText(view.turn) ?? '';
  switch (Math.round(view.stages)) {
    case 1:
      return t('echoReverbFace.mixedPairs', { turn });
    case 2:
      return t('echoReverbFace.mixedFours', { turn });
    case 3:
      return t('echoReverbFace.mixedEights', { turn });
    default:
      return t('echoReverbFace.mixedAll', { turn });
  }
}

/** ⛔ Where the cuts sit, in words. */
export function cutsSaid(t: TFunction, cuts: string): string {
  switch (cuts) {
    case 'loop':
      return t('echoReverbFace.cutsLoop');
    case 'loopSteep':
      return t('echoReverbFace.cutsLoopSteep');
    case 'interleaved':
      return t('echoReverbFace.cutsInterleaved');
    default:
      return t('echoReverbFace.cutsOutput');
  }
}

/** The lines a list names, as the words say them: all sixteen, or `1, 2`. */
function linesSaid(t: TFunction, sides: readonly (number | null)[]): string {
  const named = linesNamed(sides);
  return named.length === LINES ? t('echoReverbFace.allLines') : named.join(', ');
}

/** ⛔ The picture's own sentence: everything it shows, in words. */
export function networkSentence(
  t: TFunction,
  view: EchoReverbView,
  mode: string,
  delayMs: number | null,
  levels: readonly (number | null)[] | null,
): string {
  const parts = [
    mode,
    t('echoReverbFace.fedLines', { lines: linesSaid(t, view.fed) }),
    t('echoReverbFace.heardLines', { lines: linesSaid(t, view.heard) }),
    orderSaid(t, view.order),
    mixedSaid(t, view),
  ];
  if (view.build !== null) {
    parts.push(t('echoReverbFace.builds', { turn: shareText(view.build) ?? '' }));
  }
  parts.push(cutsSaid(t, view.cuts));
  if (view.grows) parts.push(t('echoReverbFace.grows'));
  if (view.diffusion > 0) parts.push(t('echoReverbFace.diffused'));
  const lengths = view.lengths.filter((share) => Number.isFinite(share));
  if (delayMs !== null && lengths.length > 0) {
    parts.push(
      t('echoReverbFace.lengthsSaid', {
        shortest: timeText(Math.min(...lengths) * delayMs) ?? '',
        longest: timeText(Math.max(...lengths) * delayMs) ?? '',
      }),
    );
  }
  if (levels !== null) {
    const said = levels.map((level, group) =>
      t('echoReverbFace.groupLevel', {
        from: group * GROUP + 1,
        to: group * GROUP + GROUP,
        level: levelText(level) ?? '—',
      }),
    );
    parts.push(t('echoReverbFace.energySaid', { levels: said.join(', ') }));
  }
  return parts.join('. ');
}
