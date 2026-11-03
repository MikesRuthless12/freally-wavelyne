/**
 * Quality presets (PRD FR-013, roadmap TASK-025). Each is applied to the
 * running stage — pixel ratio, antialiasing, shadow map, clearcoat — without
 * reloading a model. *Auto* probes: two seconds at a preset after a piano
 * stands, holding the highest preset whose **slowest frames** keep ≥ 50 fps
 * (the 5th percentile, PRD § 7; TASK-398E), and probes again whenever the
 * piano changes.
 *
 * TASK-012's numbers set the bar: software rendering draws the real grand at
 * about 1 fps (Playwright's SwiftShader), so Auto must be able to fall all the
 * way to Low.
 */

export type Quality = 'high' | 'medium' | 'low';

export interface QualityPreset {
  /** The drawing's pixels per CSS pixel, for a display of `dpr`. */
  pixelRatio: (dpr: number) => number;
  /** MSAA samples in the scene's render target (0: none). */
  samples: number;
  /** FXAA instead of MSAA. */
  fxaa: boolean;
  /** The key light's shadow map, texels a side. */
  shadowMapSize: number;
  /** The sheets' texture height (Phase 3 engraves at it). */
  sheetPx: number;
  /** Lacquer clearcoat. */
  clearcoat: boolean;
}

/**
 * FR-013's table. ⚠ Medium's 1.5 and High's 2 are ceilings: a display at 1×
 * is drawn at 1×, never supersampled past what it can show.
 */
export const QUALITY: Record<Quality, QualityPreset> = {
  high: {
    pixelRatio: (dpr) => Math.min(dpr, 2),
    samples: 4,
    fxaa: false,
    shadowMapSize: 2048,
    sheetPx: 2048,
    clearcoat: true,
  },
  medium: {
    pixelRatio: (dpr) => Math.min(dpr, 1.5),
    samples: 2,
    fxaa: false,
    shadowMapSize: 1024,
    sheetPx: 1536,
    clearcoat: true,
  },
  low: {
    pixelRatio: () => 1,
    samples: 0,
    fxaa: true,
    shadowMapSize: 512,
    sheetPx: 1024,
    clearcoat: false,
  },
};

/** Auto's order: the best first. */
export const STEPS: readonly Quality[] = ['high', 'medium', 'low'];
/** How long Auto watches one preset. */
export const PROBE_MS = 2000;
/**
 * ⛔⛔ **The frame rate a preset's SLOWEST frames must hold to be kept: PRD § 7's
 * 5th percentile** — TASK-398E (owner, 2026-11-02: *"Auto judges the slow
 * frames"*). ▶ Auto judged the median against 55 fps, and a median cannot see
 * stutter: on the owner's laptop High's median passed (80 fps) while one frame
 * in ten fell to 40–48, and Auto kept High. ⚠ It also dropped a steady 52 fps,
 * which is smooth. Judged by the 5th percentile, a preset is dropped only where
 * the machine really stutters, and no graphics card is guessed from its name.
 */
export const AUTO_SLOW_FPS = 50;
/** Frames after a switch that do not count: the first ones compile shaders and allocate. */
export const SETTLE_FRAMES = 8;

/** The p-th percentile of `values` (0–1), by nearest rank. */
export function percentile(values: readonly number[], p: number): number {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.min(sorted.length - 1, Math.max(0, Math.ceil(p * sorted.length) - 1))]!;
}

/**
 * Auto's probe: fed every frame's time while it runs, it answers the preset to
 * draw at. It starts at High and steps down while a preset's slowest frames
 * (its 5th percentile) are slower than AUTO_SLOW_FPS; Low is kept whatever it
 * measures.
 */
export class AutoProbe {
  private step = 0;
  private times: number[] = [];
  private elapsed = 0;
  private skipped = 0;
  private finished = false;

  /** The preset being probed, or the one chosen once the probe is done. */
  get quality(): Quality {
    return STEPS[this.step]!;
  }

  /** Whether the probe has chosen. */
  get done(): boolean {
    return this.finished;
  }

  /** Probe again from the top (a new piano stands). */
  restart(): void {
    this.recheck(STEPS[0]!);
  }

  /**
   * Measure again from `from` downward — a new view has settled (PRD § 7:
   * every view holds its frame rate): never up, so a view is never tried at
   * a preset already found too heavy.
   */
  recheck(from: Quality): void {
    this.step = STEPS.indexOf(from);
    this.reset();
    this.finished = false;
  }

  /** One frame took `ms`. Returns the preset for the next frame. */
  frame(ms: number): Quality {
    if (this.finished) return this.quality;
    if (this.skipped < SETTLE_FRAMES) {
      this.skipped += 1;
      return this.quality;
    }
    this.times.push(ms);
    this.elapsed += ms;
    if (this.elapsed >= PROBE_MS) {
      // ⛔ The 5th percentile's frame rate is the 95th percentile's frame time.
      const slowest = 1000 / percentile(this.times, 0.95);
      if (slowest >= AUTO_SLOW_FPS || this.step === STEPS.length - 1) this.finished = true;
      else {
        this.step += 1;
        this.reset();
      }
    }
    return this.quality;
  }

  private reset(): void {
    this.times = [];
    this.elapsed = 0;
    this.skipped = 0;
  }
}

/** PRD § 12 *Stage*: below this frame rate for `SLOW_MS` on Auto, a preset lower. */
const SLOW_FPS = 45;
const SLOW_MS = 5000;
/** A frame slower than 45 fps allows. */
const SLOW_FRAME_MS = 1000 / SLOW_FPS;
/** A "frame" this long is a stall — the machine asleep, the window hidden — not drawing. */
const STALL_MS = 1000;

/**
 * Auto's watch once it has chosen (PRD § 12 *Stage*): the frames drawn while
 * something moves, over the last five seconds of them; a median below 45 fps
 * there says to step down a preset ("Lowered quality to keep it smooth"). A
 * still stage draws nothing and so is never measured.
 */
export class SlowWatch {
  /** The window's frames from `head` on (the ones before it have left it). */
  private times: number[] = [];
  private head = 0;
  private elapsed = 0;
  /** How many of them are slower than 45 fps. */
  private slow = 0;

  /** One drawn frame took `ms`; whether the stage has been too slow for long enough. */
  frame(ms: number): boolean {
    if (ms >= STALL_MS) {
      this.reset();
      return false;
    }
    this.times.push(ms);
    this.elapsed += ms;
    if (ms > SLOW_FRAME_MS) this.slow += 1;
    while (this.elapsed - this.times[this.head]! >= SLOW_MS) {
      const gone = this.times[this.head++]!;
      this.elapsed -= gone;
      if (gone > SLOW_FRAME_MS) this.slow -= 1;
    }
    if (this.head > 1024) {
      this.times = this.times.slice(this.head);
      this.head = 0;
    }
    if (this.elapsed < SLOW_MS - 50) return false;
    // The median frame slower than 45 fps (`percentile`'s nearest rank): more than half of them.
    const tooSlow = this.slow * 2 > this.times.length - this.head;
    if (tooSlow) this.reset();
    return tooSlow;
  }

  /** Start over (a new preset, a new piano, a pause in the drawing). */
  reset(): void {
    this.times = [];
    this.head = 0;
    this.elapsed = 0;
    this.slow = 0;
  }
}

/** PRD § 7 *Scene budgets (High)*: what the stage may hold in view. */
export const SCENE_BUDGET = { triangles: 1_500_000, calls: 250 } as const;
