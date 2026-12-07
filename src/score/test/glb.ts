/**
 * For the unit tests: a model's bytes from `public/models/`, and a GLB with its
 * images taken out, which jsdom cannot decode. Nothing here imports the stage's
 * own modules, so a test may mock those with these (`models.ts` adds the parsed
 * hands). Never imported by the app.
 *
 * ⛔ **Carried as-is from Freally Handscore's `src/test/glb.ts` at `7949472`**
 * (Phase M3, TASK-371) for the stage's tests (`src/stage/**`), its paths moved to
 * Wavelyne's tree and nothing else.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

/** Model `id`'s bytes, copied into this realm's ArrayBuffer (jsdom's is not Node's, and the loader checks). */
export function modelBytes(id: string): ArrayBuffer {
  const file = readFileSync(join(__dirname, '..', '..', '..', 'public', 'models', `${id}.glb`));
  const copy = new ArrayBuffer(file.byteLength);
  new Uint8Array(copy).set(file);
  return copy;
}

/** A GLB's bytes with its images, textures and samplers taken out, so the rest parses. */
export function withoutImages(glb: ArrayBuffer): ArrayBuffer {
  const view = new DataView(glb);
  const jsonLength = view.getUint32(12, true);
  const json = JSON.parse(new TextDecoder().decode(new Uint8Array(glb, 20, jsonLength))) as {
    images?: unknown;
    textures?: unknown;
    samplers?: unknown;
    materials?: Record<string, unknown>[];
  };
  delete json.images;
  delete json.textures;
  delete json.samplers;
  for (const material of json.materials ?? []) {
    const pbr = material.pbrMetallicRoughness as Record<string, unknown> | undefined;
    if (pbr) {
      delete pbr.baseColorTexture;
      delete pbr.metallicRoughnessTexture;
    }
    delete material.normalTexture;
    delete material.occlusionTexture;
    delete material.emissiveTexture;
    const extensions = material.extensions as Record<string, Record<string, unknown>> | undefined;
    for (const ext of Object.values(extensions ?? {})) {
      for (const key of Object.keys(ext)) if (key.endsWith('Texture')) delete ext[key];
    }
  }
  let text = JSON.stringify(json);
  while (text.length % 4) text += ' ';
  const jsonBytes = new TextEncoder().encode(text);
  const rest = new Uint8Array(glb, 20 + jsonLength);
  const out = new ArrayBuffer(20 + jsonBytes.length + rest.length);
  const o = new DataView(out);
  o.setUint32(0, 0x46546c67, true); // "glTF"
  o.setUint32(4, 2, true);
  o.setUint32(8, out.byteLength, true);
  o.setUint32(12, jsonBytes.length, true);
  o.setUint32(16, 0x4e4f534a, true); // "JSON"
  new Uint8Array(out, 20).set(jsonBytes);
  new Uint8Array(out, 20 + jsonBytes.length).set(rest);
  return out;
}
