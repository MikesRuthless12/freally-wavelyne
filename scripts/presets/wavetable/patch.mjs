/**
 * ⛔ **One Wavelyne Wavetable patch, built from musical intent** — the vocabulary TASK-673's
 * recipes are written in: oscillators, the sub and the noise, two filters, envelopes and LFOs,
 * the matrix, eight macros, the effects racks, the arpeggiator and library multisamples.
 *
 * Every control is checked against the engine's own table (`controls.json`, pinned by
 * `library_tests.rs`): an id it has not got, a value outside its range or a choice it does not
 * list throws here, never in the gate.
 */

import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import * as encode from './encode.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));

/** ⛔ The engine's controls, sources, warps, filter types, rack units and the library's rows. */
export const CONTROLS = JSON.parse(readFileSync(join(HERE, 'controls.json'), 'utf8'));

const BY_ID = new Map(CONTROLS.params.map((p) => [p.id, p]));
const HOSTED = new Map(
  [...CONTROLS.hosted, ...CONTROLS.rackUnits].map((d) => [
    d.type,
    { ...d, byId: new Map(d.params.map((p) => [p.id, p])) },
  ]),
);

/** A matrix source by name: `env1` … `env4`, `lfo1` … `lfo10`, `macro1` … `macro8`, and more. */
export function source(name) {
  let m;
  if ((m = /^env([1-4])$/.exec(name))) return Number(m[1]);
  if ((m = /^lfo(10|[1-9])$/.exec(name))) return 7 + Number(m[1]);
  if ((m = /^macro([1-8])$/.exec(name))) return 23 + Number(m[1]);
  if ((m = /^mseg([1-4])$/.exec(name))) return 47 + Number(m[1]);
  if ((m = /^random([1-4])$/.exec(name))) return 51 + Number(m[1]);
  const named = {
    velocity: 32,
    note: 33,
    modwheel: 34,
    aftertouch: 35,
    pitchwheel: 36,
    timbre: 37,
    pressure: 38,
    noterandom: 40,
    alternate: 41,
    constant: 42,
    gate: 44,
  };
  if (name in named) return named[name];
  throw new Error(`no source ${name}`);
}

/** The index of a choice by its label, or throw. */
function choiceOf(param, label) {
  if (typeof label === 'number') return label;
  const at = param.choices.indexOf(label);
  if (at < 0) throw new Error(`${param.id} has no choice "${label}" (${param.choices.join(', ')})`);
  return at;
}

/** A control's value, checked. */
function checked(param, value) {
  const v =
    typeof value === 'boolean'
      ? Number(value)
      : param.choices.length > 0
        ? choiceOf(param, value)
        : value;
  if (!Number.isFinite(v) || v < param.min || v > param.max) {
    throw new Error(`${param.id} = ${value} is outside ${param.min} … ${param.max}`);
  }
  return Math.round(v * 1e4) / 1e4;
}

export class Patch {
  constructor() {
    /** @type {Map<string, number>} */
    this.values = new Map();
    /** @type {encode.Slot[]} */
    this.slots = [];
    /** @type {encode.Module[][]} */
    this.racks = [[], [], []];
    /** @type {encode.OscSample[]} */
    this.oscSamples = [null, null, null];
    /** @type {{ label: string, param: string }[]} */
    this.macroList = [];
  }

  /** Set a control by id; a choice by its label. */
  v(id, value) {
    const param = BY_ID.get(id);
    if (!param) throw new Error(`no control ${id}`);
    this.values.set(id, checked(param, value));
    return this;
  }

  /**
   * ⛔ **Whether moving control `id` can change the sound** — so no macro is a knob on nothing
   * (a table position on a one-frame table, a detune with one unison voice, a filter switched
   * off, an envelope nothing reads).
   */
  live(id) {
    const on = (x) => this.get(x) >= 0.5;
    let m;
    if ((m = /^osc([123])_(.+)$/.exec(id))) {
      const [, n, field] = m;
      if (!on(`osc${n}_on`)) return false;
      const kind = CONTROLS.params.find((p) => p.id === `osc${n}_kind`).choices[
        this.get(`osc${n}_kind`)
      ];
      const table = CONTROLS.params.find((p) => p.id === `osc${n}_table`).choices[
        this.get(`osc${n}_table`)
      ];
      if (field === 'position') {
        if (kind === 'Multisample') return false;
        if (kind === 'Spectral') {
          const src = CONTROLS.params.find((p) => p.id === `osc${n}_spectral_source`).choices[
            this.get(`osc${n}_spectral_source`)
          ];
          return src === 'Harmonics' || !['Saw', 'Square'].includes(table);
        }
        return !['Saw', 'Square', 'From File'].includes(table);
      }
      if (['detune', 'blend', 'width', 'position_spread', 'warp_spread'].includes(field))
        return this.get(`osc${n}_unison`) > 1;
      if ((m = /^warp([12])_amount$/.exec(field))) return this.get(`osc${n}_warp${m[1]}`) !== 0;
      if ((m = /^spectral_warp([12])_amount$/.exec(field)))
        return kind === 'Spectral' && this.get(`osc${n}_spectral_warp${m[1]}`) !== 0;
      return true;
    }
    if ((m = /^filter([12])_(.+)$/.exec(id))) return on(`filter${m[1]}_on`);
    if (id.startsWith('sub_')) return on('sub_on');
    if (id.startsWith('noise_')) return on('noise_on');
    if ((m = /^env([1-4])_(.+)$/.exec(id))) {
      const n = Number(m[1]);
      if (n > 1 && !this.slots.some((s) => s.source === n || s.aux === n)) return false;
      if (m[2] === 'decay' && n === 1)
        return this.get('env1_sustain') < 100 || this.get('env1_mode') === 1;
      return true;
    }
    if ((m = /^lfo(10|[1-9])_/.exec(id))) {
      const s = 7 + Number(m[1]);
      return this.slots.some((x) => x.source === s || x.aux === s);
    }
    return true;
  }

  /**
   * ⛔ **A macro's routes made to move something.** Routes on what this patch does not play are
   * dropped (a shared macro set names a few candidates); a macro left with none is the recipe's
   * error, said by [`deadMacroRoutes`].
   */
  finalize() {
    this.slots = this.slots.filter((slot) => {
      const macro = (slot.source >= 24 && slot.source <= 31) || (slot.aux >= 24 && slot.aux <= 31);
      return !macro || this.live(CONTROLS.params[slot.destination].id);
    });
    return this;
  }

  /** ⛔ A warp slot to move, made where none is: `osc{n}_warp{k}_amount`, warp `name` at 0. */
  warpRoute(n, amount, name = 'Bend Both') {
    for (const k of [2, 1]) {
      if (this.get(`osc${n}_warp${k}`) === 0) {
        this.v(`osc${n}_warp${k}`, name).v(`osc${n}_warp${k}_amount`, 0);
        return [`osc${n}_warp${k}_amount`, amount];
      }
    }
    return [`osc${n}_warp1_amount`, amount];
  }

  /** ⛔ The table's position where it has frames to move through; else a warp to move. */
  timbreRoutes(amount = 0.45, warp = 'Bend Both') {
    const routes = [];
    for (const n of [1, 2]) {
      if (this.live(`osc${n}_position`)) routes.push([`osc${n}_position`, amount]);
    }
    return routes.length > 0 ? routes : [this.warpRoute(1, amount, warp)];
  }

  /** ⛔ Width: the unison's detune and blend where there are copies to spread; else a chorus. */
  widthRoutes(chorusAt, amount = 0.3) {
    const routes = [];
    for (const n of [1, 2, 3]) {
      if (this.live(`osc${n}_detune`))
        routes.push([`osc${n}_detune`, amount], [`osc${n}_width`, 0.2]);
    }
    if (routes.length > 0) return routes;
    const at = chorusAt ?? this.addChorus();
    return [{ fx: at, control: 'mix', amount: 0.5 }];
  }

  /** ⛔ The routes of `routes` that move something this patch plays, or `fallback()`'s. */
  liveOr(routes, fallback) {
    const live = (routes ?? []).filter((r) => {
      if (Array.isArray(r)) return this.live(r[0]);
      if (r && r.aux) return this.live(r.aux[1]);
      return true;
    });
    return live.length > 0 ? live : fallback();
  }

  /** A chorus on the master at no mix, for a Width macro to bring in. */
  addChorus() {
    return this.fx(0, 'chorus', { mix: 0 });
  }

  /** ⛔ The sub's level, the sub switched on (silent) where it was off. */
  subRoutes(amount = 0.55, { octave = -1, shape = 'Sine' } = {}) {
    if (!this.live('sub_level')) this.sub({ shape, octave, level: 0, route: 'Direct' });
    return [['sub_level', amount]];
  }

  /** ⛔ Decay where the amp has one to move (sustain under full); else its release. */
  decayRoutes(amount = 0.3) {
    return this.live('env1_decay') ? [['env1_decay', amount]] : [['env1_release', amount]];
  }

  /** ⛔ Every macro route that moves nothing audible, as `macroN → control`. */
  deadMacroRoutes() {
    const dead = [];
    for (const slot of this.slots) {
      const macro =
        slot.source >= 24 && slot.source <= 31
          ? slot.source - 23
          : slot.aux >= 24 && slot.aux <= 31
            ? slot.aux - 23
            : 0;
      if (!macro) continue;
      const id = CONTROLS.params[slot.destination].id;
      if (!this.live(id)) dead.push(`macro${macro} → ${id}`);
    }
    for (let n = 1; n <= 8; n++) {
      const moves =
        this.slots.some(
          (s) =>
            (s.source === 23 + n || s.aux === 23 + n) &&
            this.live(CONTROLS.params[s.destination].id),
        ) ||
        this.racks.some((chain) =>
          chain.some((m) => (m.routes ?? []).some((r) => r.source === n - 1)),
        );
      if (!moves) dead.push(`macro${n} moves nothing`);
    }
    return dead;
  }

  /** Whatever was set, or the default. */
  get(id) {
    const param = BY_ID.get(id);
    if (!param) throw new Error(`no control ${id}`);
    return this.values.has(id) ? this.values.get(id) : param.default;
  }

  /** Several at once, `{ id: value }`. */
  setAll(map) {
    for (const [id, value] of Object.entries(map)) this.v(id, value);
    return this;
  }

  /**
   * Oscillator `n` (1–3). Keys are its fields without the `oscN_` prefix (`table`, `position`,
   * `unison`, `warp1`, `warp1_amount` …); `on` defaults to true.
   */
  osc(n, fields) {
    this.v(`osc${n}_on`, fields.on ?? true);
    for (const [key, value] of Object.entries(fields)) {
      if (key !== 'on') this.v(`osc${n}_${key}`, value);
    }
    return this;
  }

  /** The sub: `sub_<field>`. */
  sub(fields) {
    this.v('sub_on', fields.on ?? true);
    for (const [key, value] of Object.entries(fields))
      if (key !== 'on') this.v(`sub_${key}`, value);
    return this;
  }

  /** The noise: `noise_<field>`. */
  noise(fields) {
    this.v('noise_on', fields.on ?? true);
    for (const [key, value] of Object.entries(fields))
      if (key !== 'on') this.v(`noise_${key}`, value);
    return this;
  }

  /** Filter `n` (1–2): `filterN_<field>`; `on` defaults to true. */
  filter(n, fields) {
    this.v(`filter${n}_on`, fields.on ?? true);
    for (const [key, value] of Object.entries(fields))
      if (key !== 'on') this.v(`filter${n}_${key}`, value);
    return this;
  }

  /** Envelope `n` (1–4): `envN_<field>`. */
  env(n, fields) {
    for (const [key, value] of Object.entries(fields)) this.v(`env${n}_${key}`, value);
    return this;
  }

  /** LFO `n` (1–10): `lfoN_<field>`. */
  lfo(n, fields) {
    for (const [key, value] of Object.entries(fields)) this.v(`lfo${n}_${key}`, value);
    return this;
  }

  /**
   * ⛔ A matrix slot: `from` (a source name) moves control `to` by `amount` of its sweep.
   */
  mod(from, to, amount, options = {}) {
    const param = BY_ID.get(to);
    if (!param) throw new Error(`no control ${to}`);
    if (!param.mod) throw new Error(`${to} is not a modulation destination`);
    if (amount === 0) return this;
    this.slots.push({ source: source(from), destination: param.i, amount, ...options });
    if (this.slots.length > 64) throw new Error('more than 64 matrix slots');
    return this;
  }

  /**
   * ⛔ **Macro `n` (1–8)**: its label, its knob's value (0–100), and what it moves — matrix
   * routes `[control, amount]` and rack routes `{ fx: [chain, at], control, amount }`.
   */
  macro(n, label, routes, value = 0) {
    if (this.macroList.some((m) => m.param === `macro${n}`)) throw new Error(`macro ${n} twice`);
    this.v(`macro${n}`, value);
    let any = false;
    for (const route of routes) {
      if (route && route.aux) {
        // ⛔ The macro scales another source's slot (an LFO's depth, an envelope's amount).
        const [from, to, amount, options = {}] = route.aux;
        this.mod(from, to, amount, { ...options, aux: source(`macro${n}`) });
        any = true;
      } else if (Array.isArray(route)) {
        if (route[1] !== 0) {
          this.mod(`macro${n}`, route[0], route[1], route[2] ?? {});
          any = true;
        }
      } else {
        const [chain, at] = route.fx;
        const module = this.racks[chain][at];
        if (!module) throw new Error(`no module ${chain}/${at}`);
        const unit = HOSTED.get(module.kind);
        const param = unit.byId.get(route.control);
        if (!param) throw new Error(`${module.kind} has no control ${route.control}`);
        module.routes = module.routes ?? [];
        module.routes.push({
          control: unit.params.indexOf(param),
          source: n - 1,
          amount: route.amount,
        });
        any = true;
      }
    }
    if (!any) throw new Error(`macro ${n} (${label}) moves nothing`);
    this.macroList.push({ label, param: `macro${n}` });
    return this;
  }

  /**
   * ⛔ A module into a rack: `chain` 0 (master), 1 (bus 1) or 2 (bus 2); `kind` a hosted
   * roster type id or a rack unit; `controls` by id, every other at its default. Returns where
   * it sits, for a macro's route.
   */
  fx(chain, kind, controls = {}) {
    const unit = HOSTED.get(kind);
    if (!unit) throw new Error(`a rack cannot host ${kind}`);
    const values = unit.params.map((p) => p.default);
    for (const [id, value] of Object.entries(controls)) {
      const param = unit.byId.get(id);
      if (!param)
        throw new Error(`${kind} has no control ${id} (${[...unit.byId.keys()].join(', ')})`);
      values[unit.params.indexOf(param)] = checked(param, value);
    }
    this.racks[chain].push({ kind, controls: values, routes: [] });
    return [chain, this.racks[chain].length - 1];
  }

  /** ⛔ Oscillator `n` plays a library instrument (`factory.<slug>`) as a multisample. */
  multisample(n, instrument, layout = {}) {
    const row = CONTROLS.library.find((r) => r.id === instrument);
    if (!row) throw new Error(`the library has no instrument ${instrument}`);
    this.v(`osc${n}_on`, true).v(`osc${n}_kind`, 'Multisample');
    this.oscSamples[n - 1] = {
      instrument,
      layout: { step: 6, low: 24, high: 102, layers: 2, takes: 1, hold: 2.0, ...layout },
    };
    return this;
  }

  /** The output level, dB. */
  level(db) {
    return this.v('level', Math.max(-48, Math.min(12, Math.round(db * 10) / 10)));
  }

  /** ⛔ The patch's own data, base64, or empty. */
  state() {
    // ⚠ A module keeps only its controls up to the last that differs from its default or that
    // a route moves: a short list is completed with the defaults (`state::rack`).
    const racks = this.racks.map((chain) =>
      chain.map((module) => {
        const params = HOSTED.get(module.kind).params;
        let keep = 0;
        module.controls.forEach((value, at) => {
          if (value !== params[at].default) keep = at + 1;
        });
        for (const r of module.routes ?? []) keep = Math.max(keep, r.control + 1);
        return { ...module, controls: module.controls.slice(0, keep) };
      }),
    );
    const bytes = encode.patch({
      matrix: encode.matrix(this.slots),
      samples: encode.samples(this.oscSamples),
      rack: encode.rack(racks),
    });
    return bytes.length === 0 ? '' : encode.base64(bytes);
  }

  /** Whatever differs from the defaults, by id, in the table's order. */
  changed() {
    return CONTROLS.params
      .filter((p) => this.values.has(p.id) && this.values.get(p.id) !== p.default)
      .map((p) => [p.id, this.values.get(p.id)]);
  }

  /** Whether the patch plays a library instrument. */
  usesLibrary() {
    return this.oscSamples.some((o) => o && o.instrument);
  }
}
