/**
 * The GPU's own time for a frame (PRD § 7 *Performance*, roadmap TASK-069),
 * for the stage's readout: `EXT_disjoint_timer_query_webgl2` where the GPU
 * offers it, its answers read a few frames later as they come back. A GPU
 * that does not offer it (or a host that hides it) shows the frame time alone.
 */

/** The extension's names (it has no types of its own in the DOM's). */
interface TimerQuery {
  TIME_ELAPSED_EXT: number;
  GPU_DISJOINT_EXT: number;
}

/** The most queries waiting for their answer at once. */
const IN_FLIGHT = 4;

export class GpuTimer {
  private readonly waiting: WebGLQuery[] = [];
  private running: WebGLQuery | null = null;

  private constructor(
    private readonly gl: WebGL2RenderingContext,
    private readonly ext: TimerQuery,
  ) {}

  /** A timer for `gl`, or `null` where the GPU cannot time itself. */
  static of(gl: WebGL2RenderingContext | null): GpuTimer | null {
    const ext = gl?.getExtension('EXT_disjoint_timer_query_webgl2') as TimerQuery | null;
    return gl && ext ? new GpuTimer(gl, ext) : null;
  }

  /** Start timing a frame's drawing (skipped while too many answers are owed). */
  begin(): void {
    if (this.running || this.waiting.length >= IN_FLIGHT) return;
    const query = this.gl.createQuery();
    if (!query) return;
    this.gl.beginQuery(this.ext.TIME_ELAPSED_EXT, query);
    this.running = query;
  }

  /** Stop timing it. */
  end(): void {
    if (!this.running) return;
    this.gl.endQuery(this.ext.TIME_ELAPSED_EXT);
    this.waiting.push(this.running);
    this.running = null;
  }

  /** Let go of every answer still owed (the readout is put away). */
  discard(): void {
    if (this.running) this.gl.endQuery(this.ext.TIME_ELAPSED_EXT);
    for (const query of [...this.waiting, ...(this.running ? [this.running] : [])])
      this.gl.deleteQuery(query);
    this.waiting.length = 0;
    this.running = null;
  }

  /** The frames whose answers have come back, in ms each; a disjoint frame's is let go. */
  read(): number[] {
    const gl = this.gl;
    const done: number[] = [];
    const disjoint = gl.getParameter(this.ext.GPU_DISJOINT_EXT) as boolean;
    while (this.waiting.length > 0) {
      const query = this.waiting[0]!;
      if (!gl.getQueryParameter(query, gl.QUERY_RESULT_AVAILABLE)) break;
      const ns = gl.getQueryParameter(query, gl.QUERY_RESULT) as number;
      if (!disjoint) done.push(ns / 1e6);
      gl.deleteQuery(query);
      this.waiting.shift();
    }
    return done;
  }
}
