/**
 * The effects the recipes reach for — Wavelyne's own devices hosted in the synth's racks
 * (never a second set) — and the macro routes that move them.
 *
 * ⚠ Every control is named by the hosted device's own id and checked against its spec
 * (`controls.json`'s `hosted`), so a device upgraded on the roster is caught here.
 */

import { CONTROLS } from '../patch.mjs';

const HOSTED = new Map([...CONTROLS.hosted, ...CONTROLS.rackUnits].map((d) => [d.type, d]));

/** Whether the rack can host `kind`. */
export const hosts = (kind) => HOSTED.has(kind);

/** The first of `ids` that `kind` has, or throw. */
function control(kind, ...ids) {
  const d = HOSTED.get(kind);
  for (const id of ids) if (d.params.some((p) => p.id === id)) return id;
  throw new Error(
    `${kind} has none of ${ids.join(', ')} (${d.params.map((p) => p.id).join(', ')})`,
  );
}

/** A hosted module's controls by the first id each list names. */
function controls(kind, wanted) {
  const out = {};
  for (const [ids, value] of wanted) {
    if (value === undefined) continue;
    out[control(kind, ...[ids].flat())] = value;
  }
  return out;
}

/** A route moving `kind`'s control (the first of `ids` it has) at `pos` by `amount`. */
export function route(p, pos, ids, amount) {
  const module = p.racks[pos[0]][pos[1]];
  return { fx: pos, control: control(module.kind, ...[ids].flat()), amount };
}

/** A reverb on the master: `mix` %, `size` and `decay` in the device's own units. */
export function reverb(p, { mix = 18, decay, size, predelay, damp, kind = 'reverb' } = {}) {
  return p.fx(
    0,
    kind,
    controls(kind, [
      [['mix', 'wet', 'dry_wet'], mix],
      [['decay', 'time', 'decay_time'], decay],
      [['size', 'room_size'], size],
      [['predelay', 'pre_delay'], predelay],
      [['damping', 'damp', 'high_cut'], damp],
    ]),
  );
}

/** A delay on the master. */
export function delay(p, { mix = 15, feedback, time, sync } = {}) {
  return p.fx(
    0,
    'delay',
    controls('delay', [
      [['mix', 'wet', 'dry_wet'], mix],
      [['feedback'], feedback],
      [['time', 'time_ms', 'delay_time'], time],
      [['sync', 'note', 'division'], sync],
    ]),
  );
}

/** A chorus on the master. */
export function chorus(p, { mix = 35, depth, rate } = {}) {
  return p.fx(
    0,
    'chorus',
    controls('chorus', [
      [['mix', 'wet', 'dry_wet'], mix],
      [['depth'], depth],
      [['rate', 'speed'], rate],
    ]),
  );
}

/** A drive on the master. */
export function drive(p, { amount = 10, mix, kind = 'drive', tone } = {}) {
  return p.fx(
    0,
    kind,
    controls(kind, [
      [['drive', 'amount', 'gain'], amount],
      [['mix', 'wet', 'dry_wet'], mix],
      [['tone', 'colour', 'color'], tone],
    ]),
  );
}

/** A phaser or flanger on the master. */
export function sweep(p, kind, { mix, rate, depth, feedback } = {}) {
  return p.fx(
    0,
    kind,
    controls(kind, [
      [['mix', 'wet', 'dry_wet'], mix],
      [['rate', 'speed'], rate],
      [['depth'], depth],
      [['feedback', 'resonance'], feedback],
    ]),
  );
}
