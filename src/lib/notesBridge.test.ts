/**
 * ⛔⛔ Step 4 (the owner's "Follow the played notes", 2026-12-06): the page reads what the engine
 * says it is playing exactly as `NoteBank::heard` writes it (`crates/wavelyne-audio/src/notes.rs`'
 * `the_bank_says_what_it_plays_as_the_page_reads_it` asserts the same bytes).
 */
import { describe, expect, it } from 'vitest';

import { decodeHeard, SILENT, startedSince } from './notesBridge';

/** The bank's bytes: `rings` as `[started, last]`, then the tags playing. */
function bytes(rings: [number, number][], playing: number[]): ArrayBuffer {
  const out = new DataView(new ArrayBuffer(8 + rings.length * 16 + playing.length * 8));
  out.setUint32(0, rings.length, true);
  out.setUint32(4, playing.length, true);
  rings.forEach(([started, last], i) => {
    out.setFloat64(8 + i * 16, started, true);
    out.setFloat64(16 + i * 16, last, true);
  });
  playing.forEach((tag, i) => out.setFloat64(8 + rings.length * 16 + i * 8, tag, true));
  return out.buffer;
}

describe('⛔⛔ what the engine says it is playing (step 4)', () => {
  it('reads the bank’s bytes: each ring’s count and last, and the tags playing', () => {
    // The same buffer the Rust test writes: two rings, the second playing tag 5.
    const heard = decodeHeard(
      bytes(
        [
          [0, 0],
          [1, 5],
        ],
        [5],
      ),
    )!;
    expect(heard.rings).toEqual([
      { started: 0, last: 0 },
      { started: 1, last: 5 },
    ]);
    expect([...heard.playing]).toEqual([5]);
  });

  it('holds a tag up to 2^53 exactly', () => {
    const big = 2 ** 53 - 1;
    expect([...decodeHeard(bytes([], [big]))!.playing]).toEqual([big]);
  });

  it('refuses a short or torn answer', () => {
    expect(decodeHeard(new ArrayBuffer(4))).toBeNull();
    expect(decodeHeard(bytes([[1, 2]], [3]).slice(0, 20))).toBeNull();
  });

  it('⛔ a note started between two readings is seen started, even if it already ended', () => {
    const before = decodeHeard(
      bytes(
        [
          [3, 7],
          [0, 0],
        ],
        [],
      ),
    )!;
    const now = decodeHeard(
      bytes(
        [
          [4, 9],
          [0, 0],
        ],
        [],
      ),
    )!;
    expect(startedSince(before, now)).toEqual([9]);
    expect(startedSince(now, now)).toEqual([]);
    expect(startedSince(SILENT, now)).toEqual([9]);
  });
});
