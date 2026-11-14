/**
 * ⛔ **The wavetable editor's commands, as the seam carries them** — the TypeScript mirror of
 * `wavelyne_dsp::devices::wavetable::tables::editor::Command` (serde: tagged by `op`, camelCase),
 * which carries no TypeScript binding of its own. ⚠ Held to the Rust by its own test
 * (`commands_cross_the_seam_as_json`) and by `editor.test.tsx`'s shapes.
 */

export type MirrorBy = 'none' | 'mirrored' | 'inverted';
export type SegmentBy = 'line' | 'hold' | 'smooth';
export type ToolBy =
  'flat' | 'sine' | 'halfSine' | 'quarterRise' | 'quarterFall' | 'slopeUp' | 'slopeDown' | 'noise';
export type SortBy = 'brightness' | 'loudness' | 'fundamental' | 'richness';
export type MorphBy = 'crossfade' | 'spectral' | 'aligned' | 'magnitudes' | 'harmonic';

/** A process, by its kind and what it takes. */
export type ProcessBy =
  | { readonly kind: 'normaliseEach' }
  | { readonly kind: 'normaliseTogether' }
  | { readonly kind: 'removeDc' }
  | { readonly kind: 'reverse' }
  | { readonly kind: 'invert' }
  | { readonly kind: 'zeroCrossing' }
  | { readonly kind: 'fadeEdges'; readonly width: number }
  | { readonly kind: 'smoothWrap'; readonly width: number }
  | { readonly kind: 'lowPass'; readonly keep: number }
  | { readonly kind: 'reduceRate'; readonly factor: number }
  | { readonly kind: 'removeFundamental' }
  | { readonly kind: 'removeBelow'; readonly harmonic: number }
  | { readonly kind: 'zeroPhasesBelow'; readonly harmonic: number }
  | { readonly kind: 'halveFrames' }
  | { readonly kind: 'doubleFrames' }
  | { readonly kind: 'pulseWidth'; readonly frames: number }
  | { readonly kind: 'copySpectrum'; readonly from: number }
  | { readonly kind: 'copyPhases'; readonly from: number }
  | { readonly kind: 'blurPartials'; readonly radius: number }
  | { readonly kind: 'blurFrames'; readonly radius: number }
  | { readonly kind: 'blurPhases'; readonly radius: number }
  | { readonly kind: 'blurPhaseFrames'; readonly radius: number };

/** How audio becomes a table. */
export type ImportBy =
  | { readonly kind: 'cycles' }
  | { readonly kind: 'average' }
  | { readonly kind: 'resynthesis' }
  | { readonly kind: 'spectral' }
  | { readonly kind: 'size'; readonly samples: number }
  | { readonly kind: 'singleCycle' };

/** One drawn point. */
export interface DrawPoint {
  readonly x: number;
  readonly y: number;
  readonly curve?: number;
  readonly segment?: SegmentBy;
}

/** ⛔ A command to the editor. `frame` absent means the whole table. */
export type EditorCommand =
  | { readonly op: 'new'; readonly frames: number }
  | { readonly op: 'insertFrame'; readonly at: number }
  | { readonly op: 'duplicateFrame'; readonly frame: number }
  | { readonly op: 'removeFrame'; readonly frame: number }
  | { readonly op: 'moveFrame'; readonly from: number; readonly to: number }
  | { readonly op: 'copyFrame'; readonly frame: number }
  | { readonly op: 'pasteFrame'; readonly frame: number }
  | { readonly op: 'reverseTable' }
  | { readonly op: 'shuffleFrames'; readonly seed: number }
  | { readonly op: 'sortFrames'; readonly by: SortBy; readonly descending?: boolean }
  | { readonly op: 'setKey'; readonly frame: number; readonly key: boolean }
  | { readonly op: 'spreadKeys'; readonly frames: number }
  | { readonly op: 'morph'; readonly by: MorphBy }
  | { readonly op: 'removeMorph' }
  | {
      readonly op: 'draw';
      readonly frame: number;
      readonly points: readonly DrawPoint[];
      readonly mirror?: MirrorBy;
    }
  | {
      readonly op: 'paint';
      readonly frame: number;
      readonly from: number;
      readonly to: number;
      readonly tool: ToolBy;
      readonly height: number;
      readonly grid?: readonly [number, number];
      readonly mirror?: MirrorBy;
      readonly seed?: number;
    }
  | {
      readonly op: 'nudge';
      readonly frame: number;
      readonly from: number;
      readonly to: number;
      readonly by: number;
    }
  | { readonly op: 'freehand'; readonly frame: number; readonly samples: readonly number[] }
  | {
      readonly op: 'formula';
      readonly text: string;
      readonly harmonics?: boolean;
      readonly frame?: number;
    }
  | {
      readonly op: 'harmonics';
      readonly frame?: number;
      readonly edits: readonly {
        readonly harmonic: number;
        readonly magnitude?: number;
        readonly phase?: number;
      }[];
    }
  | { readonly op: 'process'; readonly process: ProcessBy; readonly frame?: number }
  | { readonly op: 'undo' }
  | { readonly op: 'redo' };

/** The editor's frame size, samples. */
export const FRAME = 2048;

/**
 * ⛔ **A freehand stroke over a frame**: the frame's drawn points (any count, linearly
 * resampled to [[FRAME]]) with the stroke's points written over the span they cross, each pair
 * joined by a line. `stroke` is `[x 0 ..= 1, y −1 ..= 1]`, in the order drawn.
 */
export function strokeOver(
  frame: readonly number[],
  stroke: readonly (readonly [number, number])[],
): number[] {
  const out = Array.from({ length: FRAME }, (_, at) => {
    if (frame.length === 0) return 0;
    const position = (at / FRAME) * frame.length;
    const below = Math.floor(position) % frame.length;
    const above = (below + 1) % frame.length;
    const mix = position - Math.floor(position);
    return (frame[below] ?? 0) * (1 - mix) + (frame[above] ?? 0) * mix;
  });
  const clampY = (y: number) => Math.max(-1, Math.min(1, y));
  const index = (x: number) => Math.max(0, Math.min(FRAME - 1, Math.round(x * (FRAME - 1))));
  if (stroke.length === 1) {
    const [x, y] = stroke[0] ?? [0, 0];
    out[index(x)] = clampY(y);
  }
  for (let at = 1; at < stroke.length; at += 1) {
    const [x0, y0] = stroke[at - 1] ?? [0, 0];
    const [x1, y1] = stroke[at] ?? [0, 0];
    const from = index(Math.min(x0, x1));
    const to = index(Math.max(x0, x1));
    const [a, b] = [clampY(y0), clampY(y1)];
    for (let i = from; i <= to; i += 1) {
      const share = to === from ? 0 : (i - index(x0)) / (index(x1) - index(x0) || 1);
      out[i] = a + (b - a) * Math.max(0, Math.min(1, share));
    }
  }
  return out;
}

/** The processes the menu offers, and what each takes. */
export const PROCESSES = [
  'normaliseEach',
  'normaliseTogether',
  'removeDc',
  'reverse',
  'invert',
  'zeroCrossing',
  'fadeEdges',
  'smoothWrap',
  'lowPass',
  'reduceRate',
  'removeFundamental',
  'removeBelow',
  'zeroPhasesBelow',
  'halveFrames',
  'doubleFrames',
  'pulseWidth',
  'copySpectrum',
  'copyPhases',
  'blurPartials',
  'blurFrames',
  'blurPhases',
  'blurPhaseFrames',
] as const;
export type ProcessKind = (typeof PROCESSES)[number];

/** ⛔ A process's command from its kind and its one number. */
export function processOf(kind: ProcessKind, amount: number): ProcessBy {
  const whole = Math.max(0, Math.round(amount));
  switch (kind) {
    case 'fadeEdges':
    case 'smoothWrap':
      return { kind, width: Math.max(0, Math.min(1, amount / 100)) };
    case 'lowPass':
      return { kind, keep: whole };
    case 'reduceRate':
      return { kind, factor: Math.max(1, whole) };
    case 'removeBelow':
    case 'zeroPhasesBelow':
      return { kind, harmonic: whole };
    case 'pulseWidth':
      return { kind, frames: Math.max(1, whole) };
    case 'copySpectrum':
    case 'copyPhases':
      return { kind, from: Math.max(0, whole - 1) };
    case 'blurPartials':
    case 'blurFrames':
    case 'blurPhases':
    case 'blurPhaseFrames':
      return { kind, radius: Math.max(1, whole) };
    default:
      return { kind };
  }
}
