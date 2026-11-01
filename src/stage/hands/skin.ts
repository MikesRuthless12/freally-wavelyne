/**
 * The hands' skin (roadmap TASK-038): three's physical material with the
 * model's own maps (each tone's colour, one roughness, one normal map of the
 * creases and pores), a soft sheen, and an approximation of the light that
 * passes into skin and out again a little further on — the diffuse light
 * wraps past the line where it would end, warmed as it goes, so a hand's
 * shadowed side is soft and faintly red, not grey.
 *
 * ⚠ **One line of three's physical lighting is replaced**: the direct
 * diffuse. The patch fails loudly (`WRAP_TARGET` not found) rather than
 * silently drawing plastic hands if a three upgrade moves that line.
 */

import * as THREE from 'three';

/** How far past the terminator light wraps (0 none, 1 all the way round). */
export const WRAP = 0.32;
/** The tint of the wrapped light: what skin lets through. */
const SCATTER = new THREE.Color(1.0, 0.62, 0.52);

/** three r186's direct diffuse line, which the wrap replaces. */
export const WRAP_TARGET =
  'reflectedLight.directDiffuse += irradiance * BRDF_Lambert( material.diffuseContribution ) * ( 1.0 - F );';

const WRAPPED = `
	float handscoreWrap = saturate( ( dot( geometryNormal, directLight.direction ) + ${WRAP.toFixed(3)} ) / ${(1 + WRAP).toFixed(3)} );
	float handscoreLit = saturate( dot( geometryNormal, directLight.direction ) );
	vec3 handscoreScatter = vec3( ${SCATTER.r.toFixed(3)}, ${SCATTER.g.toFixed(3)}, ${SCATTER.b.toFixed(3)} );
	vec3 handscoreIrradiance = directLight.color * ( handscoreLit + ( handscoreWrap - handscoreLit ) * handscoreScatter );
	reflectedLight.directDiffuse += handscoreIrradiance * BRDF_Lambert( material.diffuseContribution ) * ( 1.0 - F );`;

/** The physical lighting chunk with the wrap in place of the plain diffuse. */
export function wrappedLights(chunk: string): string {
  if (!chunk.includes(WRAP_TARGET)) {
    throw new Error('three moved its direct diffuse line: the skin wrap needs updating');
  }
  return chunk.replace(WRAP_TARGET, WRAPPED);
}

/** The skin for one tone, made from the model's material for it. */
export function skinMaterial(source: THREE.MeshStandardMaterial): THREE.MeshPhysicalMaterial {
  const skin = new THREE.MeshPhysicalMaterial({
    name: source.name,
    color: source.color,
    map: source.map,
    roughness: 1,
    roughnessMap: source.roughnessMap,
    metalness: 0,
    normalMap: source.normalMap,
    normalScale: source.normalScale?.clone() ?? new THREE.Vector2(1, 1),
    sheen: 0.35,
    sheenRoughness: 0.55,
    sheenColor: new THREE.Color(0.95, 0.78, 0.72),
    specularIntensity: 0.5,
  });
  skin.onBeforeCompile = (shader) => {
    shader.fragmentShader = shader.fragmentShader.replace(
      '#include <lights_physical_pars_fragment>',
      wrappedLights(THREE.ShaderChunk.lights_physical_pars_fragment),
    );
  };
  // One program for every tone: the patch is the same.
  skin.customProgramCacheKey = () => 'handscore-skin';
  return skin;
}
