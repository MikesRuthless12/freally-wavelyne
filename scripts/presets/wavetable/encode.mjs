/**
 * ⛔ **Wavelyne Wavetable's patch blob, written here byte for byte as the engine reads it**
 * (`crates/wavelyne-wavetable/src/state/`) — for TASK-673's factory library, whose presets carry
 * a matrix, racks, arpeggio patterns and library multisamples beside their controls.
 *
 * ⚠ The engine's own decoder is the check: a blob it refuses is `FactoryError::BadState`, and
 * the factory's tests and the preset gate build every preset through it (`Part::build`).
 *
 * Layout (`state/mod.rs`): `"OSWT" version:u16 count:u16`, then per section
 * `tag:[u8;4] length:u32 payload`.
 */

/** Little-endian writer. */
class Bytes {
  constructor() {
    /** @type {number[]} */
    this.out = [];
  }
  u8(v) {
    if (!Number.isInteger(v) || v < 0 || v > 255) throw new Error(`u8 out of range: ${v}`);
    this.out.push(v);
    return this;
  }
  u16(v) {
    if (!Number.isInteger(v) || v < 0 || v > 65535) throw new Error(`u16 out of range: ${v}`);
    this.out.push(v & 255, (v >> 8) & 255);
    return this;
  }
  u32(v) {
    const b = Buffer.alloc(4);
    b.writeUInt32LE(v);
    this.out.push(...b);
    return this;
  }
  f32(v) {
    if (!Number.isFinite(v)) throw new Error(`not a number: ${v}`);
    const b = Buffer.alloc(4);
    b.writeFloatLE(v);
    this.out.push(...b);
    return this;
  }
  f64(v) {
    if (!Number.isFinite(v)) throw new Error(`not a number: ${v}`);
    const b = Buffer.alloc(8);
    b.writeDoubleLE(v);
    this.out.push(...b);
    return this;
  }
  ascii(text) {
    for (const c of Buffer.from(text, 'ascii')) this.out.push(c);
    return this;
  }
  bytes(list) {
    this.out.push(...list);
    return this;
  }
}

/**
 * One matrix slot: `source` (id) → `destination` (control index) by `amount` (−1 … 1).
 *
 * @typedef {{ source: number, destination: number, amount: number, curve?: number,
 *   aux?: number, bipolar?: boolean, unipolar?: boolean, rectify?: boolean, quantize?: number,
 *   rise?: number, fall?: number }} Slot
 */

/**
 * `MTRX`: 28 bytes a slot (`modulation/matrix.rs`, `Matrix::encode`).
 *
 * @param {Slot[]} slots
 */
export function matrix(slots) {
  if (slots.length > 64) throw new Error(`${slots.length} matrix slots, 64 at most`);
  const w = new Bytes();
  for (const s of slots) {
    const amount = s.amount;
    if (!(amount >= -1 && amount <= 1)) throw new Error(`matrix amount ${amount}`);
    if (s.bipolar && s.unipolar) throw new Error('a slot is bipolar or unipolar, not both');
    w.u16(s.source)
      .u16(s.destination)
      .f32(amount)
      .f32(s.curve ?? 0)
      .u16(s.aux ?? 0);
    const flags = (s.bipolar ? 1 : 0) | (s.unipolar ? 2 : 0) | (s.rectify ? 8 : 0);
    w.u8(flags)
      .f32(0)
      .f32(s.rise ?? 0)
      .f32(s.fall ?? 0)
      .u8(s.quantize ?? 0);
  }
  return w.out;
}

/**
 * One rack module (`state/sections/rack.rs`): a roster type id or a rack unit, its controls by
 * position, its routes (a macro or wheel moving one of its controls).
 *
 * @typedef {{ kind: string, on?: boolean, controls: number[],
 *   routes?: { control: number, source: number, amount: number }[] }} Module
 */

/** @param {Bytes} w @param {Module} m */
function writeModule(w, m) {
  if (!/^[A-Za-z0-9_.@-]{1,64}$/.test(m.kind)) throw new Error(`module kind ${m.kind}`);
  w.u8(m.kind.length)
    .ascii(m.kind)
    .u8(m.on === false ? 0 : 1);
  w.u16(m.controls.length);
  for (const v of m.controls) w.f64(v);
  w.u32(0); // no device data
  const routes = m.routes ?? [];
  if (routes.length > 16) throw new Error('16 routes a module at most');
  w.u8(routes.length);
  for (const r of routes) {
    if (!(r.amount >= -1 && r.amount <= 1)) throw new Error(`route amount ${r.amount}`);
    w.u16(r.control).u8(r.source).f64(r.amount);
  }
  w.u8(0); // no bands
}

/**
 * `FXRK`: the master's, bus 1's and bus 2's racks.
 *
 * @param {Module[][]} chains three lists
 */
export function rack(chains) {
  if (chains.every((c) => c.length === 0)) return [];
  const w = new Bytes().u8(1);
  for (const chain of chains) {
    if (chain.length > 16) throw new Error('16 modules a rack at most');
    w.u8(chain.length);
    for (const m of chain) writeModule(w, m);
  }
  return w.out;
}

/**
 * One oscillator's sample data (`state/sections/sample.rs`): a library instrument rendered into
 * a multisample by its layout.
 *
 * @typedef {{ instrument?: string, root?: number, layout?: { step: number, low: number,
 *   high: number, layers: number, takes: number, hold: number } }} OscSample
 */

const DEFAULT_LAYOUT = { step: 4, low: 24, high: 108, layers: 2, takes: 1, hold: 2.0 };

/** @param {OscSample[]} oscillators three */
export function samples(oscillators) {
  if (oscillators.every((o) => !o || !o.instrument)) return [];
  const w = new Bytes().u8(1);
  for (const o of oscillators) {
    const layout = { ...DEFAULT_LAYOUT, ...(o?.layout ?? {}) };
    w.u8(0)
      .f32(o?.root ?? 60)
      .f32(0)
      .f32(0)
      .f32(0)
      .f32(1);
    w.u16(0);
    const id = o?.instrument ?? '';
    if (!/^[\x20-\x7e]{0,128}$/.test(id)) throw new Error(`instrument id ${id}`);
    w.u8(id.length).ascii(id);
    w.u8(layout.step).u8(layout.low).u8(layout.high).u8(layout.layers).u8(layout.takes);
    w.f32(layout.hold);
  }
  return w.out;
}

/**
 * ⛔ **The blob**: only the sections with something in them, in the engine's order.
 *
 * @param {{ matrix?: number[], samples?: number[], arps?: number[], rack?: number[] }} sections
 */
export function patch(sections) {
  const order = [
    ['MTRX', sections.matrix],
    ['SMPL', sections.samples],
    ['ARPS', sections.arps],
    ['FXRK', sections.rack],
  ].filter(([, payload]) => payload && payload.length > 0);
  if (order.length === 0) return [];
  const w = new Bytes().ascii('OSWT').u16(1).u16(order.length);
  for (const [tag, payload] of order) w.ascii(tag).u32(payload.length).bytes(payload);
  if (w.out.length > 64 * 1024) throw new Error(`a blob of ${w.out.length} bytes`);
  return w.out;
}

/** Bytes as padded base64 (RFC 4648), as `factory.rs` reads a preset's `state`. */
export function base64(bytes) {
  return Buffer.from(bytes).toString('base64');
}
