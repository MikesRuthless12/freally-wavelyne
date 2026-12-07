/**
 * ⛔ **The second meter the release-window probes read files with**
 * (`lib/probe-audio.mjs`, Phases M5 and M6's closeout): a WAV decoded in each
 * format the application writes, its sample peak, BS.1770's integrated
 * loudness with both gates, YIN's pitch, and audio told by its first bytes.
 * `probe-m5.mjs` holds a master to its loudness and a pitch move to its octave
 * with these, in a window no unit test reaches, so each is pinned here on
 * signals worked out by hand. ⛔ Each is held against the vacuous answer too:
 * silence, a file too short, a header that lies.
 */

import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterAll, describe, expect, it } from 'vitest';

import {
  audioFilesUnder,
  audioHead,
  integratedLoudness,
  kWeighting,
  pitchAt,
  readWav,
  samplePeakDb,
  secondsOf,
} from './lib/probe-audio.mjs';

/** A WAV's bytes from channels of floats: `pcm` at 8–32 bits, `float` at 32, optionally extensible. */
function wavBytes(channels, rate, { format = 'pcm', bits = 16, extensible = false } = {}) {
  const frames = channels[0].length;
  const width = bits / 8;
  const fmtSize = extensible ? 40 : 16;
  const dataSize = frames * channels.length * width;
  const bytes = new Uint8Array(12 + 8 + fmtSize + 8 + dataSize);
  const view = new DataView(bytes.buffer);
  const tag = (at, text) => {
    for (let i = 0; i < 4; i += 1) bytes[at + i] = text.charCodeAt(i);
  };
  tag(0, 'RIFF');
  view.setUint32(4, bytes.byteLength - 8, true);
  tag(8, 'WAVE');
  tag(12, 'fmt ');
  view.setUint32(16, fmtSize, true);
  const code = format === 'float' ? 3 : 1;
  view.setUint16(20, extensible ? 0xfffe : code, true);
  view.setUint16(22, channels.length, true);
  view.setUint32(24, rate, true);
  view.setUint32(28, rate * channels.length * width, true);
  view.setUint16(32, channels.length * width, true);
  view.setUint16(34, bits, true);
  if (extensible) {
    view.setUint16(36, 22, true);
    view.setUint16(38, bits, true);
    view.setUint32(40, 0, true);
    view.setUint16(44, code, true);
  }
  const data = 20 + fmtSize;
  tag(data, 'data');
  view.setUint32(data + 4, dataSize, true);
  let at = data + 8;
  for (let frame = 0; frame < frames; frame += 1) {
    for (const channel of channels) {
      const x = Math.max(-1, Math.min(1, channel[frame]));
      if (format === 'float') view.setFloat32(at, x, true);
      else if (bits === 16) view.setInt16(at, Math.round(x * 32_767), true);
      else if (bits === 24) {
        const n = Math.round(x * 8_388_607);
        view.setUint8(at, n & 0xff);
        view.setUint8(at + 1, (n >> 8) & 0xff);
        view.setInt8(at + 2, n >> 16);
      } else if (bits === 32) view.setInt32(at, Math.round(x * 2_147_483_647), true);
      else view.setUint8(at, Math.round(x * 127) + 128);
      at += width;
    }
  }
  return bytes;
}

/** `seconds` of a sine at `hz`, its peak `db` dBFS. */
const sine = (hz, db, seconds, rate) =>
  Float32Array.from({ length: Math.round(seconds * rate) }, (_, at) =>
    Math.fround(10 ** (db / 20) * Math.sin((2 * Math.PI * hz * at) / rate)),
  );
/** A decoded WAV, built straight from float channels (no quantisation). */
const wavOf = (channels, rate) => ({
  format: 'float',
  channels: channels.length,
  sampleRate: rate,
  bits: 32,
  frames: channels[0].length,
  data: channels,
});
const join2 = (...parts) => {
  const out = new Float32Array(parts.reduce((sum, part) => sum + part.length, 0));
  let at = 0;
  for (const part of parts) {
    out.set(part, at);
    at += part.length;
  }
  return out;
};

describe('readWav: every format the application writes, read back', () => {
  const ramp = Float32Array.from({ length: 64 }, (_, at) => Math.fround(at / 64 - 0.5));
  for (const [label, options, within] of [
    ['16-bit PCM', { bits: 16 }, 1 / 32_000],
    ['24-bit PCM', { bits: 24 }, 1 / 8_000_000],
    ['32-bit PCM', { bits: 32 }, 1e-7],
    ['8-bit PCM', { bits: 8 }, 1 / 120],
    ['32-bit float', { format: 'float', bits: 32 }, 0],
    ['extensible 32-bit float', { format: 'float', bits: 32, extensible: true }, 0],
    ['extensible 24-bit PCM', { bits: 24, extensible: true }, 1 / 8_000_000],
  ]) {
    it(`${label}: two channels, their rate, their frames and their samples`, () => {
      const wav = readWav(wavBytes([ramp, ramp.map((x) => -x)], 44_100, options));
      expect(wav.channels).toBe(2);
      expect(wav.sampleRate).toBe(44_100);
      expect(wav.bits).toBe(options.bits);
      expect(wav.format).toBe(options.format ?? 'pcm');
      expect(wav.frames).toBe(64);
      for (let at = 0; at < 64; at += 1) {
        expect(Math.abs(wav.data[0][at] - ramp[at])).toBeLessThanOrEqual(within + 1e-9);
        expect(Math.abs(wav.data[1][at] + ramp[at])).toBeLessThanOrEqual(within + 1e-9);
      }
    });
  }

  it('reads a data chunk that says it runs past the end as far as the file goes', () => {
    const bytes = wavBytes([new Float32Array(10).fill(0.25)], 48_000);
    // The data chunk's size, doubled: a writer cut short before it fixed its header.
    const view = new DataView(bytes.buffer);
    view.setUint32(40, 40, true);
    expect(readWav(bytes).frames).toBe(10);
  });

  it('⛔ refuses what is not a WAV, or a WAV it cannot read, with a sentence', () => {
    expect(() => readWav(new TextEncoder().encode('{"not":"audio"}'))).toThrow(/not a WAV/);
    const odd = wavBytes([new Float32Array(4)], 48_000, { bits: 16 });
    new DataView(odd.buffer).setUint16(20, 2, true); // ADPCM
    expect(() => readWav(odd)).toThrow(/format 2/);
    const noData = wavBytes([new Float32Array(4)], 48_000).subarray(0, 36);
    expect(() => readWav(noData)).toThrow(/no data chunk/);
  });
});

describe('samplePeakDb', () => {
  it('is the largest sample of any channel, in dBFS', () => {
    const quiet = new Float32Array(100).fill(0.1);
    const loud = new Float32Array(100);
    loud[50] = -0.5;
    expect(samplePeakDb(wavOf([quiet, loud], 48_000))).toBeCloseTo(20 * Math.log10(0.5), 6);
  });

  it('⛔ is −Infinity for silence, never 0 dBFS', () => {
    expect(samplePeakDb(wavOf([new Float32Array(100)], 48_000))).toBe(Number.NEGATIVE_INFINITY);
  });
});

describe('integratedLoudness: BS.1770, read by a second meter', () => {
  it('gives BS.1770’s own 48 kHz K-weighting coefficients', () => {
    const [shelf, highPass] = kWeighting(48_000);
    expect(shelf.b[0]).toBeCloseTo(1.53512485958697, 10);
    expect(shelf.b[1]).toBeCloseTo(-2.69169618940638, 10);
    expect(shelf.b[2]).toBeCloseTo(1.19839281085285, 10);
    expect(shelf.a[0]).toBeCloseTo(-1.69065929318241, 10);
    expect(shelf.a[1]).toBeCloseTo(0.73248077421585, 10);
    expect(highPass.a[0]).toBeCloseTo(-1.99004745483398, 10);
    expect(highPass.a[1]).toBeCloseTo(0.99007225036621, 10);
  });

  /** ⚠ EBU Tech 3341's own tolerance, ±0.1 LU: a block across an edge is part tone. */
  const within = (read, wanted, tolerance = 0.1) => {
    expect(read).not.toBeNull();
    expect(Math.abs(read - wanted), `read ${read}, wanted ${wanted}`).toBeLessThan(tolerance);
  };

  for (const rate of [48_000, 44_100]) {
    it(`EBU Tech 3341's first case at ${rate} Hz: a stereo 1 kHz tone at −23 dBFS reads −23.0 LUFS`, () => {
      const tone = sine(997, -23, 20, rate);
      within(integratedLoudness(wavOf([tone, tone], rate)), -23, 0.02);
    });
  }

  it('reads 10 dB quieter for a tone 10 dB quieter', () => {
    const tone = sine(997, -33, 10, 48_000);
    within(integratedLoudness(wavOf([tone, tone], 48_000)), -33, 0.02);
  });

  it('⛔ the absolute gate: silence after the tone does not pull it down', () => {
    const rate = 48_000;
    const tone = join2(sine(997, -23, 10, rate), new Float32Array(10 * rate));
    // Ungated, the silence would halve the mean square: −26.0.
    within(integratedLoudness(wavOf([tone, tone], rate)), -23);
  });

  it('⛔ the relative gate: quiet ends 13 LU down are gated out (−24.2 without the gate)', () => {
    const rate = 48_000;
    const tone = join2(sine(997, -36, 5, rate), sine(997, -23, 30, rate), sine(997, -36, 5, rate));
    within(integratedLoudness(wavOf([tone, tone], rate)), -23);
  });

  it('⛔ is null for silence, and for a file shorter than one 400 ms block', () => {
    expect(integratedLoudness(wavOf([new Float32Array(48_000 * 2)], 48_000))).toBeNull();
    const short = sine(997, -23, 0.3, 48_000);
    expect(integratedLoudness(wavOf([short, short], 48_000))).toBeNull();
  });

  it('reads a 16-bit file as it reads its floats, within a hundredth of a LU', () => {
    const tone = sine(997, -14, 6, 44_100);
    const wav = readWav(wavBytes([tone, tone], 44_100, { bits: 16 }));
    expect(integratedLoudness(wav)).toBeCloseTo(integratedLoudness(wavOf([tone, tone], 44_100)), 2);
    expect(secondsOf(wav)).toBeCloseTo(6, 6);
  });
});

describe('pitchAt: YIN', () => {
  it('reads a 440 Hz sine as 440 Hz', () => {
    const tone = sine(440, -12, 1, 48_000);
    expect(pitchAt(wavOf([tone], 48_000), 0.3).hz).toBeCloseTo(440, 0);
  });

  it('⛔ reads a harmonic tone by its fundamental, not its loud second harmonic', () => {
    const rate = 44_100;
    const tone = Float32Array.from({ length: rate }, (_, at) => {
      const t = at / rate;
      const partial = (n, gain) => gain * Math.sin(2 * Math.PI * 220 * n * t);
      return Math.fround(
        0.2 * (partial(1, 0.6) + partial(2, 1) + partial(3, 0.5) + partial(4, 0.3)),
      );
    });
    expect(pitchAt(wavOf([tone, tone], rate), 0.5).hz).toBeCloseTo(220, 0);
  });

  it('tells an octave: 880 Hz reads twice 440 Hz', () => {
    const low = pitchAt(wavOf([sine(440, -12, 1, 48_000)], 48_000), 0.2).hz;
    const high = pitchAt(wavOf([sine(880, -12, 1, 48_000)], 48_000), 0.2).hz;
    expect(high / low).toBeCloseTo(2, 2);
  });

  it('⛔ is null for silence and for a moment past the file', () => {
    expect(pitchAt(wavOf([new Float32Array(48_000)], 48_000), 0.3)).toBeNull();
    expect(pitchAt(wavOf([sine(440, -12, 1, 48_000)], 48_000), 0.99)).toBeNull();
  });
});

describe('audioHead and audioFilesUnder: sound told by its first bytes', () => {
  const bytes = (text, size = 16) => {
    const out = new Uint8Array(size);
    for (let i = 0; i < text.length; i += 1) out[i] = text.charCodeAt(i);
    return out;
  };

  it('names each format the application could write', () => {
    expect(audioHead(bytes('RIFF\0\0\0\0WAVE'))).toBe('wav');
    expect(audioHead(bytes('fLaC'))).toBe('flac');
    expect(audioHead(bytes('OggS'))).toBe('ogg');
    expect(audioHead(bytes('FORM\0\0\0\0AIFF'))).toBe('aiff');
    expect(audioHead(bytes('FORM\0\0\0\0AIFC'))).toBe('aiff');
    expect(audioHead(bytes('ID3'))).toBe('mp3');
    expect(audioHead(Uint8Array.from([0xff, 0xfb, 0x90, 0x64, 0, 0, 0, 0, 0, 0, 0, 0]))).toBe(
      'mp3',
    );
    expect(audioHead(bytes('\0\0\0\x20ftypM4A '))).toBe('mp4');
    expect(audioHead(bytes('caff'))).toBe('caf');
  });

  it('⛔ answers null for what holds no sound: JSON, an AVI, a file too short to tell', () => {
    expect(audioHead(bytes('{"progress":1}'))).toBeNull();
    expect(audioHead(bytes('RIFF\0\0\0\0AVI '))).toBeNull();
    expect(audioHead(bytes('RIFF', 4))).toBeNull();
  });

  const scratch = mkdtempSync(join(tmpdir(), 'probe-audio-'));
  afterAll(() => {
    rmSync(scratch, { recursive: true, force: true });
  });

  it('⛔ lists every file holding sound under a folder, by its bytes or its name', () => {
    mkdirSync(join(scratch, 'lessons', 'deep'), { recursive: true });
    writeFileSync(join(scratch, 'lessons', 'lessons.json'), '{"progress":{}}');
    writeFileSync(
      join(scratch, 'lessons', 'deep', 'take.bin'),
      wavBytes([new Float32Array(8)], 48_000),
    );
    writeFileSync(join(scratch, 'lessons', 'named.flac'), 'not really');
    writeFileSync(join(scratch, 'lessons', 'empty.json'), '');
    const found = audioFilesUnder(join(scratch, 'lessons'))
      .map((file) => `${file.path.slice(scratch.length + 1).replaceAll('\\', '/')}:${file.kind}`)
      .sort();
    expect(found).toEqual(['lessons/deep/take.bin:wav', 'lessons/named.flac:by its name']);
  });

  it('answers none for a folder that is not there', () => {
    expect(audioFilesUnder(join(scratch, 'missing'))).toEqual([]);
    expect(audioFilesUnder(null)).toEqual([]);
  });
});
