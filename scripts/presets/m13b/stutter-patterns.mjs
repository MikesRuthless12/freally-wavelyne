/**
 * ⛔⛔ **Wavelyne Stutter's step patterns, written here in its own blob** — the `STS1` bytes its
 * `load_state` reads (`crates/wavelyne-dsp/src/devices/character/stutter.rs`,
 * `StutterState::decode`), so the gate renders exactly what a user loads.
 *
 * A pattern is up to 32 steps on each of nineteen lanes; a lane is a row of **blocks**, each
 * switched on from the step it starts on through the steps it covers. Here a row is written as a
 * string a step a character: `x` a block starts, `=` the block goes on, `-` the lane is off. So
 * `x===----x=------` is a four-step block on the first beat and a two-step one on the third.
 *
 * ⛔ Everything the device would refuse (a lane order that is not a permutation, a mixer value out
 * of its range, a lock out of bounds) is refused here first, so a library never ships a blob its
 * device turns away.
 */

/** The lanes, by number (`stutter::lane`). */
export const LANE = {
  repeat: 0,
  reverse: 1,
  gate: 2,
  tapeStop: 3,
  halfTime: 4,
  scratch: 5,
  pitch: 6,
  shuffle: 7,
  ring: 8,
  crush: 9,
  distortion: 10,
  filter: 11,
  phaser: 12,
  modulation: 13,
  delay: 14,
  reverb: 15,
  tuned: 16,
  spectral: 17,
  level: 18,
};
const LANES = 19;
const PATTERNS = 12;
const MAX_STEPS = 32;

/** ⛔ A row's covered steps and its blocks' starts, as the two bit masks the blob holds. */
export function rowBits(row) {
  if (row.length > MAX_STEPS) throw new Error(`a row of ${row.length} steps`);
  let on = 0;
  let start = 0;
  let open = false;
  [...row].forEach((c, step) => {
    const bit = 2 ** step;
    if (c === 'x') {
      on += bit;
      start += bit;
      open = true;
    } else if (c === '=') {
      if (!open) throw new Error(`a block goes on before it starts: ${row}`);
      on += bit;
    } else if (c === '-') {
      open = false;
    } else throw new Error(`a row's step ${c}: ${row}`);
  });
  return { on, start };
}

/** A lane's mixer at its defaults (`LaneMixer::default`). */
const MIXER = { filter: 0, frequency: 1000, q: 0.707, mix: 1, pan: 0, volume: 1, timing: 0 };

/**
 * ⛔⛔ **The blob**: `patterns` a list of up to twelve `{ seed, lanes: { <lane>: row } }`
 * (pattern 1 first; the rest empty), `mixers` a lane's mixer changes by its name
 * (`{ filter, frequency, q, mix, pan, volume, timing }`), `order` the lanes' names first to last
 * (every lane, once) when not the default, `locks` per-step locks
 * (`{ pattern, lane, step, slot, source, a, b, c }`).
 */
export function blob({ patterns = [], mixers = {}, order = null, locks = [] }) {
  if (patterns.length > PATTERNS) throw new Error(`${patterns.length} patterns`);
  const bytes = [];
  const u8 = (v) => bytes.push(v & 0xff);
  const u16 = (v) => bytes.push(v & 0xff, (v >>> 8) & 0xff);
  const u32 = (v) => bytes.push(v & 0xff, (v >>> 8) & 0xff, (v >>> 16) & 0xff, (v >>> 24) & 0xff);
  const f32 = (v) => {
    const b = Buffer.alloc(4);
    b.writeFloatLE(v);
    bytes.push(...b);
  };
  bytes.push(...Buffer.from('STS1', 'latin1'));
  for (let p = 0; p < PATTERNS; p += 1) {
    const pattern = patterns[p] ?? { seed: 0, lanes: {} };
    u32(pattern.seed ?? 0);
    const rows = Array.from({ length: LANES }, () => ({ on: 0, start: 0 }));
    for (const [name, row] of Object.entries(pattern.lanes ?? {})) {
      if (!(name in LANE)) throw new Error(`no lane ${name}`);
      rows[LANE[name]] = rowBits(row);
    }
    for (const { on, start } of rows) {
      u32(on);
      u32(start);
    }
  }
  const sequence = order
    ? order.map((name) => {
        if (!(name in LANE)) throw new Error(`no lane ${name}`);
        return LANE[name];
      })
    : [...Array(LANES).keys()];
  if (sequence.length !== LANES || new Set(sequence).size !== LANES)
    throw new Error('a lane order that is not every lane once');
  sequence.forEach(u8);
  for (let lane = 0; lane < LANES; lane += 1) {
    const name = Object.keys(LANE).find((n) => LANE[n] === lane);
    const m = { ...MIXER, ...(mixers[name] ?? {}) };
    const sane =
      Number.isInteger(m.filter) &&
      m.filter >= 0 &&
      m.filter <= 4 &&
      m.frequency >= 20 &&
      m.frequency <= 20000 &&
      m.q >= 0.1 &&
      m.q <= 20 &&
      m.mix >= 0 &&
      m.mix <= 1 &&
      m.pan >= -1 &&
      m.pan <= 1 &&
      m.volume >= 0 &&
      m.volume <= 2 &&
      Number.isInteger(m.timing) &&
      m.timing >= 0 &&
      m.timing <= 3;
    if (!sane) throw new Error(`lane ${name}'s mixer: ${JSON.stringify(m)}`);
    u8(m.filter);
    for (const v of [m.frequency, m.q, m.mix, m.pan, m.volume]) f32(v);
    u8(m.timing);
  }
  u16(locks.length);
  for (const lock of locks) {
    const lane = typeof lock.lane === 'string' ? LANE[lock.lane] : lock.lane;
    const sane =
      lock.pattern >= 0 &&
      lock.pattern < PATTERNS &&
      lane >= 0 &&
      lane < LANES &&
      lock.step >= 0 &&
      lock.step < MAX_STEPS &&
      lock.slot >= 0 &&
      lock.source >= 0 &&
      lock.source < 11 &&
      lock.a >= 0 &&
      lock.a <= 1 &&
      lock.b >= 0 &&
      lock.b <= 1 &&
      lock.c >= 0 &&
      lock.c <= 64;
    if (!sane) throw new Error(`a lock out of bounds: ${JSON.stringify(lock)}`);
    for (const v of [lock.pattern, lane, lock.step, lock.slot, lock.source]) u8(v);
    for (const v of [lock.a, lock.b, lock.c]) f32(v);
  }
  return Uint8Array.from(bytes);
}
