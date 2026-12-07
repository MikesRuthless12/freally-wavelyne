import { describe, expect, it } from 'vitest';

import {
  PROMO_SECONDS,
  TakeClock,
  frameIndices,
  gifWindow,
  jpegSize,
  markAt,
  peekFrames,
  promoLengthProblem,
  readPromoTake,
} from './lib/showcase-take.mjs';

describe('the frames a take shows', () => {
  it('holds each frame until the next one was painted', () => {
    // painted at 0, 0.1 and 0.25 s; the video runs to 0.3 s at 10 fps
    expect(frameIndices([100, 100.1, 100.25], 100.3, 10)).toEqual([0, 1, 1]);
    // a still screen sends one frame: it fills the whole take
    expect(frameIndices([5], 7, 4)).toEqual([0, 0, 0, 0, 0, 0, 0, 0]);
  });

  it('is exactly the take long, with no drift over a long one', () => {
    const times = Array.from({ length: 1800 }, (_, i) => 1_700_000_000 + i / 30);
    const shown = frameIndices(times, times[0] + 60, 30);
    expect(shown).toHaveLength(1800);
    // the tick at n shows the frame painted at n / 30, every one of them
    expect(shown.every((index, n) => index === n)).toBe(true);
  });

  it('never goes back, and skips frames painted between two ticks', () => {
    const shown = frameIndices([0, 0.01, 0.02, 0.5, 0.51], 1, 10);
    expect(shown).toEqual([0, 2, 2, 2, 2, 3, 4, 4, 4, 4]);
  });

  it('has nothing to show without a frame', () => {
    expect(frameIndices([], 10, 30)).toEqual([]);
  });

  it('peeks a frame every two seconds', () => {
    expect(peekFrames([10, 10.5, 13, 15.9], 16, 2)).toEqual([
      { second: 0, index: 0 },
      { second: 2, index: 1 },
      { second: 4, index: 2 },
    ]);
  });
});

describe('the take’s clock', () => {
  it('times frames from the first one kept', () => {
    const clock = new TakeClock();
    expect(clock.frame(100)).toBe(100);
    expect(clock.frame(101.5)).toBe(101.5);
    expect(clock.mark(103, 'drop')).toBe(3);
  });

  it('⛔ drops what arrives while paused and cuts the pause out of the take', () => {
    const clock = new TakeClock();
    clock.frame(100);
    clock.pause(104);
    expect(clock.frame(105)).toBeNull();
    expect(clock.now(110)).toBe(104); // a paused take reads where it stopped
    clock.resume(112); // eight seconds off camera
    expect(clock.frame(112.5)).toBe(104.5);
    expect(clock.mark(113, 'drop')).toBe(5);
    // a second pause adds to the first
    clock.pause(114);
    clock.resume(116);
    expect(clock.mark(117, 'end')).toBe(7);
  });

  it('ignores a resume without a pause, and a second pause', () => {
    const clock = new TakeClock();
    clock.frame(10);
    clock.resume(20);
    expect(clock.now(20)).toBe(20);
    clock.pause(21);
    clock.pause(25);
    clock.resume(26);
    expect(clock.now(26)).toBe(21);
  });

  it('refuses a mark before any frame', () => {
    expect(() => new TakeClock().mark(5, 'drop')).toThrow(/no frame yet/);
  });
});

describe('a frame’s size', () => {
  /** A JPEG's head: SOI, an APP0 segment, then a start-of-frame marker of `kind`. */
  const jpeg = (kind, width, height) =>
    Uint8Array.from([
      0xff,
      0xd8,
      0xff,
      0xe0,
      0x00,
      0x06,
      0x4a,
      0x46,
      0x49,
      0x46,
      0xff,
      kind,
      0x00,
      0x11,
      0x08,
      height >> 8,
      height & 0xff,
      width >> 8,
      width & 0xff,
      0x03,
    ]);

  it('reads a baseline and a progressive frame header', () => {
    expect(jpegSize(jpeg(0xc0, 1920, 1080))).toEqual({ width: 1920, height: 1080 });
    expect(jpegSize(jpeg(0xc2, 1728, 1080))).toEqual({ width: 1728, height: 1080 });
  });

  it('skips the tables that share the frame markers’ range', () => {
    const huffman = Uint8Array.from([0xff, 0xc4, 0x00, 0x04, 0x00, 0x00]);
    const bytes = jpeg(0xc0, 640, 360);
    const withTable = Uint8Array.from([...bytes.slice(0, 2), ...huffman, ...bytes.slice(2)]);
    expect(jpegSize(withTable)).toEqual({ width: 640, height: 360 });
  });

  it('says nothing for what is not a JPEG or has no frame header', () => {
    expect(jpegSize(Uint8Array.from([0x89, 0x50, 0x4e, 0x47]))).toBeNull();
    expect(jpegSize(Uint8Array.from([0xff, 0xd8, 0xff, 0xda, 0x00, 0x02]))).toBeNull();
    expect(jpegSize(Uint8Array.from([0xff, 0xd8]))).toBeNull();
  });
});

describe('a mark', () => {
  it('is seconds from the first frame, and refuses before one', () => {
    expect(markAt(1000, 1009.25, 'drop')).toBe(9.25);
    expect(() => markAt(undefined, 5, 'drop')).toThrow(/mark drop: the camera has no frame yet/);
  });
});

describe('a promo take', () => {
  it('reads its length and marks', () => {
    expect(readPromoTake({ seconds: 52.5, marks: { drop: 9.2, end: 47.1 } }, 'promo-song')).toEqual(
      {
        seconds: 52.5,
        drop: 9.2,
        end: 47.1,
      },
    );
    expect(readPromoTake({ seconds: 50, marks: { drop: 8 } }, 'x')).toEqual({
      seconds: 50,
      drop: 8,
      end: null,
    });
  });

  it('⛔ refuses a take with no drop, a drop outside it, or an end card before the drop', () => {
    expect(() => readPromoTake({ seconds: 50, marks: {} }, 'promo-song')).toThrow(
      /promo-song: the drop must fall inside/,
    );
    expect(() => readPromoTake({ seconds: 50, marks: { drop: 50 } }, 'x')).toThrow(/drop/);
    expect(() => readPromoTake({ seconds: 50, marks: { drop: 0 } }, 'x')).toThrow(/drop/);
    expect(() => readPromoTake({ seconds: 50, marks: { drop: 9, end: 8 } }, 'x')).toThrow(
      /end card must come after the drop/,
    );
    expect(() => readPromoTake({ seconds: 50, marks: { drop: 9, end: 51 } }, 'x')).toThrow(
      /end card/,
    );
    expect(() => readPromoTake({ marks: { drop: 9 } }, 'x')).toThrow(/x: the take has no length/);
    expect(() => readPromoTake(null, 'x')).toThrow(/no length/);
    expect(() => readPromoTake({ seconds: 50, marks: { drop: '9' } }, 'x')).toThrow(/drop/);
  });

  it('says when a story is not 45–60 s', () => {
    expect(promoLengthProblem('promo-song', PROMO_SECONDS.min)).toBeNull();
    expect(promoLengthProblem('promo-song', 52)).toBeNull();
    expect(promoLengthProblem('promo-song', PROMO_SECONDS.max)).toBeNull();
    expect(promoLengthProblem('promo-song', 44.9)).toMatch(
      /promo-song is 44\.9 s; a promo story is 45–60 s/,
    );
    expect(promoLengthProblem('promo-song', 61)).toMatch(/61\.0 s/);
  });
});

describe('the GIF’s part of a clip', () => {
  it('is twelve seconds from two before the drop', () => {
    expect(gifWindow({ seconds: 52, drop: 9.5 })).toEqual({ start: 7.5, seconds: 12 });
  });

  it('stays inside the clip at either end', () => {
    expect(gifWindow({ seconds: 52, drop: 1 })).toEqual({ start: 0, seconds: 12 });
    expect(gifWindow({ seconds: 20, drop: 15 })).toEqual({ start: 8, seconds: 12 });
    expect(gifWindow({ seconds: 8, drop: 3 })).toEqual({ start: 0, seconds: 8 });
  });
});
