/**
 * The fret wire on the stage (PRD FR-068; roadmap TASK-082): which crown profile and which
 * metal a guitar's frets are drawn in. Every set the model carries is parsed when the guitar
 * stands, and compiled and uploaded with both metals then (`wireMaterials`, the stage's
 * `warmGuitar`); a change shows one and hides the others and gives it the metal's material —
 * at once, in the same frame, with no command sent: it is how the neck looks, never how it
 * sounds (MIDI Master's string model has no fret parameter).
 *
 * **Nickel-silver wears** (FR-068: "at the High preset, faint wear flats under the first frets
 * on the most-played strings"): at High its crowns show small polished flats where the strings
 * are played most — frets 1–9, under every string, strongest on the middle frets of strings
 * 1–4 — drawn by the material, so the crown's height, where the fingertips press the strings
 * onto it (`crownMm`), is never changed by them. Medium and Low draw the wire unworn, and
 * stainless steel never wears.
 *
 * Settings → Instrument → Fret wire chooses it on the electric and the muted guitar (one
 * choice, the muted guitar sharing the electric's model); the steel-string and the classical
 * keep their own vintage nickel-silver. A fretless neck (the upright bass) has none: no set, no
 * metal, no wear.
 */

import type * as THREE from 'three';

import type { GuitarModel } from './load';
import {
  NECKS,
  PROFILES,
  PROFILE_IDS,
  MAX_STRINGS,
  WIRE_MATERIALS,
  fretX,
  saddleX,
  stringZ,
  type FretProfile,
  type Neck,
  type NeckId,
  type WireMaterial,
} from './layout';

/** A fret wire: its crown's profile and its metal. */
export interface WireChoice {
  profile: FretProfile;
  material: WireMaterial;
}

/**
 * The wire a neck is built with: nickel-silver in its own profile. A fretless neck's names the
 * first profile, which it never draws and never presses onto (its crown is none: `crownMm`).
 */
export const builtWire = (id: NeckId): WireChoice => ({
  profile: NECKS[id].wire ?? PROFILE_IDS[0],
  material: 'nickelSilver',
});

/** Whether Settings' choice applies to neck `id`: the electric's (the muted guitar's too). */
export const choosesWire = (id: NeckId) => NECKS[id].wires.length > 1;

/** The wire neck `id` wears with Settings' `chosen`: its own unless it offers the choice. */
export function wireFor(id: NeckId, chosen: WireChoice | null): WireChoice {
  const neck = NECKS[id];
  if (!chosen || !choosesWire(id)) return builtWire(id);
  const profile = neck.wires.includes(chosen.profile) ? chosen.profile : builtWire(id).profile;
  const material = (WIRE_MATERIALS as readonly string[]).includes(chosen.material)
    ? chosen.material
    : 'nickelSilver';
  return { profile, material };
}

/** A crown's height (mm): where a fingertip presses a string onto it. */
export const crownMm = (profile: FretProfile) => PROFILES[profile].heightMm;

// ── Wear ─────────────────────────────────────────────────────────────────────

/** The frets that wear: 1 to this one. */
export const WORN_FRETS = 9;
/** The deepest a flat is (mm): the most-played crown, worn this far below its top. */
export const WEAR_MM = 0.05;
/** How far either side of its string a flat spreads across the crown (mm). */
export const FLAT_HALF_MM = 0.9;
/** How much each fret wears (1–9): the middle frets most. */
const FRET_WEAR = [0.55, 0.75, 0.9, 1, 1, 1, 0.9, 0.75, 0.55];
/** …and under each string (0 the lowest; a bass's from the first): strings 1–4 most. */
const STRING_WEAR = [0.5, 1, 1, 1, 1, 0.6];
/** A flat's polish: the roughness it wears down to. */
const POLISH = 0.08;

/**
 * How worn `profile`'s crown is at `x` along the neck and `z` across it (mm): 0 unworn … 1 the
 * deepest flat, on a crown of frets 1–9 under a string. A flat is `WEAR_MM × wear` deep.
 */
export function wearAt(neck: Neck, profile: FretProfile, x: number, z: number): number {
  const half = PROFILES[profile].widthMm / 2;
  let best = 0;
  for (let n = 1; n <= Math.min(WORN_FRETS, neck.frets); n++) {
    if (Math.abs(x - fretX(neck.scaleMm, n)) > half) continue;
    for (let s = 0; s < neck.strings; s++) {
      const a = Math.abs(z - stringZ(neck, s, x)) / FLAT_HALF_MM;
      if (a >= 1) continue;
      best = Math.max(best, FRET_WEAR[n - 1]! * STRING_WEAR[s]! * (1 - a * a));
    }
  }
  return best;
}

/**
 * The wear's uniforms: the neck's frets and strings, and the crown its flats are on. The strings'
 * arrays are `MAX_STRINGS` long whatever the neck (one program for every neck): a string the neck
 * lacks weighs nothing.
 */
function wearUniforms(neck: Neck, profile: FretProfile) {
  const each = (f: (s: number) => number) =>
    Array.from({ length: MAX_STRINGS }, (_, s) => (s < neck.strings ? f(s) : 0));
  return {
    uFretX: { value: FRET_WEAR.map((_, i) => fretX(neck.scaleMm, i + 1)) },
    uFretW: { value: [...FRET_WEAR] },
    uZ0: { value: each((s) => stringZ(neck, s, 0)) },
    uDz: {
      value: each(
        (s) => (stringZ(neck, s, saddleX(neck, s)) - stringZ(neck, s, 0)) / saddleX(neck, s),
      ),
    },
    uStringW: { value: each((s) => STRING_WEAR[s]!) },
    uHalfW: { value: PROFILES[profile].widthMm / 2 },
    uCrownH: { value: PROFILES[profile].heightMm },
    uRadius: { value: neck.radiusMm ?? 0 },
    uFlatHalf: { value: FLAT_HALF_MM },
    uPolish: { value: POLISH },
  };
}

type WearUniforms = ReturnType<typeof wearUniforms>;

/** The shader's wear: `wearAt`'s, on the crown's top only (its upper quarter). */
const WEAR_GLSL = /* glsl */ `
uniform float uFretX[${WORN_FRETS}];
uniform float uFretW[${WORN_FRETS}];
uniform float uZ0[${MAX_STRINGS}];
uniform float uDz[${MAX_STRINGS}];
uniform float uStringW[${MAX_STRINGS}];
uniform float uHalfW;
uniform float uCrownH;
uniform float uRadius;
uniform float uFlatHalf;
uniform float uPolish;
varying vec3 vNeck;
varying vec3 vUpView;
float fretWear() {
  float x = vNeck.x;
  float z = vNeck.z;
  float board = uRadius > 0.0 ? sqrt(max(0.0, uRadius * uRadius - z * z)) - uRadius : 0.0;
  float top = smoothstep(board + uCrownH * 0.72, board + uCrownH * 0.92, vNeck.y);
  if (top <= 0.0) return 0.0;
  float best = 0.0;
  for (int n = 0; n < ${WORN_FRETS}; n++) {
    if (abs(x - uFretX[n]) > uHalfW) continue;
    for (int s = 0; s < ${MAX_STRINGS}; s++) {
      float a = abs(z - (uZ0[s] + uDz[s] * x)) / uFlatHalf;
      if (a >= 1.0) continue;
      best = max(best, uFretW[n] * uStringW[s] * (1.0 - a * a));
    }
  }
  return best * top;
}
`;

/**
 * Nickel-silver as High draws it on neck `neck`: the metal's own, its crowns' flats polished and
 * level — the normal turned to face straight out of the board, the roughness worn down — where
 * `wearAt` says. One program for every neck (the necks differ only in uniforms).
 */
export function wornMetal(metal: THREE.Material, neck: Neck, profile: FretProfile): THREE.Material {
  const worn = metal.clone();
  worn.name = `${metal.name}_worn`;
  const uniforms = wearUniforms(neck, profile);
  worn.userData = { ...worn.userData, worn: true, wear: uniforms };
  worn.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms);
    shader.vertexShader = shader.vertexShader
      .replace('#include <common>', '#include <common>\nvarying vec3 vNeck;\nvarying vec3 vUpView;')
      .replace(
        '#include <begin_vertex>',
        // The wire's own frame is the neck's: its positions, in millimetres.
        '#include <begin_vertex>\nvNeck = position * 1000.0;\nvUpView = normalize( normalMatrix * vec3( 0.0, 1.0, 0.0 ) );',
      );
    shader.fragmentShader = shader.fragmentShader
      .replace('#include <common>', `#include <common>\n${WEAR_GLSL}`)
      .replace(
        '#include <roughnessmap_fragment>',
        '#include <roughnessmap_fragment>\nfloat wearW = fretWear();\nroughnessFactor = mix( roughnessFactor, uPolish, wearW );',
      )
      .replace(
        '#include <normal_fragment_maps>',
        '#include <normal_fragment_maps>\nnormal = normalize( mix( normal, normalize( vUpView ), wearW ) );',
      );
  };
  worn.customProgramCacheKey = () => 'fret-wear';
  return worn;
}

/** The worn nickel-silver of each guitar standing, made once. */
const wornOf = new WeakMap<GuitarModel, THREE.Material>();

/** Whether `model` has fret wire: every neck but a fretless one. */
const wired = (model: GuitarModel) => NECKS[model.id].wire !== null;

/** `model`'s worn nickel-silver (High's), made the first time it is wanted (none fretless). */
export function wornWire(model: GuitarModel): THREE.Material {
  let worn = wornOf.get(model);
  if (!worn) {
    const metal = model.metals.nickelSilver;
    const profile = NECKS[model.id].wire;
    if (!metal || profile === null) throw new Error(`the ${model.id} neck has no fret wire`);
    worn = wornMetal(metal, NECKS[model.id], profile);
    wornOf.set(model, worn);
  }
  return worn;
}

/** Every material `model`'s wire can be drawn in: both metals, nickel-silver worn (none fretless). */
export function wireMaterials(model: GuitarModel): THREE.Material[] {
  if (!wired(model)) return [];
  return [model.metals.nickelSilver!, model.metals.stainlessSteel!, wornWire(model)];
}

/**
 * Show `choice`'s wire on `model`: its set seen, the others hidden, in its metal — nickel-silver
 * worn at High (`high`). Only visibility, a material and two uniforms change: nothing compiles.
 */
export function showWire(model: GuitarModel, choice: WireChoice, high = false): void {
  // A fretless neck: nothing to show.
  if (!wired(model)) return;
  const worn = high && choice.material === 'nickelSilver';
  // A wired neck's model carries both metals (the load needs their swatches).
  const metal = worn ? wornWire(model) : model.metals[choice.material]!;
  if (worn) {
    const wear = metal.userData.wear as WearUniforms;
    wear.uHalfW.value = PROFILES[choice.profile].widthMm / 2;
    wear.uCrownH.value = PROFILES[choice.profile].heightMm;
  }
  for (const profile of PROFILE_IDS) {
    const mesh = model.wires[profile];
    if (!mesh) continue;
    mesh.visible = profile === choice.profile;
    if (mesh.visible) mesh.material = metal;
  }
}

/** The wire `model` shows now (the test hook `fretWire`): worn or not, its metal's. */
export function shownWire(model: GuitarModel): WireChoice | null {
  for (const profile of PROFILE_IDS) {
    const mesh = model.wires[profile];
    if (!mesh?.visible) continue;
    if (mesh.material === wornOf.get(model)) return { profile, material: 'nickelSilver' };
    const material = WIRE_MATERIALS.find((m) => model.metals[m] === mesh.material);
    return material ? { profile, material } : null;
  }
  return null;
}

/** Whether `model`'s wire is drawn worn now (High, nickel-silver). */
export function wornShown(model: GuitarModel): boolean {
  return PROFILE_IDS.some((p) => {
    const mesh = model.wires[p];
    return !!mesh?.visible && mesh.material === wornOf.get(model);
  });
}
