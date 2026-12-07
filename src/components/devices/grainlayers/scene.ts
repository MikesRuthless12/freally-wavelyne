/**
 * ⛔⛔ **WHAT THE CROSS-SECTION DRAWS** — TASK-465: the column as bands of rock, the drill and the
 * reach of its kernel, the fold's bend, the fault's crack, and the grains glinting where the
 * layers speak. A pure function of the column ([[Section]]) and the device's measured output, so
 * both painters — WebGL2 where the engine may animate, Canvas2D where it stands still — draw one
 * picture, and a test can hold it.
 *
 * ⛔ **Every mark is the device's.** The bands are [[section]]'s, the solver's own maths; a
 * layer's glow is its weight at the drill; the glints' brightness is the level the engine
 * MEASURED coming out of this device (`useLiveFace`), never a decoration that moves on its own.
 * ⚠ The rock's colours are content, the same in every theme (the plan's A10b).
 */

import { LAYERS, type Section } from './section';

/**
 * ⛔ The rock families, one a layer, top to bottom — the plan's strata palette (sandstone, shale,
 * limestone, slate, ochre, chalk, ironstone, greensand), as `tokens.css` holds it.
 */
export const ROCK_TOKENS = [
  '--color-rock-1',
  '--color-rock-2',
  '--color-rock-3',
  '--color-rock-4',
  '--color-rock-5',
  '--color-rock-6',
  '--color-rock-7',
  '--color-rock-8',
] as const;

/** One layer's band, in the picture's own units (`0` top, `1` the column's floor). */
export interface Band {
  readonly layer: number;
  readonly top: number;
  readonly bottom: number;
  /** Its weight at the drill, `0 ..= 1`. */
  readonly weight: number;
}

/** One grain glinting: where, and how bright. */
export interface Glint {
  readonly x: number;
  readonly y: number;
  readonly brightness: number;
}

/** ⛔ The whole picture. */
export interface Scene {
  /** The layers there, worn as erosion has worn them. */
  readonly bands: readonly Band[];
  /** How deep the air reaches where the top is worn away. */
  readonly air: number;
  /** The drill bit's depth, and how far its kernel reaches either side. */
  readonly drill: number;
  readonly reach: number;
  /** The fold: how far the bedding bends, and how many times. */
  readonly bend: number;
  readonly turns: number;
  /** The fault's depth at the column's middle, and how far below it is thrown. */
  readonly fault: number;
  readonly thrown: number;
  readonly glints: readonly Glint[];
  /** Whether there is a column at all. */
  readonly empty: boolean;
}

/** The controls the picture reads, besides the column. */
export interface Look {
  readonly fold: number;
  readonly foldCount: number;
  readonly fault: number;
  readonly throw: number;
  readonly width: number;
  /** ⛔ The device's measured output, linear peak, `0 ..= 1`. */
  readonly level: number;
  /** The frame's moment, in seconds — glints twinkle only where the picture plays. */
  readonly time: number;
}

/** A number in `0 .. 1` from three integers: stateless, the same every frame. */
function hash(a: number, b: number, c: number): number {
  let h = (a * 374_761_393 + b * 668_265_263 + c * 2_147_483_647) | 0;
  h = Math.imul(h ^ (h >>> 13), 1_274_126_177);
  h ^= h >>> 16;
  return (h >>> 0) / 4_294_967_296;
}

/** ⛔ How many glints the busiest layer shows. */
export const MOST_GLINTS = 24;

/** ⛔⛔ **The picture, from the column and the look.** */
export function scene(section: Section, look: Look): Scene {
  const whole = section.whole;
  if (!(whole > 0) || !(section.total > 0)) {
    return {
      bands: [],
      air: whole > 0 ? 1 : 0,
      drill: 0,
      reach: 0,
      bend: 0,
      turns: 1,
      fault: 0,
      thrown: 0,
      glints: [],
      empty: true,
    };
  }
  const air = section.worn.reduce((sum, worn) => sum + worn, 0) / whole;
  const bands: Band[] = [];
  let at = air;
  for (let layer = 0; layer < LAYERS; layer += 1) {
    const left = ((section.thickness[layer] ?? 0) - (section.worn[layer] ?? 0)) / whole;
    if (left <= 0) continue;
    bands.push({
      layer,
      top: at,
      bottom: at + left,
      weight: Math.min(Math.max(section.weights[layer] ?? 0, 0), 1),
    });
    at += left;
  }
  const level = Math.min(Math.max(look.level, 0), 1);
  const step = Math.floor(look.time * 12);
  const glints: Glint[] = [];
  for (const band of bands) {
    const count = Math.round(MOST_GLINTS * band.weight);
    for (let n = 0; n < count; n += 1) {
      const twinkle = hash(band.layer, n, step);
      glints.push({
        x: 0.08 + 0.84 * hash(band.layer, n, 7),
        y: band.top + (band.bottom - band.top) * (0.1 + 0.8 * hash(band.layer, n, 11)),
        brightness: band.weight * level * (0.4 + 0.6 * twinkle),
      });
    }
  }
  return {
    bands,
    air,
    drill: air + section.drill / whole,
    reach: (look.width * section.total) / whole,
    bend: Math.min(Math.max(look.fold, 0), 1) * 0.06,
    turns: Math.min(Math.max(Math.round(look.foldCount), 1), 4),
    fault: air + (look.fault * section.total) / whole,
    thrown: (look.throw * section.total) / whole,
    glints,
    empty: false,
  };
}

/** ⛔ The drill's control from a press at `y` (0 top, 1 floor): the share of the worn column. */
export function drillAt(y: number, section: Section): number {
  if (!(section.whole > 0) || !(section.total > 0)) return 0;
  const air = section.worn.reduce((sum, worn) => sum + worn, 0);
  const z = (Math.min(Math.max(y, 0), 1) * section.whole - air) / section.total;
  return Math.round(Math.min(Math.max(z, 0), 1) * 1000) / 10;
}

/** The ink a painter needs, every colour a token's. */
export interface Ink {
  readonly ground: string;
  readonly steel: string;
  readonly glow: string;
  /** The bedding's laminae. */
  readonly line: string;
  /** A grain's glint. */
  readonly spark: string;
  /** Each layer's rock, by layer. */
  readonly rock: readonly string[];
  readonly ring: string | null;
}

/**
 * ⛔ **The Canvas2D painter** — the picture drawn once for each change: where the engine cannot
 * be trusted to animate (`paints3d()` false: every WebKit), under reduced motion, and wherever a
 * WebGL2 context will not make.
 */
export function paintStill(
  context: CanvasRenderingContext2D,
  width: number,
  height: number,
  picture: Scene,
  ink: Ink,
): void {
  context.clearRect(0, 0, width, height);
  context.fillStyle = ink.ground;
  context.fillRect(0, 0, width, height);
  for (const band of picture.bands) {
    const top = band.top * height;
    const bottom = band.bottom * height;
    context.fillStyle = ink.rock[band.layer] ?? ink.ground;
    context.globalAlpha = 0.55 + 0.45 * band.weight;
    context.fillRect(0, top, width, bottom - top);
    // ⚠ The bedding: laminae bent by the fold.
    context.globalAlpha = 0.25;
    context.strokeStyle = ink.line;
    context.lineWidth = 1;
    const lines = Math.max(1, Math.round((bottom - top) / 9));
    for (let n = 1; n < lines; n += 1) {
      const y0 = top + ((bottom - top) * n) / lines;
      context.beginPath();
      for (let x = 0; x <= width; x += 8) {
        const bent = picture.bend * height * Math.sin((Math.PI * 2 * picture.turns * x) / width);
        if (x === 0) context.moveTo(x, y0 + bent);
        else context.lineTo(x, y0 + bent);
      }
      context.stroke();
    }
  }
  context.globalAlpha = 1;
  // ⚠ The fault: a crack across, the block beyond it thrown.
  if (picture.thrown !== 0) {
    context.strokeStyle = ink.steel;
    context.lineWidth = 2;
    context.beginPath();
    context.moveTo(width * 0.3, (picture.fault - 0.05) * height);
    context.lineTo(width * 0.7, (picture.fault + 0.05) * height);
    context.stroke();
  }
  // ⚠ The kernel's reach, a glow about the bit; then the rod and the bit.
  const drill = picture.drill * height;
  const reach = Math.max(picture.reach * height, 2);
  const glow = context.createLinearGradient(0, drill - reach, 0, drill + reach);
  glow.addColorStop(0, 'rgba(0,0,0,0)');
  glow.addColorStop(0.5, ink.glow);
  glow.addColorStop(1, 'rgba(0,0,0,0)');
  context.fillStyle = glow;
  context.globalAlpha = 0.35;
  context.fillRect(0, drill - reach, width, reach * 2);
  context.globalAlpha = 1;
  context.fillStyle = ink.steel;
  context.fillRect(width / 2 - 2, 0, 4, drill);
  context.beginPath();
  context.moveTo(width / 2 - 7, drill - 6);
  context.lineTo(width / 2 + 7, drill - 6);
  context.lineTo(width / 2, drill + 6);
  context.closePath();
  context.fill();
  for (const glint of picture.glints) {
    if (glint.brightness <= 0.02) continue;
    context.globalAlpha = Math.min(glint.brightness, 1);
    context.fillStyle = ink.spark;
    context.fillRect(glint.x * width - 1, glint.y * height - 1, 2, 2);
  }
  context.globalAlpha = 1;
  // ⛔ The keyboard's focus ring, drawn by the canvas itself where the engine would paint the
  // page's off it (the fleet's WebKit rule).
  if (ink.ring !== null) {
    context.strokeStyle = ink.ring;
    context.lineWidth = 2;
    context.strokeRect(1, 1, width - 2, height - 2);
  }
}

/** The vertex shader: one quad over the whole canvas. */
const VERTEX = `#version 300 es
in vec2 corner;
out vec2 uv;
void main() {
  uv = vec2(corner.x * 0.5 + 0.5, 0.5 - corner.y * 0.5);
  gl_Position = vec4(corner, 0.0, 1.0);
}`;

/** The fragment shader: the rock, its bedding, the drill, its reach and the glints. */
const FRAGMENT = `#version 300 es
precision highp float;
in vec2 uv;
out vec4 colour;
uniform vec4 bands[8];
uniform vec3 rock[8];
uniform int count;
uniform float air;
uniform vec4 drillLook;
uniform vec2 faultLook;
uniform vec3 ground;
uniform vec3 steel;
uniform vec3 glow;
uniform float level;
uniform float time;
float hash(vec2 p) {
  return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}
float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), u.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), u.x), u.y);
}
void main() {
  float y = uv.y + drillLook.z * sin(6.2831853 * drillLook.w * uv.x);
  if (uv.x > 0.5 + (y - faultLook.x) * 0.4 && y > faultLook.x) {
    y -= faultLook.y;
  }
  vec3 c = ground;
  float lit = 0.0;
  float inside = 0.0;
  for (int i = 0; i < 8; i++) {
    if (i >= count) break;
    vec4 b = bands[i];
    if (y >= b.x && y < b.y) {
      float bed = smoothstep(0.0, 0.08, abs(fract((y - b.x) * 90.0) - 0.5));
      float grain = noise(uv * vec2(160.0, 90.0) + float(i) * 7.0);
      c = rock[i] * (0.62 + 0.38 * b.z) * (0.85 + 0.3 * grain) * (0.82 + 0.18 * bed);
      lit = b.z;
      inside = 1.0;
    }
  }
  float d = abs(uv.y - drillLook.x);
  float halo = exp(-0.5 * (d * d) / max(drillLook.y * drillLook.y, 1e-5));
  c += glow * halo * 0.35 * inside;
  vec2 cell = floor(uv * vec2(48.0, 64.0));
  float spark = hash(cell + floor(time * 12.0));
  if (inside > 0.0 && spark > 1.0 - 0.08 * lit * level) {
    c += vec3(1.0) * level;
  }
  if (abs(uv.x - 0.5) < 0.006 && uv.y < drillLook.x) {
    c = steel;
  }
  if (uv.y < air) {
    c = ground;
  }
  colour = vec4(c, 1.0);
}`;

/** A theme colour as linear-ish RGB in `0 .. 1`. */
export function rgb(colour: string): [number, number, number] {
  const hex = /^#([0-9a-f]{6})$/i.exec(colour.trim());
  if (hex === null) return [0.5, 0.5, 0.5];
  const value = Number.parseInt(hex[1] ?? '808080', 16);
  return [((value >> 16) & 255) / 255, ((value >> 8) & 255) / 255, (value & 255) / 255];
}

/** ⛔ **The WebGL2 painter**, made once for a canvas; `null` where WebGL2 will not make. */
/**
 * ⛔ TASK-679D: **how many frames a silent column is drawn before it rests** — half a second at
 * the frame clock's pace, so whatever was still settling when the level went has settled.
 */
export const REST_AFTER_FRAMES = 30;

/** ⚠ A level under this is silence, as every meter in the product draws it: −60 dBFS. */
export const SILENT_LEVEL = 0.001;

export interface GlPainter {
  readonly paint: (picture: Scene, look: Look, ink: Ink, width: number, height: number) => void;
  readonly dispose: () => void;
}

/** ⛔ The WebGL2 painter for `canvas`, or `null`. */
export function glPainter(canvas: HTMLCanvasElement): GlPainter | null {
  const gl = canvas.getContext('webgl2');
  if (gl === null) return null;
  const compile = (kind: number, source: string): WebGLShader | null => {
    const shader = gl.createShader(kind);
    if (shader === null) return null;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    return gl.getShaderParameter(shader, gl.COMPILE_STATUS) === true ? shader : null;
  };
  const vertex = compile(gl.VERTEX_SHADER, VERTEX);
  const fragment = compile(gl.FRAGMENT_SHADER, FRAGMENT);
  const program = gl.createProgram();
  if (vertex === null || fragment === null || program === null) return null;
  gl.attachShader(program, vertex);
  gl.attachShader(program, fragment);
  gl.linkProgram(program);
  if (gl.getProgramParameter(program, gl.LINK_STATUS) !== true) return null;
  const quad = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, quad);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
  const where = (name: string) => gl.getUniformLocation(program, name);
  const at = {
    bands: where('bands'),
    rock: where('rock'),
    count: where('count'),
    air: where('air'),
    drillLook: where('drillLook'),
    faultLook: where('faultLook'),
    ground: where('ground'),
    steel: where('steel'),
    glow: where('glow'),
    level: where('level'),
    time: where('time'),
  };
  const corner = gl.getAttribLocation(program, 'corner');
  return {
    paint: (picture, look, ink, width, height) => {
      gl.viewport(0, 0, width, height);
      gl.useProgram(program);
      gl.bindBuffer(gl.ARRAY_BUFFER, quad);
      gl.enableVertexAttribArray(corner);
      gl.vertexAttribPointer(corner, 2, gl.FLOAT, false, 0, 0);
      const bands = new Float32Array(32);
      const rock = new Float32Array(24);
      picture.bands.slice(0, 8).forEach((band, index) => {
        bands.set([band.top, band.bottom, band.weight, 0], index * 4);
        rock.set(rgb(ink.rock[band.layer] ?? ink.ground), index * 3);
      });
      gl.uniform4fv(at.bands, bands);
      gl.uniform3fv(at.rock, rock);
      gl.uniform1i(at.count, Math.min(picture.bands.length, 8));
      gl.uniform1f(at.air, picture.air);
      gl.uniform4f(
        at.drillLook,
        picture.drill,
        Math.max(picture.reach, 0.004),
        picture.bend,
        picture.turns,
      );
      gl.uniform2f(at.faultLook, picture.fault, picture.thrown);
      gl.uniform3fv(at.ground, rgb(ink.ground));
      gl.uniform3fv(at.steel, rgb(ink.steel));
      gl.uniform3fv(at.glow, rgb(ink.glow));
      gl.uniform1f(at.level, Math.min(Math.max(look.level, 0), 1));
      gl.uniform1f(at.time, look.time);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    },
    dispose: () => {
      gl.deleteBuffer(quad);
      gl.deleteProgram(program);
      gl.deleteShader(vertex);
      gl.deleteShader(fragment);
      // ⛔ TASK-679F: the context let go now, not when the collector reaches the canvas — each
      // face opened and closed left one holding its memory, of the sixteen Chromium keeps.
      gl.getExtension('WEBGL_lose_context')?.loseContext();
    },
  };
}
