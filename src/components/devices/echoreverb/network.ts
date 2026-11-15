/**
 * ⛔⛔ **WHERE THE NETWORK'S PICTURE PUTS EACH THING** — TASK-654: Wavelyne Echo Reverb's sixteen
 * lines as the device wires them (`echo_reverb_view`), and the energy each four of them holds
 * (its readings). ⚠ No React: the geometry is tested alone.
 *
 * Read left to right, as the signal runs (in every language — a picture's time axis does not turn
 * round): where each line is FED, how lines hand their state to each other before the mix (the
 * sides swapping, a ring of four), each line's LENGTH as a share of the Delay, where it is HEARD,
 * the butterfly stages that MIX them (pairs, fours, eights, all sixteen; solid as they turn,
 * dashed while they leave the lines apart), and a METER for each four lines' energy.
 */

import type { EchoReverbView } from '../../../bindings/EchoReverbView';

import { GROUP, LINES } from './readings';

/** The picture's width and height, in its own units. */
export const WIDTH = 360;
export const ROW = 7;
/** ⚠ The gap between each four lines, so the groups the meters measure read as groups. */
export const GROUP_GAP = 6;
const TOP = 4;
export const HEIGHT = TOP * 2 + LINES * ROW + (LINES / GROUP - 1) * GROUP_GAP;

/** ⛔ The columns, left to right. */
export const X = {
  fed: 6,
  links: 28,
  bars: 34,
  barsWidth: 214,
  heard: 256,
  stages: 270,
  stageStep: 10,
  meters: 324,
  meterWidth: 26,
} as const;

/** A line's row: its centre, in the picture's units. */
export function yOfLine(line: number): number {
  return TOP + line * ROW + Math.floor(line / GROUP) * GROUP_GAP + ROW / 2;
}

/** ⛔ A line's bar, from the bars' start: its length as a share of the Delay (`0 ..= 1`). */
export function barEnd(share: number): number {
  const clamped = Number.isFinite(share) ? Math.min(1, Math.max(0, share)) : 0;
  return X.bars + clamped * X.barsWidth;
}

/** A link: line `from` hands its state to line `to` before the mix. */
export interface Link {
  readonly from: number;
  readonly to: number;
}

/**
 * ⛔ **The hand-overs the order makes**, each pair said once: a line that keeps its own state
 * draws nothing; two lines that swap draw one link.
 */
export function linksOf(order: readonly number[]): readonly Link[] {
  const links: Link[] = [];
  order.forEach((to, from) => {
    if (to === from || to < 0 || to >= order.length) return;
    if (order[to] === from && to < from) return;
    links.push({ from, to });
  });
  return links;
}

/** ⛔ A link's path: out of the lines' start on the one row, round, back in on the other. */
export function linkPath({ from, to }: Link): string {
  const [a, b] = [yOfLine(from), yOfLine(to)];
  const reach = X.links - 10;
  return `M${String(X.links)} ${a.toFixed(1)} C${String(reach)} ${a.toFixed(1)} ${String(reach)} ${b.toFixed(1)} ${String(X.links)} ${b.toFixed(1)}`;
}

/** One butterfly stage: the lines it mixes together, a span at a time, and how far it turns. */
export interface Stage {
  /** 1-based: 1 mixes pairs, 4 all sixteen. */
  readonly stage: number;
  /** How many lines each span mixes. */
  readonly span: number;
  /** How far it turns, a share of a whole turn (`0 ..= 1`). */
  readonly turn: number;
}

/** ⛔ **The stages the wiring mixes with** — the fourth at its own turn where the mode builds. */
export function stagesOf(view: EchoReverbView): readonly Stage[] {
  const count = Math.max(0, Math.min(4, Math.round(view.stages)));
  return Array.from({ length: count }, (_, at) => {
    const stage = at + 1;
    const turn = stage === 4 && view.build !== null ? view.build : view.turn;
    return { stage, span: 2 ** stage, turn: Math.min(1, Math.max(0, turn)) };
  });
}

/** ⛔ A stage's brackets: one for each span of lines it mixes, from its first row to its last. */
export function stagePath(stage: Stage): string {
  const x = X.stages + (stage.stage - 1) * X.stageStep;
  const parts: string[] = [];
  for (let first = 0; first < LINES; first += stage.span) {
    const [top, bottom] = [yOfLine(first) - 2, yOfLine(first + stage.span - 1) + 2];
    parts.push(
      `M${String(x - 3)} ${top.toFixed(1)}H${String(x)}V${bottom.toFixed(1)}H${String(x - 3)}`,
    );
  }
  return parts.join('');
}

/** ⚠ Under this share of a turn a stage leaves its lines apart, and is drawn dashed. */
export const APART = 0.02;

/** A group's meter: its well, and the height its energy fills from the bottom. */
export function meterBox(
  group: number,
  fill: number,
): {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly fillY: number;
  readonly fillHeight: number;
} {
  const top = yOfLine(group * GROUP) - ROW / 2 + 0.5;
  const bottom = yOfLine(group * GROUP + GROUP - 1) + ROW / 2 - 0.5;
  const height = bottom - top;
  const filled = Math.min(1, Math.max(0, fill)) * height;
  return {
    x: X.meters,
    y: top,
    width: X.meterWidth,
    height,
    fillY: bottom - filled,
    fillHeight: filled,
  };
}

/** ⛔ The lines a list of sides names, 1-based as the words say them: `1, 2`. */
export function linesNamed(sides: readonly (number | null)[]): readonly number[] {
  return sides.flatMap((side, line) => (side === null ? [] : [line + 1]));
}
