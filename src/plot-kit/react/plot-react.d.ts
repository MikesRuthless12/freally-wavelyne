/**
 * The Freally plot kit's React layer, typed. See `plot-react.js` for what each piece draws.
 * ⛔ Synced, never edited (`check-plot-kit.mjs`).
 */

import type { ReactElement, ReactNode } from 'react';

import type { HzMark, InkKind, Mark, Point, Row, Spaced } from '../core/plot.js';

/** A figure on a screen's head: its word and its value. */
export interface PlotReadout {
  readonly key: string;
  readonly label: string;
  readonly value: string;
}

/** One filled part of a shape: its outline and the ink it is filled from (`inkUrl(inks, kind)`). */
export interface PlotFill {
  readonly d: string;
  readonly ink: string;
  /** What the part is, as the app names it (`data-part`). */
  readonly part?: string | undefined;
}

/** A ruler's mark: where it stands, its value, its words, and whether it keeps them. */
export type RulerMark = Spaced<Mark & { readonly text?: string | undefined }> | Spaced<HzMark>;

export function usePlotInks(): string;

export function Screen(props: {
  readonly title: string;
  /** What the picture shows, in words, for a reader. */
  readonly label: string;
  readonly readouts?: readonly PlotReadout[] | undefined;
  readonly legend?: ReactNode;
  /** `large` (its head and figures shown) or `small` (the drawing alone). */
  readonly size?: 'large' | 'small' | undefined;
  /** A held moment (frozen, paused): the drawing dimmed. */
  readonly held?: boolean | undefined;
  /** The word that says it is held, on the head. */
  readonly heldWord?: string | undefined;
  /** `tight` for a narrow screen: each figure on the head as wide as its own digits. */
  readonly fit?: 'tight' | undefined;
  /** The screen's own ink: any CSS colour. */
  readonly accent?: string | undefined;
  readonly testId?: string | undefined;
  readonly className?: string | undefined;
  readonly children?: ReactNode;
}): ReactElement;

export function Plot(props: {
  readonly width: number;
  readonly height: number;
  readonly testId?: string | undefined;
  readonly children?: ReactNode;
}): ReactElement;

export function Inks(props: {
  /** The plot's prefix: `usePlotInks()`. */
  readonly inks: string;
  readonly top: number;
  readonly foot: number;
  readonly centre?: number | undefined;
  readonly zero?: number | undefined;
  readonly soft?: boolean | undefined;
}): ReactElement;

export function Rows(props: {
  readonly rows: readonly Row[];
  readonly x0: number;
  readonly width: number;
  readonly gutter?: number | undefined;
  readonly testId?: string | undefined;
}): ReactElement;

export function Uprights(props: {
  readonly xs: readonly number[];
  readonly x0: number;
  readonly height: number;
  readonly testId?: string | undefined;
}): ReactElement;

export function Ruler(props: {
  readonly marks: readonly RulerMark[];
  readonly x0: number;
  readonly y: number;
  readonly width: number;
  readonly testId?: string | undefined;
}): ReactElement;

export function Shape(props: {
  readonly points: readonly Point[];
  readonly fills?: readonly PlotFill[] | undefined;
  /** The lit line, where it is not the smooth curve through `points`. */
  readonly line?: string | undefined;
  readonly weight?: 'fine' | undefined;
  readonly kind?: 'dotted' | undefined;
  readonly testId?: string | undefined;
}): ReactElement | null;

export function Now(props: {
  readonly x: number;
  readonly y: number;
  readonly r?: number | undefined;
  readonly testId?: string | undefined;
}): ReactElement;

export function Ladder(props: {
  readonly x: number;
  readonly height: number;
  /** How much is lit, 0 to 1. */
  readonly share?: number | null | undefined;
  /** A level, dBFS: a level meter's cells (in place of `share`). */
  readonly db?: number | null | undefined;
  /** How many of its top cells warn. */
  readonly hot?: number | undefined;
  readonly width?: number | undefined;
  readonly testId?: string | undefined;
}): ReactElement;

export function Waiting(props: {
  readonly width: number;
  readonly height: number;
  readonly words: string;
  readonly testId?: string | undefined;
}): ReactElement;

export function BarsUp(props: {
  readonly values: readonly number[];
  readonly x0: number;
  readonly width: number;
  readonly foot: number;
  readonly y: (value: number) => number;
  readonly inks: string;
  readonly gap?: number | undefined;
  readonly testId?: string | undefined;
}): ReactElement;

export function BarsAcross(props: {
  readonly values: readonly number[];
  readonly x0: number;
  readonly width: number;
  readonly top: number;
  readonly most: number;
  readonly row?: number | undefined;
  readonly gap?: number | undefined;
  readonly testId?: string | undefined;
}): ReactElement;

export function barsAcrossHeight(count: number, row?: number, gap?: number): number;

export function Ring(props: {
  readonly cx: number;
  readonly cy: number;
  readonly r: number;
  readonly share: number;
  readonly stroke?: number | undefined;
  readonly testId?: string | undefined;
  readonly children?: ReactNode;
}): ReactElement;

export function Wave(props: {
  /** Each slice's highest sample, −1 to 1 (or its loudest, 0 to 1, with no `lows`). */
  readonly highs: readonly number[];
  /** Each slice's lowest sample, −1 to 1; left out, drawn the same both ways. */
  readonly lows?: readonly number[] | null | undefined;
  /** Each slice's loudness (RMS), 0 to 1: the bright body inside the band. */
  readonly body?: readonly number[] | null | undefined;
  readonly x0: number;
  readonly width: number;
  readonly mid: number;
  readonly half: number;
  /** How much has played, 0 to 1; left out, the whole wave is lit and there is no playhead. */
  readonly played?: number | null | undefined;
  readonly inks: string;
  readonly testId?: string | undefined;
}): ReactElement | null;

export function inkId(prefix: string, kind: InkKind): string;
export function inkUrl(prefix: string, kind: InkKind): string;
