/**
 * ⛔ **The paper's colours** — Phase M4, TASK-391: Freally Handscore's printed page (its
 * `tokens.css`' `--paper*`, owner instruction 58), the same in both themes — paper is paper — and
 * the theme's own where the page defines the tokens.
 *
 * - the paper and its toner, warm off-white and near-black;
 * - the lit note: a dark Freally green head on a soft lime halo, and a dark green playhead —
 *   ⛔ green on the paper, never the theme's light green, which would vanish on it.
 */

import type { HighlightColours } from './highlight';
import type { SheetColours } from './engrave';

/** What a sheet is printed and lit in. */
export type PaperLook = SheetColours & HighlightColours & { paper: string };

/** Handscore's paper (`tokens.css` at `7949472`). */
/* eslint-disable no-restricted-syntax -- the printed page's paper and toner: printed paper, the
   same in both themes (a page's `--paper*` tokens, where it defines them, are worn instead) */
export const PAPER: PaperLook = {
  paper: '#f4efe3',
  ink: '#1b1a17',
  highlight: '#2d6a06',
  halo: 'rgba(121, 217, 32, 0.45)',
  playhead: '#2d6a06',
};
/* eslint-enable no-restricted-syntax */

/** The paper as the page's tokens say, each one Handscore's where the page has none. */
export function paperLook(css?: Pick<CSSStyleDeclaration, 'getPropertyValue'>): PaperLook {
  const colour = (name: string, fallback: string) => css?.getPropertyValue(name).trim() || fallback;
  return {
    paper: colour('--paper', PAPER.paper),
    ink: colour('--paper-ink', PAPER.ink),
    highlight: colour('--paper-highlight', PAPER.highlight),
    halo: colour('--paper-halo', PAPER.halo),
    playhead: colour('--paper-playhead', PAPER.playhead),
  };
}
