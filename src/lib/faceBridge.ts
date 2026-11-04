/**
 * ⛔⛔ **The live device faces — read the way the meters are** (TASK-414,
 * FR-122).
 *
 * ▶ A gain-reduction needle is a meter, and *"a meter through a JSON channel
 * is a meter that lies under load."* So the faces ride the meter's own scheme
 * (`meterBridge.ts`), as bytes, never through `callBackend`: the engine's audio
 * thread copies a SHOWN card's sound into a bank (`wavelyne_audio::faces`) and
 * the poll measures it (`wavelyne_audio::faceview`) — the spectrum in and out,
 * the stereo field, the gain each block took off.
 *
 * ⛔ **The request IS the watch.** The query lists the faces this window draws,
 * each with the history cursor it last read and what it needs
 * (`d=<device>.<since>.<needs>,…`). Asking for none lets every face go; a
 * window that stops asking is let go by the engine after two seconds. There is
 * no command to forget to call.
 *
 * ## The layout is mirrored by hand, and that is checked
 *
 * `faceview.rs`'s `faces_layout_is_exactly_this` asserts a literal buffer and
 * `faceBridge.test.ts` decodes the same one. Move a field and one goes red.
 */

import { hasBackend } from './backend';
import { meterSchemeUrl } from './meterBridge';

/** `RFAC`, little-endian. */
export const FACES_MAGIC = 0x52464143;
/** ⛔ The layout this file reads; another is refused rather than misread. */
export const FACES_LAYOUT_VERSION = 1;
/** Bytes before the first face. */
export const FACES_HEADER_BYTES = 16;
/** Bytes of one face before its entries. */
export const FACE_HEADER_BYTES = 56;
/** Bytes per history entry. */
export const FACE_ENTRY_BYTES = 16;

/** ⛔ A face asks for its spectrum, in and out. */
export const NEED_SPECTRUM = 1;
/** ⛔ A face asks for its stereo field: the scope and the correlation. */
export const NEED_STEREO = 2;
/** ⛔ A face this window asked for found no room in the engine's bank. */
export const FLAG_FULL = 1;

/**
 * The centre of 1/6-octave band `band`, in hertz — `1000 · 10^((band − 34) / 20)`,
 * the same series `wavelyne_studio::analysis::band_centre_hz` measures on.
 * ⚠ The engine sends its `analysis::BANDS` of them (61, 20 Hz to 20 kHz); the
 * count is read from each poll, never assumed here.
 */
export function bandCentreHz(band: number): number {
  return 1000 * 10 ** ((band - 34) / 20);
}

/** ⛔ One block of a shown device, as the engine measured it. */
export interface FaceEntry {
  /** How many frames the block was. */
  readonly frames: number;
  /** The loudest sample that went in, linear. */
  readonly levelIn: number;
  /** The loudest sample that came out, linear. */
  readonly levelOut: number;
  /**
   * ⛔ **The gain it took off**, dB, an amount (≥ 0): the device's own report,
   * or — for one that reports none — the gap between its two levels.
   */
  readonly reductionDb: number;
}

/** ⛔ One shown face, as one poll found it. */
export interface FaceReading {
  /** The device, as its id is written everywhere else. */
  readonly device: string;
  /** ⚠ Pass back as `since` next poll. */
  readonly cursor: number;
  /** Every block since the cursor this window sent, oldest first. */
  readonly entries: readonly FaceEntry[];
  /** dBFS by band, what went in — or `null` when not asked for or not yet heard. */
  readonly bandsIn: readonly number[] | null;
  /** dBFS by band, what came out. */
  readonly bandsOut: readonly number[] | null;
  /** The scope's points, `[mid, side]`, oldest first. */
  readonly scope: readonly (readonly [number, number])[];
  /** The rate its last block ran at, or 0 before it has run one. */
  readonly sampleRate: number;
  /** The tempo of its last block. */
  readonly tempo: number;
  /** The time signature of its last block. */
  readonly beatsPerBar: number;
  readonly beatUnit: number;
  /** ⛔ The correlation, −1 … 1, the device's own or measured — or `null`. */
  readonly correlation: number | null;
  /** ⛔ Blocks overwritten before this window read them. */
  readonly lost: number;
}

/** One poll's faces. */
export interface FacesSnapshot {
  readonly faces: readonly FaceReading[];
  /** ⛔ A face this window asked for has no room — see [[FLAG_FULL]]. */
  readonly full: boolean;
}

/** ⚠ The sixteen bytes of an id, as the hyphenated lowercase UUID Rust writes. */
function idOf(view: DataView, at: number): string {
  let hex = '';
  for (let index = 0; index < 16; index += 1) {
    hex += view
      .getUint8(at + index)
      .toString(16)
      .padStart(2, '0');
  }
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

/**
 * ⛔ **Decodes one poll, or `null` if it is not one.** Every count is checked
 * against the bytes before it is trusted, and a buffer whose faces do not end
 * exactly at its end is refused: the two sides disagree about the layout.
 */
export function decodeFaces(buffer: ArrayBuffer): FacesSnapshot | null {
  if (buffer.byteLength < FACES_HEADER_BYTES) return null;
  const view = new DataView(buffer);
  if (view.getUint32(0, true) !== FACES_MAGIC) return null;
  if (view.getUint32(4, true) !== FACES_LAYOUT_VERSION) return null;
  const count = view.getUint32(8, true);
  const full = (view.getUint32(12, true) & FLAG_FULL) === FLAG_FULL;
  const faces: FaceReading[] = [];
  let at = FACES_HEADER_BYTES;
  for (let face = 0; face < count; face += 1) {
    if (at + FACE_HEADER_BYTES > buffer.byteLength) return null;
    const entries = view.getUint32(at + 24, true);
    const bands = view.getUint32(at + 28, true);
    const points = view.getUint32(at + 32, true);
    const bodyBytes = entries * FACE_ENTRY_BYTES + bands * 8 + points * 8;
    if (at + FACE_HEADER_BYTES + bodyBytes > buffer.byteLength) return null;
    const correlation = view.getFloat32(at + 48, true);
    const meter = view.getUint32(at + 44, true);
    const reading = {
      device: idOf(view, at),
      cursor: Number(view.getBigUint64(at + 16, true)),
      sampleRate: view.getFloat32(at + 36, true),
      tempo: view.getFloat32(at + 40, true),
      beatsPerBar: meter >>> 16,
      beatUnit: meter & 0xffff,
      correlation: Number.isFinite(correlation) ? correlation : null,
      lost: view.getUint32(at + 52, true),
    };
    at += FACE_HEADER_BYTES;
    const list: FaceEntry[] = [];
    for (let entry = 0; entry < entries; entry += 1) {
      list.push({
        frames: view.getFloat32(at, true),
        levelIn: view.getFloat32(at + 4, true),
        levelOut: view.getFloat32(at + 8, true),
        reductionDb: view.getFloat32(at + 12, true),
      });
      at += FACE_ENTRY_BYTES;
    }
    const band = (from: number): number[] =>
      Array.from({ length: bands }, (_, index) => view.getFloat32(from + index * 4, true));
    const bandsIn = bands > 0 ? band(at) : null;
    const bandsOut = bands > 0 ? band(at + bands * 4) : null;
    at += bands * 8;
    const scope: (readonly [number, number])[] = [];
    for (let point = 0; point < points; point += 1) {
      scope.push([view.getFloat32(at, true), view.getFloat32(at + 4, true)]);
      at += 8;
    }
    faces.push({ ...reading, entries: list, bandsIn, bandsOut, scope });
  }
  if (at !== buffer.byteLength) return null;
  return { faces, full };
}

/** ⛔ One face a window draws, as its poll names it. */
export interface FaceWant {
  readonly device: string;
  readonly since: number;
  readonly needs: number;
}

/** ⛔ The poll's query — the watch itself. `d=` alone lets every face go. */
export function facesQuery(wants: readonly FaceWant[]): string {
  return `d=${wants.map((want) => `${want.device}.${want.since}.${want.needs}`).join(',')}`;
}

/**
 * Reads this window's shown faces once.
 *
 * ⛔ **Resolves `null` with no backend and on any failure**, as `readMeters`
 * does: a page with no engine behind it draws the resting faces.
 */
export async function readFaces(wants: readonly FaceWant[]): Promise<FacesSnapshot | null> {
  if (!hasBackend()) return null;
  try {
    const response = await fetch(meterSchemeUrl(`/faces?${facesQuery(wants)}`), {
      cache: 'no-store',
    });
    if (!response.ok) return null;
    return decodeFaces(await response.arrayBuffer());
  } catch {
    return null;
  }
}
