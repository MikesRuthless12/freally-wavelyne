/**
 * The live faces' layout gate, TypeScript half — TASK-414.
 *
 * ⛔ **The buffer below is the one `crates/wavelyne-audio/src/faceview.rs`'s
 * `faces_layout_is_exactly_this` builds and asserts, byte for byte** (it prints
 * the same list). Move a field in Rust and its test goes red; move it here and
 * this one does.
 */

import { describe, expect, it, vi } from 'vitest';

import {
  FACES_HEADER_BYTES,
  FACE_HEADER_BYTES,
  FLAG_FULL,
  NEED_SPECTRUM,
  NEED_STEREO,
  bandCentreHz,
  decodeFaces,
  facesQuery,
  readFaces,
} from './faceBridge';

/**
 * One face, device `00112233-…-eeff`, cursor 1, one entry (2 frames, 0.5 in,
 * 0.5 out, 3 dB off), no bands, no scope, 48 kHz, 120 bpm, 4/4, no correlation.
 */
const GOLDEN = new Uint8Array([
  67, 65, 70, 82, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 17, 34, 51, 68, 85, 102, 119, 136, 153,
  170, 187, 204, 221, 238, 255, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128,
  59, 71, 0, 0, 240, 66, 4, 0, 4, 0, 0, 0, 192, 127, 0, 0, 0, 0, 0, 0, 0, 64, 0, 0, 0, 63, 0, 0, 0,
  63, 0, 0, 64, 64,
]);

describe('the live faces layout', () => {
  it('decodes the buffer the engine asserts', () => {
    const snapshot = decodeFaces(GOLDEN.buffer.slice(0));
    expect(snapshot).not.toBeNull();
    expect(snapshot?.full).toBe(false);
    expect(snapshot?.faces).toHaveLength(1);
    const face = snapshot?.faces[0];
    expect(face?.device).toBe('00112233-4455-6677-8899-aabbccddeeff');
    expect(face?.cursor).toBe(1);
    expect(face?.sampleRate).toBe(48_000);
    expect(face?.tempo).toBe(120);
    expect(face?.beatsPerBar).toBe(4);
    expect(face?.beatUnit).toBe(4);
    expect(face?.correlation).toBeNull();
    expect(face?.lost).toBe(0);
    expect(face?.entries).toEqual([{ frames: 2, levelIn: 0.5, levelOut: 0.5, reductionDb: 3 }]);
    expect(face?.bandsIn).toBeNull();
    expect(face?.scope).toEqual([]);
    expect(GOLDEN.byteLength).toBe(FACES_HEADER_BYTES + FACE_HEADER_BYTES + 16);
  });

  it('refuses a buffer that is not one, whole', () => {
    // ⛔ A truncated read, a stale layout and a stray byte are each refused
    // rather than drawn as a face that looks live.
    expect(decodeFaces(GOLDEN.buffer.slice(0, GOLDEN.byteLength - 1))).toBeNull();
    const longer = new Uint8Array(GOLDEN.byteLength + 1);
    longer.set(GOLDEN);
    expect(decodeFaces(longer.buffer)).toBeNull();
    const stale = GOLDEN.slice();
    stale[4] = 2;
    expect(decodeFaces(stale.buffer)).toBeNull();
    const wrong = GOLDEN.slice();
    wrong[0] = 0;
    expect(decodeFaces(wrong.buffer)).toBeNull();
    expect(decodeFaces(new ArrayBuffer(3))).toBeNull();
  });

  it('⛔ refuses counts the bytes cannot hold, before reading or making anything (425.2)', () => {
    // A corrupt or hostile answer: four billion faces, entries, bands or
    // points. Each is checked against the bytes, never trusted to size an array.
    for (const at of [
      8,
      FACES_HEADER_BYTES + 24,
      FACES_HEADER_BYTES + 28,
      FACES_HEADER_BYTES + 32,
    ]) {
      const corrupt = GOLDEN.slice();
      new DataView(corrupt.buffer).setUint32(at, 0xffff_ffff, true);
      expect(decodeFaces(corrupt.buffer)).toBeNull();
    }
  });

  it('says when the engine had no room for a face', () => {
    const full = new Uint8Array(FACES_HEADER_BYTES);
    full.set(GOLDEN.slice(0, 8));
    full[12] = FLAG_FULL;
    expect(decodeFaces(full.buffer)).toEqual({ faces: [], full: true });
  });

  it('decodes a spectrum and a scope where a face asked for them', () => {
    // A face of no entries, 61 bands each way and one scope point.
    const bands = 61;
    const bytes = new ArrayBuffer(FACES_HEADER_BYTES + FACE_HEADER_BYTES + bands * 8 + 8);
    const view = new DataView(bytes);
    view.setUint32(0, 0x52464143, true);
    view.setUint32(4, 1, true);
    view.setUint32(8, 1, true);
    const at = FACES_HEADER_BYTES;
    view.setUint32(at + 28, bands, true);
    view.setUint32(at + 32, 1, true);
    view.setFloat32(at + 48, 0.25, true);
    const body = at + FACE_HEADER_BYTES;
    view.setFloat32(body + 34 * 4, -20, true);
    view.setFloat32(body + (bands + 34) * 4, -11, true);
    view.setFloat32(body + bands * 8, 0.5, true);
    view.setFloat32(body + bands * 8 + 4, -0.25, true);
    const face = decodeFaces(bytes)?.faces[0];
    expect(face?.bandsIn?.[34]).toBe(-20);
    expect(face?.bandsOut?.[34]).toBe(-11);
    expect(face?.scope).toEqual([[0.5, -0.25]]);
    expect(face?.correlation).toBe(0.25);
  });
});

describe('the watch', () => {
  it('is the query: each face, its cursor and what it needs', () => {
    expect(
      facesQuery([
        { device: 'a', since: 12, needs: NEED_SPECTRUM },
        { device: 'b', since: 0, needs: NEED_SPECTRUM | NEED_STEREO },
      ]),
    ).toBe('d=a.12.1,b.0.3');
    // ⛔ Asking for none lets every face go.
    expect(facesQuery([])).toBe('d=');
  });

  it('reads nothing with no engine behind the page', async () => {
    const fetched = vi.spyOn(globalThis, 'fetch');
    expect(await readFaces([{ device: 'a', since: 0, needs: 0 }])).toBeNull();
    expect(fetched).not.toHaveBeenCalled();
    fetched.mockRestore();
  });

  it('measures its bands on the series the engine does', () => {
    expect(bandCentreHz(34)).toBeCloseTo(1000, 6);
    expect(bandCentreHz(0)).toBeCloseTo(19.95, 2);
    expect(bandCentreHz(60)).toBeCloseTo(19_952.6, 0);
  });
});
