/**
 * Reading the meters — **the one path in the product that is not `callBackend`.**
 *
 * ⛔ **Deliberately not IPC**, and the roadmap says why: *"a meter through a
 * JSON channel is a meter that lies under load."* Tauri's `invoke` is a queue.
 * Under load the replies arrive late and in a batch, so the meter draws what the
 * engine was doing a moment ago while claiming to draw now — and the moment it
 * is wrong about is the moment somebody is watching it for a clip.
 *
 * So the engine publishes a **binary snapshot** over a custom URI scheme and
 * this reads it with `fetch`. No serialisation, no command queue, no JSON: the
 * handler copies out of the same atomics the audio thread wrote and the answer
 * is bytes.
 *
 * ⚠ **`backend.ts` still owns every command.** This is a second channel, and it
 * is confined to this file for the same reason `backend.ts` exists: two files
 * doing platform-conditional URL construction is two places to get Windows
 * wrong. Everything else in the product goes through `callBackend`.
 *
 * ## The layout is mirrored by hand, and that is checked
 *
 * ⛔ There is no generator holding this and `crates/ronin-audio/src/meter.rs`
 * together — `ts-rs` describes JSON shapes and the whole point here is that
 * this is not JSON. Instead, `meter.rs`'s `snapshot_layout_is_exactly_this`
 * builds a buffer and asserts its exact bytes, and `meterBridge.test.ts` decodes
 * **that same literal buffer**. Move a field and one of the two goes red.
 */

import { hasBackend } from './backend';

/** `RMET`. ⚠ Little-endian, so the first byte on the wire is `0x54`. */
export const METER_MAGIC = 0x524d4554;

/** The layout this file knows how to read. */
export const METER_LAYOUT_VERSION = 1;

/** Bytes before the first channel. */
export const METER_HEADER_BYTES = 16;

/** Bytes per channel. */
export const METER_CHANNEL_BYTES = 16;

/** What one channel measured since the last read. */
export interface ChannelReading {
  /** Loudest absolute sample, linear. */
  readonly peak: number;
  /** Root mean square over the interval, linear. */
  readonly rms: number;
  /** ⛔ Latched until the user clears it. */
  readonly clipped: boolean;
  /**
   * Frames the interval covered.
   *
   * ⚠ `0` means nothing was rendered, which is **not** silence — a stopped
   * transport and a muted track look identical otherwise, and only one of them
   * is worth telling anybody about.
   */
  readonly frames: number;
}

/** One frame's worth of meters. */
export interface MeterSnapshot {
  readonly channels: readonly ChannelReading[];
  /** ⛔ The engine tried to meter a channel the bank has no slot for. */
  readonly overflowed: boolean;
}

/**
 * Decodes a snapshot, or returns `null` if it is not one.
 *
 * ⛔ **Every field is validated before it is trusted.** This buffer arrives over
 * a URL, and a truncated read, a stale handler from a previous build, or a
 * wrong-endian platform would each otherwise be decoded into plausible-looking
 * numbers and drawn as meters. Rejecting is the only honest failure: a meter
 * that shows garbage is worse than a meter that shows nothing, because a
 * producer believes it.
 */
export function decodeSnapshot(buffer: ArrayBuffer): MeterSnapshot | null {
  if (buffer.byteLength < METER_HEADER_BYTES) return null;
  // ⚠ `true` is little-endian, and it is written out at every read rather than
  // left to the platform. A native-endian decode works on all three targets
  // today and breaks silently on the first big-endian one.
  const view = new DataView(buffer);

  if (view.getUint32(0, true) !== METER_MAGIC) return null;
  if (view.getUint32(4, true) !== METER_LAYOUT_VERSION) return null;

  const count = view.getUint32(8, true);
  const expected = METER_HEADER_BYTES + count * METER_CHANNEL_BYTES;
  // ⛔ Not `>=`. A buffer longer than the header claims is as wrong as a short
  // one — it means the two sides disagree about the layout.
  if (buffer.byteLength !== expected) return null;

  const overflowed = (view.getUint32(12, true) & 1) === 1;

  const channels: ChannelReading[] = [];
  for (let index = 0; index < count; index += 1) {
    const at = METER_HEADER_BYTES + index * METER_CHANNEL_BYTES;
    channels.push({
      peak: view.getFloat32(at, true),
      rms: view.getFloat32(at + 4, true),
      frames: view.getUint32(at + 8, true),
      clipped: (view.getUint32(at + 12, true) & 1) === 1,
    });
  }

  return { channels, overflowed };
}

/**
 * The URL the snapshot is served from.
 *
 * ⚠ **Windows is different and it is not optional.** Tauri serves a custom
 * scheme as `http://<scheme>.localhost/<path>` on Windows and Android, and as
 * `<scheme>://localhost/<path>` everywhere else. Getting this wrong produces a
 * fetch that fails only on one platform — the shape of bug that survives every
 * test run on a Mac.
 *
 * ⚠ Sniffed from the user agent rather than imported from
 * `@tauri-apps/api/core`'s `convertFileSrc`, because that is a static import of
 * Tauri's shim and `backend.ts` documents at length why those stay dynamic.
 */
function snapshotUrl(): string {
  const windows = typeof navigator !== 'undefined' && /Windows/i.test(navigator.userAgent ?? '');
  return windows ? 'http://meter.localhost/snapshot' : 'meter://localhost/snapshot';
}

/**
 * Reads the meters once.
 *
 * ⛔ **Resolves `null` when there is no backend, and when the read fails**, for
 * the same reason `callBackend` does: a browser with no Rust behind it and a
 * handler that errored leave the caller in exactly the same position — it has
 * no meters and must draw without them. Distinguishing them at the call site
 * produces two code paths where one is never exercised.
 *
 * ⚠ **The engine drains on read.** There is exactly one caller — the frame
 * tick — and a second would take half the peaks each, which looks like a meter
 * that flickers.
 */
export async function readMeters(): Promise<MeterSnapshot | null> {
  if (!hasBackend()) return null;
  try {
    // ⚠ `cache: 'no-store'`. A cached meter is a meter showing the past, which
    // is the entire failure this path exists to avoid.
    const response = await fetch(snapshotUrl(), { cache: 'no-store' });
    if (!response.ok) return null;
    return decodeSnapshot(await response.arrayBuffer());
  } catch {
    return null;
  }
}
