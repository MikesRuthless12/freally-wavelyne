/**
 * The cross-language layout gate, TypeScript half.
 *
 * ⛔ **The buffer below is a byte-for-byte copy of the one
 * `crates/wavelyne-audio/src/meter.rs`'s `snapshot_layout_is_exactly_this` builds
 * and asserts.** There is no generator holding the two sides together — `ts-rs`
 * describes JSON shapes and this path exists precisely because it is not JSON —
 * so this literal *is* the contract. Move a field in Rust and its test goes red;
 * move it here and this one does. The failure that neither would catch — both
 * sides changed in the same wrong way — is the one a person has to look at, and
 * it is why the bytes are spelled out rather than computed.
 */

import { describe, expect, it } from 'vitest';

import {
  METER_CHANNEL_BYTES,
  METER_HEADER_BYTES,
  METER_LAYOUT_VERSION,
  decodeSnapshot,
} from './meterBridge';

/**
 * One channel, peak 0.5, rms 0.5, 4 frames, not clipped, no overflow.
 *
 * ⚠ Identical to the `assert_eq!` in `meter.rs`. If you edit one, edit both —
 * and if you cannot say why, that is the signal to stop.
 */
const GOLDEN = new Uint8Array([
  0x54,
  0x45,
  0x4d,
  0x52, // magic "RMET", little-endian
  0x0b,
  0x00,
  0x00,
  0x00, // version (11: TASK-423's reduction in each channel's flags)
  0x01,
  0x00,
  0x00,
  0x00, // channel count
  0x00,
  0x00,
  0x00,
  0x00, // flags
  0x04,
  0x03,
  0x02,
  0x01,
  0x00,
  0x00,
  0x00,
  0x00, // playhead, in subticks
  0x02,
  0x00,
  0x00,
  0x00, // transport state: 2 is `recording`
  0x07,
  0x00,
  0x00,
  0x00, // xruns
  0x00,
  0x00,
  0x00,
  0x00,
  0x00,
  0x00,
  0x29,
  0x40, // playhead in seconds: 12.5, over the project's tempo map
  0x00,
  0x00,
  0x00,
  0x00,
  0x00,
  0x00,
  0x00,
  0x40, // count-in seconds left: 2.0
  0x09,
  0x00,
  0x00,
  0x00, // seam serial — layout 4, the cross-window counters
  0x05,
  0x00,
  0x00,
  0x00, // attention serial
  0x06,
  0x00,
  0x00,
  0x00, // panels mask: generators and editor are out
  0x03,
  0x00,
  0x00,
  0x00, // drop serial
  0x01,
  0x00,
  0x00,
  0x00, // drop state — over
  0xfe,
  0xff,
  0xff,
  0xff, // drop x — -2, two's complement
  0xf0,
  0x00,
  0x00,
  0x00, // drop y — 240
  0x02,
  0x00,
  0x00,
  0x00, // convert state — hearing
  0x69,
  0x02,
  0x00,
  0x00, // convert permille — 617
  0x07,
  0x00,
  0x00,
  0x00, // export file — 7, and 1-based
  0x18,
  0x00,
  0x00,
  0x00, // export files — 24
  0x4d,
  0x01,
  0x00,
  0x00, // export permille — 333
  0x29,
  0x00,
  0x00,
  0x00, // preferences serial — 41, layout 8 (CRS4)
  0x01,
  0x00,
  0x00,
  0x00, // export state — starting plugins, layout 9 (TASK-368B)
  0x0d,
  0x00,
  0x00,
  0x00, // Pattern / Song serial — 13, layout 10 (R5C-2)
  0x00,
  0x00,
  0x00,
  0x3f, // peak 0.5
  0x00,
  0x00,
  0x00,
  0x3f, // rms 0.5
  0x04,
  0x00,
  0x00,
  0x00, // frames
  0x00,
  0x00,
  0x00,
  0x00, // clipped
]);

/** A buffer of `count` channels with the header filled in correctly. */
function build(count: number, flags = 0): ArrayBuffer {
  const buffer = new ArrayBuffer(METER_HEADER_BYTES + count * METER_CHANNEL_BYTES);
  const view = new DataView(buffer);
  view.setUint32(0, 0x524d4554, true);
  view.setUint32(4, METER_LAYOUT_VERSION, true);
  view.setUint32(8, count, true);
  view.setUint32(12, flags, true);
  return buffer;
}

describe('the meter snapshot layout', () => {
  it('⛔ decodes the cross-window counters', () => {
    // ⛔ **Layout 4.** They are how one window learns another edited the
    // project, moved the selection, or put a panel on the second display — a
    // Tauri event would need a capability this product does not grant. See
    // `Signals`, and `state/windows.ts` for what is done with them.
    const snapshot = decodeSnapshot(GOLDEN.buffer);
    expect(snapshot?.signals).toEqual({
      seam: 9,
      attention: 5,
      panels: 0b0000_0110,
      // ⛔ **Layout 5, TASK-049.** ⚠ `dropX` is NEGATIVE in the golden buffer on
      // purpose: a drag entering from the left edge reports a position outside
      // the window, and reading these as unsigned puts the drop target four
      // billion pixels away instead of off-screen.
      dropSerial: 3,
      dropState: 1,
      dropX: -2,
      dropY: 240,
      // ⛔ **Layout 6, TASK-099A.** ⚠ A step that is RUNNING and a figure that
      // is not round, so a reader that dropped either field is caught rather
      // than decoding a plausible zero. ▶ It rides here rather than arriving
      // as a Tauri event for the reason `lib/backend.ts` closes with.
      convertState: 2,
      convertPermille: 617,
      // ⛔ **Layout 7, TASK-097A.** ⚠ The seventh file of twenty-four, a
      // third of the way through it — three numbers, none of them a plausible
      // zero, so a reader that dropped any one is caught.
      exportFile: 7,
      exportFiles: 24,
      exportPermille: 333,
      // ⛔ **Layout 8, CRS4.** The preferences counter: a window whose copy
      // differs re-reads what another window wrote. ⚠ Not a plausible zero.
      prefs: 41,
      // ⛔ **Layout 9, TASK-368B.** An export starting its own plugins before
      // its first file. ⚠ Not the off state, so a reader that dropped it is
      // caught rather than decoding a plausible zero.
      exportState: 1,
      // ⛔ **Layout 10, R5C-2.** The Pattern / Song switch, thrown in any
      // window: every other reads it again. ⚠ Not a plausible zero.
      listen: 13,
    });
  });

  it('⛔ decodes the exact bytes Rust produces', () => {
    const snapshot = decodeSnapshot(GOLDEN.buffer);
    expect(snapshot).not.toBeNull();
    expect(snapshot?.channels).toHaveLength(1);
    expect(snapshot?.channels[0]?.peak).toBeCloseTo(0.5, 6);
    expect(snapshot?.channels[0]?.rms).toBeCloseTo(0.5, 6);
    expect(snapshot?.channels[0]?.frames).toBe(4);
    expect(snapshot?.channels[0]?.clipped).toBe(false);
    expect(snapshot?.overflowed).toBe(false);
    // ⛔ **The playhead, which rides in the same snapshot** — TASK-045A. It is
    // here rather than on `audio_status` because the arrangement draws it sixty
    // times a second and must never predict it.
    expect(snapshot?.transport.position).toBe(0x0102_0304);
    expect(snapshot?.transport.state).toBe('recording');
    expect(snapshot?.transport.xruns).toBe(7);
    // ⛔ **The playhead in SECONDS, layout 3.** Owner's requirement: the
    // arrangement's readout says where the playhead actually is, not only how
    // long the project is. It is computed in Rust over the tempo map, because a
    // second walk of that map on the page is two answers that must agree for
    // ever — see `meter.rs`'s `Playhead::seconds`.
    expect(snapshot?.transport.seconds).toBeCloseTo(12.5, 9);
    // ⛔ And how long is left of the count-in, which is what makes it
    // something a producer can watch rather than guess at.
    expect(snapshot?.transport.countIn).toBeCloseTo(2, 9);
  });

  it('reads a transport code it does not know as stopped rather than as nothing', () => {
    // ⚠ A conservative readout beats one that renders nothing at all. The
    // version field is what refuses a layout change; this is for a state code
    // added by a newer engine within the same layout.
    const buffer = build(1);
    new DataView(buffer).setUint32(24, 99, true);
    expect(decodeSnapshot(buffer)?.transport.state).toBe('stopped');
  });

  it('reads the clip latch and the overflow flag', () => {
    const buffer = build(1, 1);
    const view = new DataView(buffer);
    view.setUint32(METER_HEADER_BYTES + 12, 1, true);
    const snapshot = decodeSnapshot(buffer);
    expect(snapshot?.overflowed).toBe(true);
    expect(snapshot?.channels[0]?.clipped).toBe(true);
    expect(snapshot?.channels[0]?.reduction).toBe(0);
  });

  it('⛔ reads a strip compressor’s reduction from the flags word, beside the latch (TASK-423)', () => {
    // Layout 11: bits 8–23 are the reduction in hundredths of a decibel, the
    // clip latch still bit 0 — `meter.rs`'s `write_channel`.
    const buffer = build(1);
    new DataView(buffer).setUint32(METER_HEADER_BYTES + 12, (625 << 8) | 1, true);
    const channel = decodeSnapshot(buffer)?.channels[0];
    expect(channel?.reduction).toBeCloseTo(6.25, 6);
    expect(channel?.clipped).toBe(true);
    expect(decodeSnapshot(GOLDEN.buffer)?.channels[0]?.reduction).toBe(0);
  });

  it('⛔ refuses a buffer whose magic is wrong', () => {
    // A stale handler from a previous build, or another protocol answering.
    // Decoding it would draw plausible-looking meters from somebody else's
    // bytes, and a producer believes a meter.
    const buffer = build(1);
    new DataView(buffer).setUint32(0, 0xdead_beef, true);
    expect(decodeSnapshot(buffer)).toBeNull();
  });

  it('⛔ refuses a layout version it does not know', () => {
    // ⚠ The field exists so that a future change is a refusal rather than a
    // misread. A reader that ignored it would decode v2 as v1 silently.
    const buffer = build(1);
    new DataView(buffer).setUint32(4, METER_LAYOUT_VERSION + 1, true);
    expect(decodeSnapshot(buffer)).toBeNull();
  });

  it('⛔ refuses a truncated buffer rather than decoding what is there', () => {
    const buffer = build(4).slice(0, METER_HEADER_BYTES + METER_CHANNEL_BYTES);
    expect(decodeSnapshot(buffer)).toBeNull();
  });

  it('⛔ refuses a buffer longer than its header claims', () => {
    // ⚠ Not `>=`. Extra bytes mean the two sides disagree about the layout,
    // which is exactly as wrong as too few — and is the direction a reader
    // written with `>=` would sail straight past.
    const short = build(1);
    const padded = new Uint8Array(short.byteLength + 8);
    padded.set(new Uint8Array(short));
    expect(decodeSnapshot(padded.buffer)).toBeNull();
  });

  it('refuses a buffer smaller than the header', () => {
    expect(decodeSnapshot(new ArrayBuffer(4))).toBeNull();
  });

  it('decodes an empty bank as no channels rather than as a failure', () => {
    // ⚠ A session with nothing in it is a real state and it is the first one
    // every launch is in.
    const snapshot = decodeSnapshot(build(0));
    expect(snapshot).not.toBeNull();
    expect(snapshot?.channels).toHaveLength(0);
  });

  it('keeps the channels in order', () => {
    const buffer = build(3);
    const view = new DataView(buffer);
    for (let index = 0; index < 3; index += 1) {
      view.setFloat32(METER_HEADER_BYTES + index * METER_CHANNEL_BYTES, (index + 1) / 10, true);
    }
    const snapshot = decodeSnapshot(buffer);
    expect(snapshot?.channels.map((channel) => Number(channel.peak.toFixed(1)))).toEqual([
      0.1, 0.2, 0.3,
    ]);
  });
});
