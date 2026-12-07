/**
 * For the unit tests: **a WebGL2 context that answers what three's `WebGLRenderer` asks of one,
 * and draws nothing** — so a real renderer (not a mocked one) can be made on a jsdom canvas and
 * asked to draw real frames: its programs built, its textures and render targets made, every
 * pass of the stage's pipeline run. Never imported by the app.
 *
 * ⛔ Phase M3, TASK-371: written for `src/stage/frozen.test.ts`, which runs three under this
 * app's frozen `Object.prototype`, where a mocked renderer would have proved nothing about the
 * renderer. ⚠ **It imports nothing** — that test must evaluate three and the stage only after it
 * has frozen the prototype, and a helper that imported either would evaluate them first.
 *
 * Its constants are made up, one number a name, asked of the context itself the way three asks
 * them (`gl.TEXTURE_2D`); every `create…` answers a new object; every query answers what a small
 * real GPU would (`PARAMETERS`); everything else does nothing.
 */

/** What `getParameter` answers, by the constant's name. */
const PARAMETERS: Readonly<Record<string, unknown>> = {
  VERSION: 'WebGL 2.0 (test)',
  SHADING_LANGUAGE_VERSION: 'WebGL GLSL ES 3.00 (test)',
  MAX_TEXTURE_IMAGE_UNITS: 16,
  MAX_VERTEX_TEXTURE_IMAGE_UNITS: 16,
  MAX_COMBINED_TEXTURE_IMAGE_UNITS: 32,
  MAX_TEXTURE_SIZE: 4096,
  MAX_CUBE_MAP_TEXTURE_SIZE: 4096,
  MAX_VERTEX_ATTRIBS: 16,
  MAX_VERTEX_UNIFORM_VECTORS: 1024,
  MAX_FRAGMENT_UNIFORM_VECTORS: 1024,
  MAX_VARYING_VECTORS: 30,
  MAX_SAMPLES: 4,
  MAX_UNIFORM_BUFFER_BINDINGS: 24,
  SAMPLES: 0,
  SCISSOR_BOX: [0, 0, 300, 150],
  VIEWPORT: [0, 0, 300, 150],
};

/** What a context asked to draw nothing was asked to do: each call's name, counted. */
export type GlCalls = Map<string, number>;

/** A WebGL2 context for `canvas` that draws nothing, and `calls`, what it was asked. */
export function fakeWebgl2(canvas: HTMLCanvasElement): {
  gl: WebGL2RenderingContext;
  calls: GlCalls;
} {
  const ids = new Map<string, number>();
  const names = new Map<number, string>();
  const calls: GlCalls = new Map();
  const constant = (name: string): number => {
    let id = ids.get(name);
    if (id === undefined) {
      id = 0x10000 + ids.size;
      ids.set(name, id);
      names.set(id, name);
    }
    return id;
  };
  const answers: Record<string, (...args: unknown[]) => unknown> = {
    getContextAttributes: () => ({
      alpha: true,
      antialias: false,
      depth: true,
      stencil: false,
      premultipliedAlpha: true,
      preserveDrawingBuffer: false,
      powerPreference: 'high-performance',
      failIfMajorPerformanceCaveat: false,
      desynchronized: false,
    }),
    getParameter: (pname) => {
      const value = PARAMETERS[names.get(pname as number) ?? ''];
      return Array.isArray(value) ? new Int32Array(value as number[]) : (value ?? 0);
    },
    getExtension: () => null,
    getSupportedExtensions: () => [],
    getShaderPrecisionFormat: () => ({ precision: 23, rangeMin: 127, rangeMax: 127 }),
    getShaderParameter: () => true,
    getProgramParameter: (_program, pname) => (pname === constant('LINK_STATUS') ? true : 0),
    getShaderInfoLog: () => '',
    getProgramInfoLog: () => '',
    getShaderSource: () => '',
    getAttribLocation: () => -1,
    getError: () => 0,
    checkFramebufferStatus: () => constant('FRAMEBUFFER_COMPLETE'),
    isContextLost: () => false,
  };
  const own: Record<string, unknown> = {
    canvas,
    drawingBufferWidth: 300,
    drawingBufferHeight: 150,
    drawingBufferColorSpace: 'srgb',
  };
  const gl = new Proxy(own, {
    get(target, key) {
      if (typeof key !== 'string') return undefined;
      if (Object.hasOwn(target, key)) return target[key];
      if (/^[A-Z][A-Z0-9_]*$/.test(key)) return constant(key);
      return (...args: unknown[]) => {
        calls.set(key, (calls.get(key) ?? 0) + 1);
        if (Object.hasOwn(answers, key)) return answers[key]!(...args);
        // A new object for every `create…` (a texture, a buffer, a program, a fence).
        return key.startsWith('create') || key === 'fenceSync' ? {} : undefined;
      };
    },
  });
  return { gl: gl as unknown as WebGL2RenderingContext, calls };
}

/**
 * A 2D context that draws nothing (jsdom has none): what the stage's labels and dots paint their
 * faces with (`pianos/labels.ts`' `fontTexture`). Every call does nothing, `measureText` and
 * `getImageData` answer something the size of nothing, and what is set is kept.
 */
export function fake2d(canvas: HTMLCanvasElement): CanvasRenderingContext2D {
  const own: Record<string, unknown> = { canvas };
  const answers: Record<string, (...args: unknown[]) => unknown> = {
    measureText: () => ({ width: 0, actualBoundingBoxAscent: 0, actualBoundingBoxDescent: 0 }),
    getImageData: (_x, _y, w, h) => ({
      width: w,
      height: h,
      data: new Uint8ClampedArray(Math.max(0, Number(w) * Number(h) * 4)),
    }),
    createLinearGradient: () => ({ addColorStop: () => undefined }),
    createRadialGradient: () => ({ addColorStop: () => undefined }),
  };
  return new Proxy(own, {
    get(target, key) {
      if (typeof key !== 'string') return undefined;
      if (Object.hasOwn(target, key)) return target[key];
      if (Object.hasOwn(answers, key)) return answers[key];
      return () => undefined;
    },
    set(target, key, value) {
      if (typeof key === 'string') target[key] = value;
      return true;
    },
  }) as unknown as CanvasRenderingContext2D;
}
