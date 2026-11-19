export interface FrameStats {
  /** Time between frames. Capped by the display's refresh rate, and stretched when the tab is in the background. */
  frameMs: number;
  /**
   * Main-thread time for a frame: game update, UI state, render submission
   * and the Svelte DOM updates they queue. Excludes style, layout and paint.
   */
  cpuMs: number;
  /** GPU time to draw the scene, or null where the browser has no timer queries. */
  gpuMs: number | null;
}

/** How quickly the readouts follow new samples. */
const SMOOTHING = 0.1;
/** Queries in flight before we skip timing a frame (results arrive a few frames late). */
const MAX_PENDING = 4;

/**
 * Measures what a frame costs rather than how often frames happen. Frame
 * rate alone hides headroom (it sits at the display's cap) and invents
 * slowdowns (background tabs are throttled); cost per frame shows both.
 */
export class FrameTimer {
  readonly stats: FrameStats = { frameMs: 0, cpuMs: 0, gpuMs: null };

  private readonly gl: WebGL2RenderingContext | null;
  private readonly ext: { TIME_ELAPSED_EXT: number; GPU_DISJOINT_EXT: number } | null;
  private readonly pending: WebGLQuery[] = [];
  private active: WebGLQuery | null = null;
  private frameStart = 0;
  private lastFrameStart = 0;

  constructor(gl: WebGLRenderingContext | WebGL2RenderingContext) {
    this.gl = gl instanceof WebGL2RenderingContext ? gl : null;
    this.ext = this.gl?.getExtension("EXT_disjoint_timer_query_webgl2") ?? null;
  }

  /** Call at the very start of the frame. */
  beginFrame(): void {
    this.frameStart = performance.now();
    if (this.lastFrameStart > 0) {
      this.stats.frameMs = smooth(this.stats.frameMs, this.frameStart - this.lastFrameStart);
    }
    this.lastFrameStart = this.frameStart;
    this.collectGpu();
  }

  /** Wrap the draw calls in these two to time them on the GPU. */
  beginGpu(): void {
    if (!this.gl || !this.ext || this.active || this.pending.length >= MAX_PENDING) return;
    this.active = this.gl.createQuery();
    this.gl.beginQuery(this.ext.TIME_ELAPSED_EXT, this.active);
  }

  endGpu(): void {
    if (!this.gl || !this.ext || !this.active) return;
    this.gl.endQuery(this.ext.TIME_ELAPSED_EXT);
    this.pending.push(this.active);
    this.active = null;
  }

  /**
   * Call at the very end of the frame. The CPU sample is taken in a
   * microtask so it lands after Svelte flushes the UI changes made this frame.
   */
  endFrame(): void {
    const start = this.frameStart;
    queueMicrotask(() => {
      this.stats.cpuMs = smooth(this.stats.cpuMs, performance.now() - start);
    });
  }

  private collectGpu(): void {
    const { gl, ext } = this;
    if (!gl || !ext) return;
    // A disjoint event (GPU reset, power state change) invalidates everything in flight.
    if (gl.getParameter(ext.GPU_DISJOINT_EXT)) {
      for (const q of this.pending.splice(0)) gl.deleteQuery(q);
      return;
    }
    while (this.pending.length > 0) {
      const q = this.pending[0]!;
      if (!gl.getQueryParameter(q, gl.QUERY_RESULT_AVAILABLE)) break;
      const ns = gl.getQueryParameter(q, gl.QUERY_RESULT) as number;
      this.stats.gpuMs = smooth(this.stats.gpuMs ?? ns / 1e6, ns / 1e6);
      gl.deleteQuery(q);
      this.pending.shift();
    }
  }
}

function smooth(current: number, sample: number): number {
  return current === 0 ? sample : current + (sample - current) * SMOOTHING;
}
