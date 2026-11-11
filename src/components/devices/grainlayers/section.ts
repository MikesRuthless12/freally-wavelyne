/**
 * ⛔⛔ **THE COLUMN, AS THE FACE DRAWS IT** — TASK-465: a port of
 * `wavelyne_dsp::devices::grain_layers::strata` and its `section`, so the cross-section draws
 * the very column a voice is solved with: each layer's place, what erosion wears from it, where
 * the drill is and what each layer weighs there.
 *
 * ⚠ **Held to the Rust by a fixture, not by reading it twice.** `section.fixture.json` is what
 * Rust answers for nine settings (`the_faces_column_is_the_one_a_voice_is_solved_with`), and
 * `section.test.ts` holds this file to it — so the two cannot part company in silence.
 *
 * ⚠ The values come from the panel, already clamped by Rust (`PanelParam.value`), so nothing is
 * clamped here that Rust has already clamped.
 */

/** How many layers. */
export const LAYERS = 8;

/** ⛔ Under this a weight is nothing. */
const NOTHING = 1e-6;
/** ⛔ How far a layer's own half-height widens the kernel over it — Rust's `BLEED`. */
const BLEED = 0.25;

/** The kernel's shape — the `Kernel` control's order. */
export type Kernel = 0 | 1 | 2 | 3;

/** ⛔ `K(x)`. */
export function kernelAt(kernel: number, x: number): number {
  const at = Math.abs(x);
  switch (kernel) {
    case 1:
      return at < 1 ? 0.5 * (1 + Math.cos(Math.PI * at)) : 0;
    case 2:
      return Math.max(1 - at, 0);
    case 3:
      if (at < 0.5) return 1;
      return at < 1 ? 0.5 * (1 + Math.cos((Math.PI * (at - 0.5)) / 0.5)) : 0;
    default:
      return Math.exp(-0.5 * at * at);
  }
}

/** `x mod m`, always non-negative — Rust's `rem_euclid`. */
function euclid(x: number, m: number): number {
  return ((x % m) + m) % m;
}

/** ⛔ `tri(v) = 1 − |1 − (v mod 2)|`. */
export function tri(v: number): number {
  return 1 - Math.abs(1 - euclid(v, 2));
}

/** ⛔ `x` reflected into `0 ..= total`. */
export function reflect(x: number, total: number): number {
  if (total <= 0 || !Number.isFinite(x)) return 0;
  const folded = euclid(x, 2 * total);
  return folded > total ? 2 * total - folded : folded;
}

/** ⛔ The fold. */
export function fold(z: number, total: number, amount: number, count: number): number {
  if (total <= 0) return 0;
  const turns = Math.min(Math.max(count, 1), 4) + 1;
  const folded = total * tri((turns * z) / total);
  return (1 - amount) * z + amount * folded;
}

/** ⛔ The fault. */
export function fault(z: number, total: number, at: number, thrown: number): number {
  const moved = z > at * total ? thrown * total + z : z;
  return Math.min(Math.max(moved, 0), Math.max(total, 0));
}

/** ⛔ Where the column is cut and bent. */
export interface Shape {
  readonly drill: number;
  readonly uplift: number;
  readonly fold: number;
  readonly foldCount: number;
  readonly fault: number;
  readonly throw: number;
  readonly kernel: number;
  readonly width: number;
  readonly sharpness: number;
  readonly normalise: number;
}

/** ⛔ The drill's coordinate, in column units. */
export function coordinate(shape: Shape, total: number): number {
  if (total <= 0) return 0;
  const z0 = reflect((shape.drill + shape.uplift) * total, total);
  const z1 = fold(z0, total, Math.min(Math.max(shape.fold, 0), 1), shape.foldCount);
  return fault(z1, total, shape.fault, shape.throw);
}

/** ⛔ What erosion has worn off each layer for an `effort`, worn from the top. */
export function eroded(
  thickness: readonly number[],
  hardness: readonly number[],
  present: readonly boolean[],
  effort: number,
): number[] {
  const worn = new Array<number>(LAYERS).fill(0);
  let left = Math.max(effort, 0);
  for (let index = 0; index < LAYERS; index += 1) {
    if (present[index] !== true || left <= 0) continue;
    const hard = Math.max(hardness[index] ?? 1, 0.01);
    const whole = Math.max(thickness[index] ?? 0, 0);
    const cost = whole * hard;
    if (left >= cost) {
      worn[index] = whole;
      left -= cost;
    } else {
      worn[index] = left / hard;
      left = 0;
    }
  }
  return worn;
}

/** ⛔ The column as it stands. */
export interface Column {
  readonly thickness: readonly number[];
  readonly top: readonly number[];
  readonly total: number;
}

/** ⛔ The column from each layer's thickness less what is worn. */
export function columnOf(
  thickness: readonly number[],
  worn: readonly number[],
  present: readonly boolean[],
): Column {
  const kept = new Array<number>(LAYERS).fill(0);
  const top = new Array<number>(LAYERS).fill(0);
  let at = 0;
  for (let index = 0; index < LAYERS; index += 1) {
    top[index] = at;
    if (present[index] === true) {
      const left = Math.max((thickness[index] ?? 0) - (worn[index] ?? 0), 0);
      kept[index] = left;
      at += left;
    }
  }
  return { thickness: kept, top, total: at };
}

/** A layer's centre. */
function centre(column: Column, index: number): number {
  return (column.top[index] ?? 0) + 0.5 * (column.thickness[index] ?? 0);
}

/** ⛔ The layer `z` lies in, or the nearest by centre — `null` for an empty column. */
export function layerAt(column: Column, z: number): number | null {
  let nearest: [number, number] | null = null;
  for (let index = 0; index < LAYERS; index += 1) {
    const thick = column.thickness[index] ?? 0;
    if (thick <= 0) continue;
    const top = column.top[index] ?? 0;
    if (z >= top && z <= top + thick) return index;
    const distance = Math.abs(z - centre(column, index));
    if (nearest === null || distance < nearest[1]) nearest = [index, distance];
  }
  return nearest === null ? null : nearest[0];
}

/** ⛔⛔ Each layer's weight at the drill, normalised. */
export function weights(column: Column, z: number, shape: Shape): number[] {
  const raw = new Array<number>(LAYERS).fill(0);
  if (column.total <= 0) return raw;
  const sharpen = (1 + 19 * Math.min(Math.max(shape.sharpness, 0), 1)) ** 2;
  const reach = Math.min(Math.max(shape.width, 0.02), 1) * column.total;
  let any = false;
  for (let index = 0; index < LAYERS; index += 1) {
    const thick = column.thickness[index] ?? 0;
    if (thick <= 0) continue;
    const x = (z - centre(column, index)) / (0.5 * BLEED * thick + reach);
    const weight = kernelAt(shape.kernel, x * sharpen);
    if (weight >= NOTHING) any = true;
    raw[index] = weight >= NOTHING ? weight : 0;
  }
  if (!any) {
    const index = layerAt(column, z);
    if (index !== null) raw[index] = 1;
  }
  let norm = 1;
  if (shape.normalise === 0) norm = Math.sqrt(raw.reduce((sum, w) => sum + w * w, 0));
  else if (shape.normalise === 1) norm = raw.reduce((sum, w) => sum + w, 0);
  return norm > 0 ? raw.map((w) => w / norm) : raw;
}

/** ⛔⛔ The column as the panel sets it — Rust's `Section`. */
export interface Section {
  readonly thickness: readonly number[];
  readonly worn: readonly number[];
  readonly whole: number;
  readonly total: number;
  readonly drill: number;
  readonly weights: readonly number[];
}

/**
 * ⛔ **[[Section]] for the controls `value` reads by id**, the slots in `present` holding a
 * sample, `seconds` (Free, Per Note) or `beats` (Sync) into the erosion clock.
 */
export function section(
  value: (id: string) => number,
  present: readonly boolean[],
  seconds: number,
  beats: number,
): Section {
  const thickness: number[] = [];
  const hardness: number[] = [];
  for (let index = 0; index < LAYERS; index += 1) {
    thickness.push(present[index] === true ? value(`layer${index + 1}_thickness`) : 0);
    hardness.push(value(`layer${index + 1}_hardness`));
  }
  const whole = thickness.reduce((sum, t) => sum + t, 0);
  const share =
    Math.round(value('erosion_clock')) === 1
      ? beats / 4 / Math.max(value('erosion_bars'), 1)
      : seconds / Math.max(value('erosion_time'), 1);
  const worn = eroded(thickness, hardness, present, (value('erosion') / 100) * share * whole);
  const column = columnOf(thickness, worn, present);
  const shape: Shape = {
    drill: value('drill') / 100,
    uplift: value('uplift') / 100 + (value('uplift_rate') / 100) * seconds,
    fold: value('fold') / 100,
    foldCount: Math.round(value('fold_count')),
    fault: value('fault') / 100,
    throw: value('throw') / 100,
    kernel: Math.round(value('kernel')),
    width: value('kernel_width') / 100,
    sharpness: value('sharpness') / 100,
    normalise: Math.round(value('normalise')),
  };
  const drill = coordinate(shape, column.total);
  return {
    thickness,
    worn,
    whole,
    total: column.total,
    drill,
    weights: weights(column, drill, shape),
  };
}
