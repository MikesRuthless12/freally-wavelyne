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
 * ⛔ There is no generator holding this and `crates/wavelyne-audio/src/meter.rs`
 * together — `ts-rs` describes JSON shapes and the whole point here is that
 * this is not JSON. Instead, `meter.rs`'s `snapshot_layout_is_exactly_this`
 * builds a buffer and asserts its exact bytes, and `meterBridge.test.ts` decodes
 * **that same literal buffer**. Move a field and one of the two goes red.
 */

import { hasBackend } from './backend';

/** `RMET`. ⚠ Little-endian, so the first byte on the wire is `0x54`. */
export const METER_MAGIC = 0x524d4554;

/**
 * The layout this file knows how to read.
 *
 * ⚠ Version 2 added the transport to the header — see [[TransportReading]].
 * ⛔ The reader **refuses** a version it does not know rather than misreading
 * it: a stale handler from a previous build would otherwise decode plausible
 * numbers and draw them as meters.
 */
export const METER_LAYOUT_VERSION = 11;

/** Bytes before the first channel. */
// ⚠ 60 since layout 4, which added the three cross-window counters; 76 since
// layout 5's drag courier; 84 since layout 6's conversion progress; 96 since
// layout 7's export courier; 100 since layout 8's preferences counter; 104
// since layout 9's export state; 108 since layout 10's Pattern / Song
// counter — see [[Signals]].
export const METER_HEADER_BYTES = 108;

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
  /**
   * ⛔ **The most the strip's compressor took off since the last read**, in
   * decibels, zero or more — TASK-423, the strip's gain-reduction light. Layout
   * 11: the flags word's bits 8–23, in hundredths of a decibel. ⚠ Always set
   * by [[decodeSnapshot]]; optional only so a reading made by hand (a test, a
   * drawing's resting state) need not name a compressor it has not got.
   */
  readonly reduction?: number;
}

/**
 * ⛔ **What every window watches for a change** — TASK-063A, FR-008.
 *
 * ⛔ **Three counters, on the channel every window already reads.** A Tauri
 * event would need `core:event:allow-listen` — this product's first capability
 * grant — and `src-tauri/src/main.rs`'s header says why there are none. ⚠ The
 * events were written, wired, tested and green, and did nothing at all in the
 * BUILT application; found by driving the shipped binary at Phase Gate 5.
 *
 * ⚠ What crosses is the COUNTER, not the data: a window whose copy of one
 * differs asks the seam for the detail. Four bytes each, however large the thing
 * that changed.
 */
export interface Signals {
  /**
   * ⛔ Moves with every CHANGE to the session — an edit, an undo, an open, a
   * save, a peer's operation (IT1) — and never with a read. It is the serial
   * `absorb` records, so a window that is behind knows it and the window that
   * made the change is already equal.
   */
  readonly seam: number;
  /** ⛔ Bumped when the producer's attention moves — the track, the open clip. */
  readonly attention: number;
  /** ⛔ Which regions are out in a window of their own, a bit per region. */
  readonly panels: number;
  /**
   * ⛔⛔ **Bumped when a drag of files enters, drops or leaves** — TASK-049.
   *
   * ⚠ **Not by movement.** What is being dragged changes once per drag; where
   * the pointer is changes sixty times a second. The page fetches the candidate
   * list when this moves and reads the position every frame.
   */
  readonly dropSerial: number;
  /** ⛔ `DROP_NONE`, `DROP_OVER` or `DROP_DROPPED`. */
  readonly dropState: number;
  /**
   * ⛔ Where the pointer is, in **CSS pixels from the window's top-left**.
   *
   * ⚠ **Signed, and it matters.** A drag entering from the left edge reports a
   * position outside the window; decoded as unsigned it would put the drop
   * target four billion pixels away instead of off-screen.
   */
  readonly dropX: number;
  /** Where the pointer is vertically. See [[Signals.dropX]]. */
  readonly dropY: number;
  /**
   * ⛔⛔ **Which part of a clip conversion is running** — TASK-099A.
   *
   * ⚠ `CONVERT_NONE` when none is. ▶ **It rides here rather than arriving as a
   * Tauri event** for the reason set out at the foot of `lib/backend.ts`: this
   * product grants no capabilities, `core:event:allow-listen` is one, and an
   * event channel was built, unit-tested green and did nothing at all in the
   * shipped application once already.
   */
  readonly convertState: number;
  /**
   * ⛔ **How far through that part is, in parts per thousand.**
   *
   * ⚠ Permille rather than a fraction, because this object is compared for
   * equality every frame.
   */
  readonly convertPermille: number;
  /**
   * ⛔⛔ **Which file of a companion export is being written** — TASK-097A,
   * **1-based**, or `0` when no export is running.
   *
   * ⚠ **One-based on purpose.** *"File 7 of 24"* is the number TASK-097A asks
   * for in as many words, and a zero-based courier would make *"no export"* and
   * *"the first file"* the same value on the wire.
   */
  readonly exportFile: number;
  /** ⛔ How many files the whole export will write, or `0` when none is. */
  readonly exportFiles: number;
  /**
   * ⛔ **How far through THAT file is**, in parts per thousand.
   *
   * ⚠ Two numbers, not one: a bar at 40 % of a 24-stem export is ambiguous
   * between *"most of the way through this stem"* and *"most of the way through
   * the job"*, and those are twenty minutes apart.
   */
  readonly exportPermille: number;
  /**
   * ⛔⛔ **Bumped whenever any window writes the preferences** — CRS4/CRB3,
   * layout 8. ▶ Every window is its own webview with its own copy, read once at
   * startup, so a theme chosen in one never reached another until it was
   * focused. A window whose copy of this differs re-reads the document.
   */
  readonly prefs: number;
  /**
   * ⛔⛔ **What a companion export is doing before its first file** —
   * TASK-368B, layout 9: `EXPORT_STARTING_PLUGINS` while it starts plugins of
   * its own, else `EXPORT_NONE`.
   *
   * ▶ An export runs every hosted plugin in a sandbox of its own, and starting
   * them (a process each, its state loaded, activated) can take seconds before
   * file 1 begins — seconds in which the page showed nothing, which reads as
   * an export that never started.
   */
  readonly exportState: number;
  /**
   * ⛔⛔ **Bumped whenever any window throws the Pattern / Song switch** —
   * R5C-2, layout 10 (M3's closeout round five, 2026-10-31).
   *
   * ▶ The switch is the session's, held in Rust (TASK-387C), and only the
   * window that threw it heard the answer: a Pattern Rack in a window of its own
   * drew no playhead, and another pattern opened there looped nothing new. A
   * window whose copy of this differs reads the switch again
   * (`state/listening.ts`).
   */
  readonly listen: number;
}

/** No export is starting anything. ⚠ Mirrors `wavelyne_audio::meter::export_state`. */
export const EXPORT_NONE = 0;
/** An export is starting its own plugins, before its first file. */
export const EXPORT_STARTING_PLUGINS = 1;

/** No drag is in flight. ⚠ Mirrors `wavelyne_audio::meter::drop_state`. */
export const DROP_NONE = 0;
/** A drag is over the window and has not been released. */
export const DROP_OVER = 1;
/** Files were released and nothing has taken them yet. */
export const DROP_DROPPED = 2;

/** Nothing is converting. ⚠ Mirrors `wavelyne_audio::meter::convert_state`. */
export const CONVERT_NONE = 0;
/** Reading the clip's samples off the disk. */
export const CONVERT_READING = 1;
/** Finding the notes in them. */
export const CONVERT_HEARING = 2;
/** Playing a pattern through its instrument. */
export const CONVERT_RENDERING = 3;
/** Writing the result where the project can find it. */
export const CONVERT_WRITING = 4;
/** ⛔ Moving a span of an audio clip's pitch, formants kept — TASK-412. */
export const CONVERT_SHIFTING = 5;
/** ⛔ Stretching an audio clip without moving its pitch — TASK-413. */
export const CONVERT_STRETCHING = 6;

/**
 * ⛔ **Where the playhead actually reached** — TASK-045A.
 *
 * ⚠ **It rides in the meter snapshot, and that is the whole design.** The
 * arrangement's playhead has to be smooth at 60 fps *and* must never be
 * interpolated ahead of the engine — a playhead that predicts is wrong every
 * time a buffer is late, and it looks like the audio is stuttering when it is
 * not. The only other way to read the position sixty times a second is
 * `invoke`, which is a queue: under load the replies arrive late and in a
 * batch, which is exactly the lie the meters take this path to avoid.
 */
export interface TransportReading {
  /** Where the playhead actually reached, in subticks. */
  readonly position: number;
  /** `stopped`, `playing`, `recording` or `countingIn`. */
  readonly state: TransportCode;
  /** ⛔ Device gaps. Never smoothed. */
  readonly xruns: number;
  /**
   * ⛔ **Where the playhead is, in seconds.**
   *
   * Computed in Rust over the project's tempo map — a tick is only a time once
   * a tempo map says so, and a second walk of that map in TypeScript is two
   * answers that have to agree for ever. See `meter.rs`'s `Playhead::seconds`
   * and `lib/bars.ts`, which formats seconds and deliberately does not derive
   * them.
   */
  readonly seconds: number;
  /**
   * ⛔ **Seconds left of the count-in**, or zero when there is none.
   *
   * Owner's requirement, 2026-08-26: *"it should have the seconds before you
   * start the vocal somewhere so you know exactly when you have to start
   * rapping/singing"*. ⚠ It rides here rather than on `audio_status` because
   * a countdown polled through `invoke` arrives late and in batches — and this
   * is the one moment in a session where being a beat late is the whole problem.
   */
  readonly countIn: number;
}

/**
 * What the transport is doing, as the engine published it.
 *
 * ⛔ **Mirrored by hand from `wavelyne_audio::transport::State::code`**, which
 * writes the numbers out for exactly this reason: an implicit discriminant is
 * the declaration order, and a variant added in the middle would silently make
 * this decode a record light onto a transport that is only playing.
 */
export const TRANSPORT_CODES = ['stopped', 'playing', 'recording', 'countingIn'] as const;

export type TransportCode = (typeof TRANSPORT_CODES)[number];

/** One frame's worth of meters, and the playhead that went with them. */
export interface MeterSnapshot {
  readonly channels: readonly ChannelReading[];
  /** ⛔ The engine tried to meter a channel the bank has no slot for. */
  readonly overflowed: boolean;
  /** ⛔ Where the playhead actually reached. See [[TransportReading]]. */
  readonly transport: TransportReading;
  /** ⛔ What every window watches for a change. See [[Signals]]. */
  readonly signals: Signals;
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

  // ⚠ `getBigUint64` and then `Number`, because a subtick position is a `u64`
  // in Rust. Two hours at 960 PPQ and 32 subticks is about 4.4 × 10⁸, which is
  // comfortably inside `Number.MAX_SAFE_INTEGER` — but reading it as two 32-bit
  // halves and recombining them by hand is how the top half gets dropped.
  const position = Number(view.getBigUint64(16, true));
  const code = view.getUint32(24, true);
  const transport: TransportReading = {
    position,
    // ⚠ A code this build does not know reads as `stopped` rather than as
    // `undefined`: a transport readout that renders nothing at all is worse
    // than one that is conservative.
    state: TRANSPORT_CODES[code] ?? 'stopped',
    xruns: view.getUint32(28, true),
    seconds: view.getFloat64(32, true),
    countIn: view.getFloat64(40, true),
  };

  // ⛔ **The cross-window counters** — see [[Signals]].
  const signals: Signals = {
    seam: view.getUint32(48, true),
    attention: view.getUint32(52, true),
    panels: view.getUint32(56, true),
    // ⛔ Layout 5: the drag courier — TASK-049.
    dropSerial: view.getUint32(60, true),
    dropState: view.getUint32(64, true),
    // ⚠ **`getInt32`, not `getUint32`** — see [[Signals.dropX]].
    dropX: view.getInt32(68, true),
    dropY: view.getInt32(72, true),
    convertState: view.getUint32(76, true),
    convertPermille: view.getUint32(80, true),
    // ⛔ Layout 7: the export courier — TASK-097A.
    exportFile: view.getUint32(84, true),
    exportFiles: view.getUint32(88, true),
    exportPermille: view.getUint32(92, true),
    // ⛔ Layout 8: the preferences counter — CRS4.
    prefs: view.getUint32(96, true),
    // ⛔ Layout 9: what an export is doing before its first file — TASK-368B.
    exportState: view.getUint32(100, true),
    // ⛔ Layout 10: the Pattern / Song switch, thrown in any window — R5C-2.
    listen: view.getUint32(104, true),
  };

  const channels: ChannelReading[] = [];
  for (let index = 0; index < count; index += 1) {
    const at = METER_HEADER_BYTES + index * METER_CHANNEL_BYTES;
    // ⚠ Layout 11: bit 0 the clip latch, bits 8–23 the strip compressor's
    // reduction in hundredths of a decibel (TASK-423) — one word, read once.
    const flags = view.getUint32(at + 12, true);
    channels.push({
      peak: view.getFloat32(at, true),
      rms: view.getFloat32(at + 4, true),
      frames: view.getUint32(at + 8, true),
      clipped: (flags & 1) === 1,
      reduction: ((flags >>> 8) & 0xffff) / 100,
    });
  }

  return { channels, overflowed, transport, signals };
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
  return meterSchemeUrl('/snapshot');
}

/**
 * ⛔ **A path on the meter's scheme, spelled for this platform** — the one
 * place that knows Windows' `http://meter.localhost` from everyone else's
 * `meter://localhost`. TASK-414's live faces (`faceBridge.ts`) read from the
 * same scheme, so they ask here rather than spell it a second time.
 */
export function meterSchemeUrl(path: string): string {
  const windows = typeof navigator !== 'undefined' && /Windows/i.test(navigator.userAgent ?? '');
  return windows ? `http://meter.localhost${path}` : `meter://localhost${path}`;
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
