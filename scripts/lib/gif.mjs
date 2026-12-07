/**
 * ⛔⛔ **AN ANIMATED GIF, READ AND WRITTEN** — TASK-679D (the owner, 2026-11-16, of the status
 * bar's logo: *"Shrink the file"*).
 *
 * ▶ The status bar's logo was a 300×300, 39-frame GIF drawn in a 16 px box and replaying all
 * session: 1.4 MB shipped, about 14 MB of decoded frames held per window, and 90,000 pixels
 * decoded and uploaded twenty times a second to draw 256. `cold_start_budget.rs` could only put a
 * ceiling on it, and said why: *"There is no GIF downscaler in this repository … re-encoding an
 * animated GIF means an LZW encoder and a palette"*. This is that piece of work, in the shape of
 * `png.mjs` beside it: a decoder to whole RGBA frames, and an encoder from them, with no
 * dependency. The resize between the two is `png.mjs`'s own box filter.
 *
 * ## What it reads
 *
 * GIF87a and GIF89a: the global and local colour tables, interlaced images, a transparent
 * colour, each frame's delay and disposal (keep, restore to background, restore to previous),
 * and the Netscape loop count. Every frame is composed onto the logical screen, so what comes
 * back is what a viewer would show: `frames[n].data` is the whole picture at that moment.
 *
 * ## What it writes
 *
 * One palette for the whole animation (median cut over every frame's colours, at most 256, one
 * of them transparent when any pixel is), every frame whole, its delay kept, looping as it was
 * told. ⚠ Whole frames, not the changed rectangle: at the sizes this is for (a 48 px mark) the
 * difference is a few kilobytes, and a frame that is simply itself cannot be composed wrongly.
 */

const TRAILER = 0x3b;
const EXTENSION = 0x21;
const IMAGE = 0x2c;
const GRAPHIC_CONTROL = 0xf9;
const APPLICATION = 0xff;

/** ⚠ A code never grows past this: the format's own limit. */
const MAX_CODE_BITS = 12;

/** Reads the sub-blocks at `at` into one buffer; answers `[bytes, offset after the terminator]`. */
function subBlocks(buffer, at) {
  const parts = [];
  let offset = at;
  for (;;) {
    const size = buffer[offset];
    if (size === undefined) throw new Error('the GIF ends inside a block');
    offset += 1;
    if (size === 0) break;
    parts.push(buffer.subarray(offset, offset + size));
    offset += size;
  }
  return [Buffer.concat(parts), offset];
}

/** LZW, as GIF packs it: least significant bit first, codes that grow to twelve bits. */
function unpack(data, minCodeSize, pixels) {
  const clear = 1 << minCodeSize;
  const end = clear + 1;
  const out = new Uint8Array(pixels);
  const prefix = new Int32Array(1 << MAX_CODE_BITS);
  const suffix = new Uint8Array(1 << MAX_CODE_BITS);
  const stack = new Uint8Array((1 << MAX_CODE_BITS) + 1);
  for (let code = 0; code < clear; code += 1) suffix[code] = code;

  let bits = minCodeSize + 1;
  let next = end + 1;
  let previous = -1;
  let first = 0;
  let held = 0;
  let count = 0;
  let written = 0;
  for (let at = 0; at < data.length && written < pixels;) {
    while (count < bits && at < data.length) {
      held |= data[at] << count;
      count += 8;
      at += 1;
    }
    if (count < bits) break;
    let code = held & ((1 << bits) - 1);
    held >>>= bits;
    count -= bits;
    if (code === clear) {
      bits = minCodeSize + 1;
      next = end + 1;
      previous = -1;
      continue;
    }
    if (code === end) break;
    if (previous === -1) {
      out[written] = suffix[code];
      written += 1;
      previous = code;
      first = code;
      continue;
    }
    const taken = code;
    let depth = 0;
    if (code >= next) {
      // ⚠ The one code that names itself: the previous string and its own first byte.
      stack[depth] = first;
      depth += 1;
      code = previous;
    }
    while (code >= clear) {
      stack[depth] = suffix[code];
      depth += 1;
      code = prefix[code];
    }
    first = suffix[code];
    stack[depth] = first;
    depth += 1;
    while (depth > 0 && written < pixels) {
      depth -= 1;
      out[written] = stack[depth];
      written += 1;
    }
    if (next < 1 << MAX_CODE_BITS) {
      prefix[next] = previous;
      suffix[next] = first;
      next += 1;
      if (next === 1 << bits && bits < MAX_CODE_BITS) bits += 1;
    }
    previous = taken;
  }
  return out;
}

/** The rows of an interlaced image, in the order they are stored. */
function interlacedRows(height) {
  const rows = [];
  for (const [start, step] of [
    [0, 8],
    [4, 8],
    [2, 4],
    [1, 2],
  ]) {
    for (let row = start; row < height; row += step) rows.push(row);
  }
  return rows;
}

/**
 * ⛔ **Reads an animated GIF into whole frames.**
 *
 * @param {Buffer} buffer
 * @returns {{ width: number, height: number, loop: number | null,
 *   frames: { delayMs: number, data: Buffer }[] }} `loop` is how many times it repeats (0: for
 *   ever), or `null` when the file does not say; each frame's `data` is RGBA, the whole picture.
 */
export function decodeGif(buffer) {
  const signature = buffer.subarray(0, 6).toString('latin1');
  if (signature !== 'GIF89a' && signature !== 'GIF87a') throw new Error('not a GIF');
  const width = buffer.readUInt16LE(6);
  const height = buffer.readUInt16LE(8);
  const packed = buffer[10];
  let offset = 13;
  let globalTable = null;
  if (packed & 0x80) {
    const size = 3 * (1 << ((packed & 7) + 1));
    globalTable = buffer.subarray(offset, offset + size);
    offset += size;
  }

  const canvas = Buffer.alloc(width * height * 4);
  const frames = [];
  let loop = null;
  /** The frame's control, read before its image: delay, disposal, transparent colour. */
  let control = { delayMs: 0, disposal: 0, transparent: -1 };

  for (;;) {
    const kind = buffer[offset];
    if (kind === undefined || kind === TRAILER) break;
    offset += 1;
    if (kind === EXTENSION) {
      const label = buffer[offset];
      offset += 1;
      if (label === GRAPHIC_CONTROL) {
        const flags = buffer[offset + 1];
        control = {
          delayMs: buffer.readUInt16LE(offset + 2) * 10,
          disposal: (flags >> 2) & 7,
          transparent: flags & 1 ? buffer[offset + 4] : -1,
        };
        [, offset] = subBlocks(buffer, offset);
        continue;
      }
      if (label === APPLICATION) {
        const name = buffer.subarray(offset + 1, offset + 12).toString('latin1');
        const [body, after] = subBlocks(buffer, offset + 12);
        if (name === 'NETSCAPE2.0' && body[0] === 1) loop = body.readUInt16LE(1);
        offset = after;
        continue;
      }
      [, offset] = subBlocks(buffer, offset);
      continue;
    }
    if (kind !== IMAGE) throw new Error(`the GIF has a block this reader does not know: ${kind}`);

    const left = buffer.readUInt16LE(offset);
    const top = buffer.readUInt16LE(offset + 2);
    const frameWidth = buffer.readUInt16LE(offset + 4);
    const frameHeight = buffer.readUInt16LE(offset + 6);
    const flags = buffer[offset + 8];
    offset += 9;
    let table = globalTable;
    if (flags & 0x80) {
      const size = 3 * (1 << ((flags & 7) + 1));
      table = buffer.subarray(offset, offset + size);
      offset += size;
    }
    if (table === null) throw new Error('the GIF has a frame with no colour table');
    const minCodeSize = buffer[offset];
    const [data, after] = subBlocks(buffer, offset + 1);
    offset = after;

    const indexes = unpack(data, minCodeSize, frameWidth * frameHeight);
    const rows = flags & 0x40 ? interlacedRows(frameHeight) : null;
    // ⚠ What a "restore to previous" frame puts back: the picture before it was drawn.
    const before = control.disposal === 3 ? Buffer.from(canvas) : null;

    for (let y = 0; y < frameHeight; y += 1) {
      const row = rows === null ? y : rows[y];
      if (top + row >= height) continue;
      for (let x = 0; x < frameWidth; x += 1) {
        if (left + x >= width) continue;
        const index = indexes[y * frameWidth + x];
        if (index === control.transparent) continue;
        const at = ((top + row) * width + left + x) * 4;
        canvas[at] = table[index * 3];
        canvas[at + 1] = table[index * 3 + 1];
        canvas[at + 2] = table[index * 3 + 2];
        canvas[at + 3] = 255;
      }
    }
    frames.push({ delayMs: control.delayMs, data: Buffer.from(canvas) });

    if (control.disposal === 2) {
      for (let y = top; y < Math.min(height, top + frameHeight); y += 1) {
        canvas.fill(
          0,
          (y * width + left) * 4,
          (y * width + Math.min(width, left + frameWidth)) * 4,
        );
      }
    } else if (before !== null) {
      before.copy(canvas);
    }
    control = { delayMs: 0, disposal: 0, transparent: -1 };
  }
  return { width, height, loop, frames };
}

/** ⚠ An alpha under this is no pixel at all: GIF has one transparent colour, not a scale. */
const OPAQUE_FROM = 128;

/**
 * ⛔ **A palette for every frame at once**: median cut over the colours the frames use, at most
 * `most` of them. ⚠ One palette, so a colour is the same index in every frame and nothing
 * flickers between two frames' different choices of nearest.
 */
function paletteOf(frames, most) {
  /** Each colour used, and how many pixels use it. */
  const counts = new Map();
  for (const { data } of frames) {
    for (let at = 0; at < data.length; at += 4) {
      if (data[at + 3] < OPAQUE_FROM) continue;
      const colour = (data[at] << 16) | (data[at + 1] << 8) | data[at + 2];
      counts.set(colour, (counts.get(colour) ?? 0) + 1);
    }
  }
  const colours = [...counts.entries()].map(([colour, count]) => ({
    r: colour >> 16,
    g: (colour >> 8) & 255,
    b: colour & 255,
    count,
  }));
  if (colours.length <= most) return colours.map(({ r, g, b }) => [r, g, b]);

  /** A box of colours and the channel it is widest in. */
  const boxOf = (members) => {
    let widest = 'r';
    let span = -1;
    for (const channel of ['r', 'g', 'b']) {
      let low = 255;
      let high = 0;
      for (const each of members) {
        if (each[channel] < low) low = each[channel];
        if (each[channel] > high) high = each[channel];
      }
      if (high - low > span) {
        span = high - low;
        widest = channel;
      }
    }
    return { members, widest, span, weight: members.reduce((sum, each) => sum + each.count, 0) };
  };
  const boxes = [boxOf(colours)];
  while (boxes.length < most) {
    // ⚠ The box that most needs splitting: the widest, weighed by how many pixels are in it.
    let pick = -1;
    let score = -1;
    boxes.forEach((box, index) => {
      if (box.members.length < 2) return;
      const worth = box.span * Math.sqrt(box.weight);
      if (worth > score) {
        score = worth;
        pick = index;
      }
    });
    if (pick === -1) break;
    const { members, widest, weight } = boxes[pick];
    members.sort((a, b) => a[widest] - b[widest]);
    // Cut where half the pixels are on each side, never leaving a side empty.
    let run = 0;
    let cut = 1;
    for (let index = 0; index < members.length - 1; index += 1) {
      run += members[index].count;
      cut = index + 1;
      if (run >= weight / 2) break;
    }
    boxes.splice(pick, 1, boxOf(members.slice(0, cut)), boxOf(members.slice(cut)));
  }
  return boxes.map(({ members, weight }) => {
    const mean = (channel) =>
      Math.round(members.reduce((sum, each) => sum + each[channel] * each.count, 0) / weight);
    return [mean('r'), mean('g'), mean('b')];
  });
}

/** LZW, packed as GIF wants it: answers the image data as sub-blocks, the code size first. */
function pack(indexes, minCodeSize) {
  const clear = 1 << minCodeSize;
  const end = clear + 1;
  const bytes = [];
  let held = 0;
  let count = 0;
  let bits = minCodeSize + 1;
  const emit = (code) => {
    held |= code << count;
    count += bits;
    while (count >= 8) {
      bytes.push(held & 255);
      held >>>= 8;
      count -= 8;
    }
  };
  let table = new Map();
  let next = end + 1;
  emit(clear);
  let prefix = indexes[0];
  for (let at = 1; at < indexes.length; at += 1) {
    const byte = indexes[at];
    const key = (prefix << 8) | byte;
    const known = table.get(key);
    if (known !== undefined) {
      prefix = known;
      continue;
    }
    emit(prefix);
    if (next < 1 << MAX_CODE_BITS) {
      table.set(key, next);
      // ⚠ The decoder grows its codes one entry behind the encoder: the width changes once the
      // code just added no longer fits.
      if (next === 1 << bits) bits += 1;
      next += 1;
    } else {
      emit(clear);
      table = new Map();
      next = end + 1;
      bits = minCodeSize + 1;
    }
    prefix = byte;
  }
  if (indexes.length > 0) emit(prefix);
  emit(end);
  if (count > 0) bytes.push(held & 255);

  const out = [minCodeSize];
  for (let at = 0; at < bytes.length; at += 255) {
    const part = bytes.slice(at, at + 255);
    out.push(part.length, ...part);
  }
  out.push(0);
  return Buffer.from(out);
}

/**
 * ⛔ **Writes whole RGBA frames as an animated GIF.**
 *
 * @param {{ width: number, height: number, loop?: number | null,
 *   frames: { delayMs: number, data: Buffer }[] }} animation `loop` 0 repeats for ever, `null`
 *   plays once and says nothing; a delay is rounded to the format's hundredths of a second.
 * @returns {Buffer}
 */
export function encodeGif({ width, height, loop = 0, frames }) {
  if (frames.length === 0) throw new Error('a GIF needs a frame');
  for (const { data } of frames) {
    if (data.length !== width * height * 4) throw new Error('a frame is not the picture’s size');
  }
  const clear = frames.some(({ data }) => {
    for (let at = 3; at < data.length; at += 4) if (data[at] < OPAQUE_FROM) return true;
    return false;
  });
  const palette = paletteOf(frames, clear ? 255 : 256);
  // ⚠ The transparent colour is the last index, after every real one.
  const transparent = clear ? palette.length : -1;
  const used = palette.length + (clear ? 1 : 0);
  let tableBits = 1;
  while (1 << tableBits < used) tableBits += 1;
  const table = Buffer.alloc(3 * (1 << tableBits));
  palette.forEach(([r, g, b], index) => {
    table[index * 3] = r;
    table[index * 3 + 1] = g;
    table[index * 3 + 2] = b;
  });

  /** The nearest palette colour to each colour met, remembered. */
  const nearest = new Map();
  const indexOf = (r, g, b) => {
    const colour = (r << 16) | (g << 8) | b;
    const known = nearest.get(colour);
    if (known !== undefined) return known;
    let best = 0;
    let least = Infinity;
    for (let index = 0; index < palette.length; index += 1) {
      const [pr, pg, pb] = palette[index];
      const distance = (pr - r) ** 2 + (pg - g) ** 2 + (pb - b) ** 2;
      if (distance < least) {
        least = distance;
        best = index;
      }
    }
    nearest.set(colour, best);
    return best;
  };

  const parts = [];
  const header = Buffer.alloc(13);
  header.write('GIF89a', 0, 'latin1');
  header.writeUInt16LE(width, 6);
  header.writeUInt16LE(height, 8);
  header[10] = 0x80 | ((tableBits - 1) << 4) | (tableBits - 1);
  parts.push(header, table);
  if (loop !== null) {
    const repeat = Buffer.from([
      EXTENSION,
      APPLICATION,
      11,
      ...Buffer.from('NETSCAPE2.0'),
      3,
      1,
      0,
      0,
      0,
    ]);
    repeat.writeUInt16LE(loop, 16);
    parts.push(repeat);
  }
  const minCodeSize = Math.max(2, tableBits);
  for (const { delayMs, data } of frames) {
    const control = Buffer.from([EXTENSION, GRAPHIC_CONTROL, 4, 0, 0, 0, 0, 0]);
    // ⚠ Each frame is the whole picture: with a transparent colour the frame before it must be
    // cleared first (disposal 2), or its pixels would show through.
    control[3] = clear ? (2 << 2) | 1 : 1 << 2;
    control.writeUInt16LE(Math.max(0, Math.round(delayMs / 10)), 4);
    control[6] = clear ? transparent : 0;
    const image = Buffer.alloc(10);
    image[0] = IMAGE;
    image.writeUInt16LE(width, 5);
    image.writeUInt16LE(height, 7);
    const indexes = new Uint8Array(width * height);
    for (let at = 0; at < indexes.length; at += 1) {
      const from = at * 4;
      indexes[at] =
        data[from + 3] < OPAQUE_FROM
          ? transparent
          : indexOf(data[from], data[from + 1], data[from + 2]);
    }
    parts.push(control, image, pack(indexes, minCodeSize));
  }
  parts.push(Buffer.from([TRAILER]));
  return Buffer.concat(parts);
}
