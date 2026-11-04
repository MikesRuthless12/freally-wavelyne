/**
 * ⛔ **What a release-window probe reads back from a file the application
 * wrote** — Phases M5 and M6's closeout (425.5b, `probe-m5.mjs`): a WAV decoded,
 * its sample peak, its integrated loudness by ITU-R BS.1770 (the K-weighting and
 * both gates), its pitch at a moment (YIN), and whether a file is audio at all
 * — by its first bytes, never by its name alone.
 *
 * ▶ **A second meter, not the application's own report.** A master's loudness
 * was the number the master's writer said it measured; here the file on disk is
 * read again by code that shares nothing with it. A pitch move and a stretch are
 * heard in the rendition the application wrote, against the source it wrote
 * before them. ⚠ Its own file rather than `probe-window.mjs`: these read files,
 * and that one drives windows. Pinned by `scripts/probe-audio.test.mjs` on
 * signals worked out by hand (EBU Tech 3341's tone, a gated quiet stretch, a
 * harmonic tone's fundamental).
 *
 * ⚠ Dependency-free: Node's `fs` and arithmetic.
 */

import { closeSync, existsSync, openSync, readdirSync, readSync, statSync } from 'node:fs';
import { extname, join } from 'node:path';

/** The WAVE format codes this reads: integer PCM, IEEE float, and the extensible wrapper. */
const PCM = 1;
const FLOAT = 3;
const EXTENSIBLE = 0xfffe;

/**
 * ⛔ **A WAV file's samples, every channel as floats in −1…1.** `bytes` is the
 * whole file (a `Buffer` or `Uint8Array`). Answers `{ format, channels,
 * sampleRate, bits, frames, data }` — `format` `pcm` or `float`, `data` one
 * `Float32Array` a channel.
 *
 * ⚠ Integer PCM of 8, 16, 24 or 32 bits and float of 32 or 64; the extensible
 * header is read through to its sub-format. A data chunk that says it runs past
 * the end of the file is read to the end (a writer cut short). Anything else
 * throws a sentence naming what was wrong.
 */
export function readWav(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const tag = (at) => String.fromCharCode(...bytes.subarray(at, at + 4));
  if (bytes.byteLength < 12 || tag(0) !== 'RIFF' || tag(8) !== 'WAVE') {
    throw new Error('not a WAV file: no RIFF/WAVE header');
  }
  let fmt = null;
  let data = null;
  for (let at = 12; at + 8 <= bytes.byteLength;) {
    const id = tag(at);
    const size = view.getUint32(at + 4, true);
    const body = at + 8;
    if (id === 'fmt ') {
      if (size < 16) throw new Error(`its fmt chunk is ${size} bytes, under 16`);
      let code = view.getUint16(body, true);
      if (code === EXTENSIBLE && size >= 40) code = view.getUint16(body + 24, true);
      fmt = {
        code,
        channels: view.getUint16(body + 2, true),
        sampleRate: view.getUint32(body + 4, true),
        blockAlign: view.getUint16(body + 12, true),
        bits: view.getUint16(body + 14, true),
      };
    } else if (id === 'data') {
      data = { at: body, size: Math.min(size, bytes.byteLength - body) };
      if (fmt !== null) break;
    }
    // ⚠ Chunks are word-aligned: an odd size carries a pad byte.
    at = body + size + (size % 2);
  }
  if (fmt === null) throw new Error('no fmt chunk');
  if (data === null) throw new Error('no data chunk');
  const { code, channels, sampleRate, bits } = fmt;
  if (channels < 1 || sampleRate < 1) {
    throw new Error(`${channels} channels at ${sampleRate} Hz`);
  }
  const width = bits / 8;
  const read = sampleReader(view, code, bits);
  if (read === null) throw new Error(`format ${code} at ${bits} bits is not one this reads`);
  const frames = Math.floor(data.size / (width * channels));
  const out = Array.from({ length: channels }, () => new Float32Array(frames));
  for (let frame = 0; frame < frames; frame += 1) {
    const base = data.at + frame * width * channels;
    for (let channel = 0; channel < channels; channel += 1) {
      out[channel][frame] = read(base + channel * width);
    }
  }
  return {
    format: code === FLOAT ? 'float' : 'pcm',
    channels,
    sampleRate,
    bits,
    frames,
    data: out,
  };
}

/** One sample's reader at a byte offset, or `null` for a format this does not read. */
function sampleReader(view, code, bits) {
  if (code === FLOAT) {
    if (bits === 32) return (at) => view.getFloat32(at, true);
    if (bits === 64) return (at) => view.getFloat64(at, true);
    return null;
  }
  if (code !== PCM) return null;
  switch (bits) {
    case 8:
      return (at) => (view.getUint8(at) - 128) / 128;
    case 16:
      return (at) => view.getInt16(at, true) / 32_768;
    case 24:
      return (at) => {
        const low = view.getUint16(at, true);
        const high = view.getInt8(at + 2);
        return (high * 65_536 + low) / 8_388_608;
      };
    case 32:
      return (at) => view.getInt32(at, true) / 2_147_483_648;
    default:
      return null;
  }
}

/** A WAV's length in seconds. */
export const secondsOf = (wav) => wav.frames / wav.sampleRate;

/** ⛔ The largest sample of any channel, in dBFS — `-Infinity` for silence. */
export function samplePeakDb(wav) {
  let peak = 0;
  for (const channel of wav.data) {
    for (const sample of channel) {
      const size = Math.abs(sample);
      if (size > peak) peak = size;
    }
  }
  return peak === 0 ? Number.NEGATIVE_INFINITY : 20 * Math.log10(peak);
}

/**
 * ⛔ **BS.1770's K-weighting at `rate`**: the head's high shelf, then the
 * revised low-frequency B-curve's high-pass — each `{ b: [b0, b1, b2], a: [a1,
 * a2] }`. ▶ libebur128's derivation of the standard's two stages, which gives
 * BS.1770's own 48 kHz coefficients exactly (b0 = 1.53512485958697 for the
 * shelf) and the same filters at any other rate.
 */
export function kWeighting(rate) {
  const shelf = (() => {
    const f0 = 1681.974450955533;
    const gain = 3.999843853973347;
    const q = 0.7071752369554196;
    const k = Math.tan((Math.PI * f0) / rate);
    const vh = 10 ** (gain / 20);
    const vb = vh ** 0.4996667741545416;
    const a0 = 1 + k / q + k * k;
    return {
      b: [
        (vh + (vb * k) / q + k * k) / a0,
        (2 * (k * k - vh)) / a0,
        (vh - (vb * k) / q + k * k) / a0,
      ],
      a: [(2 * (k * k - 1)) / a0, (1 - k / q + k * k) / a0],
    };
  })();
  const highPass = (() => {
    const f0 = 38.13547087602444;
    const q = 0.5003270373238773;
    const k = Math.tan((Math.PI * f0) / rate);
    const a0 = 1 + k / q + k * k;
    return { b: [1, -2, 1], a: [(2 * (k * k - 1)) / a0, (1 - k / q + k * k) / a0] };
  })();
  return [shelf, highPass];
}

/** BS.1770's absolute gate, LUFS. */
const ABSOLUTE_GATE = -70;
/** Its relative gate, LU under the absolutely-gated loudness. */
const RELATIVE_GATE = 10;
/** The loudness of a mean square of 1 through the K-weighting: −0.691 dB. */
const OFFSET = -0.691;

/**
 * ⛔⛔ **A FILE'S INTEGRATED LOUDNESS, LUFS — BS.1770 READ AGAIN, BY A SECOND
 * METER.** The K-weighted mean square of each channel over 400 ms blocks every
 * 100 ms; the absolute gate at −70 LUFS, then the relative gate 10 LU under
 * what passed it. ⚠ Every channel weighted 1 (mono and stereo, which is every
 * master this product writes). `null` for a file shorter than one block, or one
 * whose every block the absolute gate takes.
 */
export function integratedLoudness(wav) {
  const rate = wav.sampleRate;
  const hop = Math.round(rate / 10);
  const hops = Math.floor(wav.frames / hop);
  if (hops < 4) return null;
  // Each channel's K-weighted energy over each 100 ms hop.
  const energies = wav.data.map((samples) => {
    const sums = new Float64Array(hops);
    const stages = kWeighting(rate).map((stage) => ({ ...stage, z1: 0, z2: 0 }));
    for (let at = 0; at < hops * hop; at += 1) {
      let x = samples[at];
      for (const stage of stages) {
        // Transposed direct form II.
        const y = stage.b[0] * x + stage.z1;
        stage.z1 = stage.b[1] * x - stage.a[0] * y + stage.z2;
        stage.z2 = stage.b[2] * x - stage.a[1] * y;
        x = y;
      }
      sums[Math.floor(at / hop)] += x * x;
    }
    return sums;
  });
  // Each 400 ms block: its channels' mean squares, and its loudness.
  const blocks = [];
  for (let first = 0; first + 4 <= hops; first += 1) {
    const means = energies.map(
      (sums) => (sums[first] + sums[first + 1] + sums[first + 2] + sums[first + 3]) / (4 * hop),
    );
    const total = means.reduce((sum, mean) => sum + mean, 0);
    blocks.push({ means, loudness: total > 0 ? OFFSET + 10 * Math.log10(total) : -Infinity });
  }
  const over = (gate) => blocks.filter((block) => block.loudness > gate);
  const loudnessOf = (kept) => {
    const total = wav.data
      .map((_, channel) => kept.reduce((sum, block) => sum + block.means[channel], 0) / kept.length)
      .reduce((sum, mean) => sum + mean, 0);
    return OFFSET + 10 * Math.log10(total);
  };
  const absolute = over(ABSOLUTE_GATE);
  if (absolute.length === 0) return null;
  const relative = over(Math.max(ABSOLUTE_GATE, loudnessOf(absolute) - RELATIVE_GATE));
  return relative.length === 0 ? null : loudnessOf(relative);
}

/** Every channel mixed to one, over `[from, from + length)` frames (zero past the end). */
function monoSpan(wav, from, length) {
  const out = new Float64Array(length);
  for (const channel of wav.data) {
    for (let at = 0; at < length; at += 1) {
      const frame = from + at;
      if (frame >= 0 && frame < wav.frames) out[at] += channel[frame] / wav.channels;
    }
  }
  return out;
}

/** YIN's threshold on the cumulative mean-normalised difference. */
const YIN_THRESHOLD = 0.15;
/** Under this RMS a span is silence, with no pitch to read. */
const SILENT_RMS = 1e-4;

/**
 * ⛔ **THE PITCH AT `seconds`, BY YIN** (de Cheveigné and Kawahara, 2002):
 * the difference function over a window twice the longest period, normalised by
 * its running mean, the first dip under 0.15 followed to its floor and refined
 * between its neighbours. Answers `{ hz, clarity }` — `clarity` 1 less that
 * floor — or `null` for silence or a span past the file.
 *
 * ⚠ `minHz` and `maxHz` bound the periods searched (60 Hz to 2 kHz unless
 * said). With no dip under the threshold the deepest is taken, and its clarity
 * says how little to trust it.
 */
export function pitchAt(wav, seconds, { minHz = 60, maxHz = 2000 } = {}) {
  const rate = wav.sampleRate;
  const longest = Math.ceil(rate / minHz);
  const shortest = Math.max(2, Math.floor(rate / maxHz));
  const window = 2 * longest;
  const start = Math.round(seconds * rate);
  if (start < 0 || start + window + longest > wav.frames) return null;
  const x = monoSpan(wav, start, window + longest + 1);
  let energy = 0;
  for (let at = 0; at < window; at += 1) energy += x[at] * x[at];
  if (Math.sqrt(energy / window) < SILENT_RMS) return null;
  const difference = new Float64Array(longest + 2);
  for (let tau = 1; tau <= longest + 1; tau += 1) {
    let sum = 0;
    for (let at = 0; at < window; at += 1) {
      const step = x[at] - x[at + tau];
      sum += step * step;
    }
    difference[tau] = sum;
  }
  const normalised = new Float64Array(longest + 2);
  normalised[0] = 1;
  let running = 0;
  for (let tau = 1; tau <= longest + 1; tau += 1) {
    running += difference[tau];
    normalised[tau] = running === 0 ? 1 : (difference[tau] * tau) / running;
  }
  let chosen = -1;
  for (let tau = shortest; tau <= longest; tau += 1) {
    if (normalised[tau] < YIN_THRESHOLD) {
      while (tau + 1 <= longest && normalised[tau + 1] < normalised[tau]) tau += 1;
      chosen = tau;
      break;
    }
  }
  if (chosen < 0) {
    chosen = shortest;
    for (let tau = shortest; tau <= longest; tau += 1) {
      if (normalised[tau] < normalised[chosen]) chosen = tau;
    }
  }
  // A parabola through the dip and its two neighbours.
  const [before, at, after] = [normalised[chosen - 1], normalised[chosen], normalised[chosen + 1]];
  const bend = before - 2 * at + after;
  const shift = bend > 0 ? (0.5 * (before - after)) / bend : 0;
  const period = chosen + Math.max(-1, Math.min(1, shift));
  return { hz: rate / period, clarity: 1 - at };
}

/** The extensions of the formats a sound is written in. */
const AUDIO_EXTENSIONS = new Set([
  '.wav',
  '.wave',
  '.flac',
  '.ogg',
  '.oga',
  '.opus',
  '.mp3',
  '.m4a',
  '.aac',
  '.aif',
  '.aiff',
  '.aifc',
  '.caf',
  '.wv',
  '.pcm',
  '.raw',
]);

/**
 * ⛔ **What sound a file's first bytes say it holds**, or `null` for none:
 * `wav`, `flac`, `ogg`, `aiff`, `mp3` (an ID3 tag or an MPEG frame's sync),
 * `mp4` (an `ftyp` box), `caf` or `wavpack`. ⚠ A RIFF that is not WAVE (an AVI)
 * is no sound; at least twelve bytes are asked for, and fewer answer `null`.
 */
export function audioHead(head) {
  if (head.byteLength < 12) return null;
  const text = (from, to) => String.fromCharCode(...head.subarray(from, to));
  if (text(0, 4) === 'RIFF' && text(8, 12) === 'WAVE') return 'wav';
  if (text(0, 4) === 'fLaC') return 'flac';
  if (text(0, 4) === 'OggS') return 'ogg';
  if (text(0, 4) === 'FORM' && ['AIFF', 'AIFC'].includes(text(8, 12))) return 'aiff';
  if (text(0, 3) === 'ID3' || (head[0] === 0xff && (head[1] & 0xe0) === 0xe0)) return 'mp3';
  if (text(4, 8) === 'ftyp') return 'mp4';
  if (text(0, 4) === 'caff') return 'caf';
  if (text(0, 4) === 'wvpk') return 'wavpack';
  return null;
}

/** The first `count` bytes of a file, or fewer where it is shorter. */
function headOf(path, count = 16) {
  const handle = openSync(path, 'r');
  try {
    const head = new Uint8Array(count);
    const read = readSync(handle, head, 0, count, 0);
    return head.subarray(0, read);
  } finally {
    closeSync(handle);
  }
}

/**
 * ⛔ **Every file under `dir` that holds sound** — by its first bytes, or by an
 * audio format's extension — with its kind: `{ path, kind }`. ⚠ A missing
 * folder is none; a file that cannot be opened is listed with kind `unread`, so
 * a locked file is never taken for one that holds nothing.
 */
export function audioFilesUnder(dir) {
  const found = [];
  if (dir === null || dir === undefined || !existsSync(dir)) return found;
  const visit = (at) => {
    let entries = [];
    try {
      entries = readdirSync(at, { withFileTypes: true });
    } catch {
      return;
    }
    for (const entry of entries) {
      const path = join(at, entry.name);
      if (entry.isDirectory()) {
        visit(path);
        continue;
      }
      if (!entry.isFile()) continue;
      let kind = null;
      try {
        kind = statSync(path).size === 0 ? null : audioHead(headOf(path));
      } catch {
        kind = 'unread';
      }
      if (kind === null && AUDIO_EXTENSIONS.has(extname(entry.name).toLowerCase())) {
        kind = 'by its name';
      }
      if (kind !== null) found.push({ path, kind });
    }
  };
  visit(dir);
  return found;
}
