/**
 * ⛔ **What an envelope's parts are called, in the producer's own language.**
 *
 * ▶ Freally Handscore's editor already says every one of these in eighteen
 * languages, under the `score:envelope` namespace. ⚠ **Whole keys rather than
 * templates**, so the catalogue gate (`locales.test.ts`) sees every key it
 * must hold, and a name the backend adds without a translation reads as itself
 * rather than as a key.
 */

import { useTranslation } from 'react-i18next';

import type { Bend, LoopMode } from './shape';

/** An envelope's name — `amp`, `filter`, `pitch`, `pan` — as the face and the editor say it. */
export function useKindName(): (kind: string) => string {
  const { t } = useTranslation();
  return (kind) => {
    switch (kind) {
      case 'amp':
        return t('score:envelope.kind.amp');
      case 'filter':
        return t('score:envelope.kind.filter');
      case 'pitch':
        return t('score:envelope.kind.pitch');
      case 'pan':
        return t('score:envelope.kind.pan');
      default:
        return kind;
    }
  };
}

/** How a segment bends. */
export function useBendName(): (bend: Bend) => string {
  const { t } = useTranslation();
  return (bend) => {
    switch (bend) {
      case 'sCurve':
        return t('score:envelope.bends.sCurve');
      case 'step':
        return t('score:envelope.bends.step');
      default:
        return t('score:envelope.bends.tension');
    }
  };
}

/** How a held shape loops. */
export function useLoopName(): (mode: LoopMode) => string {
  const { t } = useTranslation();
  return (mode) => {
    switch (mode) {
      case 'forward':
        return t('score:envelope.loops.forward');
      case 'pingPong':
        return t('score:envelope.loops.pingPong');
      default:
        return t('score:envelope.loops.off');
    }
  };
}

/**
 * ⛔ **The starting shapes a `Shape` control offers past `Init`**, each with
 * the choice name the backend lists it under (`wavelyne_dsp::contour::
 * Starting::NAMES`). ⚠ The editor finds the index by that name rather than
 * assuming it, so a choice the backend moved is one this list stops offering
 * instead of one it sets wrongly.
 */
export const STARTING = [
  ['pluck', 'Pluck'],
  ['pad', 'Pad'],
  ['swell', 'Swell'],
  ['gate', 'Gate'],
  ['bounce', 'Bounce'],
] as const;
export type Starting = (typeof STARTING)[number][0];

/** A starting shape's name. */
export function useStartingName(): (shape: Starting) => string {
  const { t } = useTranslation();
  return (shape) => {
    switch (shape) {
      case 'pluck':
        return t('score:envelope.shapes.pluck');
      case 'pad':
        return t('score:envelope.shapes.pad');
      case 'swell':
        return t('score:envelope.shapes.swell');
      case 'gate':
        return t('score:envelope.shapes.gate');
      case 'bounce':
        return t('score:envelope.shapes.bounce');
    }
  };
}
