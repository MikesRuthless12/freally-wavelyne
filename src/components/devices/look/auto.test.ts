/**
 * ⛔⛔ **A LOOK FOR EVERY STOCK DEVICE** — TASK-679C and TASK-992 (the owner, 2026-11-16: *"now can
 * you have the rest of my stock plugins look that good? and can you create the face and UI cards
 * of all of them"*).
 *
 * Every stock device on the engine's roster (`roster.json`, written by `wavelyne_app::lookview`
 * from the registry) is given its look — the one written for it, else the one worked out from
 * its own controls (`auto.ts`) — and each is held to the look's rules: every control the device
 * has is placed exactly once; the head says what it is; the main row is its headline knobs, the
 * card's among them; a run of alike units names controls the device really has; and every title
 * is a word the eighteen catalogues hold.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import type { Face } from '../../../bindings/Face';
import type { PanelParam } from '../../../bindings/PanelParam';
import en from '../../../i18n/locales/en.json';
import { isSwitch } from '../faceControl';
import { OWN_CONTROLS } from '../ownControls';

import { SECTION_ROOM, autoLook } from './auto';
import { familyOf } from './families';
import { LOOKS, placedIds, sectionIds, unitIds, type Look } from './layouts';
import { wearsTheLook } from './wears';

/** One device of the engine's roster. */
interface RosterDevice {
  readonly name: string;
  readonly domain: string;
  readonly face: Face;
  readonly params: readonly PanelParam[];
}

const ROSTER = JSON.parse(readFileSync(join(__dirname, 'roster.json'), 'utf8')) as {
  readonly order: readonly string[];
  readonly devices: Readonly<Record<string, RosterDevice>>;
};

function deviceOf(type: string): RosterDevice {
  const device = ROSTER.devices[type];
  if (device === undefined) throw new Error(`${type} is not on the roster`);
  return device;
}

/** `type`'s look as the rack draws it: the one written for it, else the one worked out. */
function lookOf(type: string): Look {
  const device = deviceOf(type);
  return (
    LOOKS[type] ??
    autoLook(type, familyOf(type, device.domain) ?? 'utility', device.params, device.face.headline)
  );
}

/** The look worked out from `type`'s controls, whatever is written for it. */
function worked(type: string): Look {
  const device = deviceOf(type);
  return autoLook(
    type,
    familyOf(type, device.domain) ?? 'utility',
    device.params,
    device.face.headline,
  );
}

/** The devices the look draws: every one with no face of its own. */
const WEARERS = ROSTER.order.filter((type) => wearsTheLook(type));

const words = en.look as unknown as {
  readonly sections: Readonly<Record<string, string>>;
  readonly clusters: Readonly<Record<string, string>>;
  readonly pages: Readonly<Record<string, string>>;
};

describe('⛔ which devices the look draws', () => {
  it('every stock device with no face of its own, and the two the look took over', () => {
    expect(wearsTheLook('reverb')).toBe(true);
    expect(wearsTheLook('delay')).toBe(true);
    // ⚠ A device whose own face draws every control keeps it until that face is moved in.
    expect(wearsTheLook('eq')).toBe(false);
    expect(wearsTheLook('wavetable')).toBe(false);
    expect(wearsTheLook('utility')).toBe(true);
    expect(wearsTheLook('arpeggiator')).toBe(true);
    // ⛔ Every device on the roster is drawn by one or the other: none is left the plain grid.
    for (const type of ROSTER.order) {
      expect(wearsTheLook(type) || OWN_CONTROLS.has(type), type).toBe(true);
    }
    expect(WEARERS.length).toBeGreaterThan(55);
  });
});

describe.each(WEARERS)('⛔ %s’s look', (type) => {
  const device = deviceOf(type);
  const look = lookOf(type);
  const ids = device.params.map((param) => param.id);
  const byId = new Map(device.params.map((param) => [param.id, param]));

  it('places every control the device has exactly once', () => {
    const placed = placedIds(look);
    expect([...placed].sort()).toEqual([...ids].sort());
    expect(new Set(placed).size).toBe(placed.length);
  });

  it('says what the device is at its head, and carries its headline knobs on its main row', () => {
    expect(look.type).toBe(type);
    expect(look.family).toBe(familyOf(type, device.domain) ?? 'utility');
    expect(look.head.length).toBeLessThanOrEqual(2);
    for (const id of look.head) {
      const param = byId.get(id);
      // ⛔ A head control is a choice: what the device IS is chosen, never dialled.
      expect(param?.choices.length ?? 0, id).toBeGreaterThan(0);
    }
    for (const id of look.switches) {
      const param = byId.get(id);
      expect(param !== undefined && isSwitch(param), id).toBe(true);
    }
    expect(look.main.length).toBeLessThanOrEqual(6);
    for (const cell of look.main) {
      // ⛔ A main cell is a knob (its tempo choice may ride under it).
      expect(byId.get(cell.id)?.choices.length, cell.id).toBe(0);
    }
  });

  it('names real controls in every unit of a run, and titles everything with a word it has', () => {
    for (const section of look.sections) {
      expect(words.sections[section.key], `look.sections.${section.key}`).toBeTypeOf('string');
      for (const cluster of section.clusters ?? []) {
        expect(words.clusters[cluster.key], `look.clusters.${cluster.key}`).toBeTypeOf('string');
        expect(cluster.ids.length).toBeGreaterThan(0);
      }
      const kinds = (section.pages ?? []).map((pages) => pages.key);
      // ⛔ The picker tells a section's runs apart by their word: no two share one.
      expect(new Set(kinds).size).toBe(kinds.length);
      for (const pages of section.pages ?? []) {
        expect(words.pages[pages.key], `look.pages.${pages.key}`).toBeTypeOf('string');
        expect(pages.count).toBeGreaterThanOrEqual(2);
        for (let unit = 1; unit <= pages.count; unit += 1) {
          for (const id of unitIds(pages, unit)) expect(byId.has(id), id).toBe(true);
        }
      }
      expect(sectionIds(section).length).toBeGreaterThan(0);
    }
  });
});

describe('⛔ the look worked out from a device’s own controls', () => {
  /** The first `headline` knobs of a device's list, four at most: what its card carries. */
  function cardKnobs(type: string): readonly string[] {
    const device = deviceOf(type);
    return device.params
      .filter((param) => param.choices.length === 0)
      .slice(0, Math.min(4, device.face.headline))
      .map((param) => param.id);
  }

  it('⛔ works for EVERY device on the roster: each control once, whatever the device', () => {
    for (const type of ROSTER.order) {
      const look = worked(type);
      const ids = deviceOf(type).params.map((param) => param.id);
      const placed = placedIds(look);
      expect([...placed].sort(), type).toEqual([...ids].sort());
      expect(new Set(placed).size, type).toBe(placed.length);
    }
  });

  it('⛔ a card is its face in small: its knobs are on the main row, or one of a number', () => {
    for (const type of WEARERS) {
      if (LOOKS[type] !== undefined) continue;
      const look = worked(type);
      const main = new Set(look.main.map((cell) => cell.id));
      const inRuns = new Set(
        look.sections.flatMap((section) =>
          (section.pages ?? []).flatMap((pages) =>
            Array.from({ length: pages.count }, (_, at) => unitIds(pages, at + 1)).flat(),
          ),
        ),
      );
      for (const id of cardKnobs(type)) {
        // ⚠ One of a numbered set (a pad's level, a band's gain) is its unit's on the face.
        const numbered = /[a-z]\d+(?:_[a-z0-9]+)*$/.test(id);
        expect(main.has(id) || inRuns.has(id) || numbered, `${type}: ${id}`).toBe(true);
      }
    }
  });

  it('the head is the choices a list opens with, else the ones named for what it is', () => {
    // ⚠ A model first in the list: an amp, a drum, a cymbal.
    expect(worked('guitar_amp').head).toEqual(['model']);
    expect(worked('drums').head).toEqual(['model']);
    expect(worked('fm_percussion').head).toEqual(['algorithm']);
    // ⚠ Two at most: an arpeggiator's rate and mode; its octaves are detail.
    expect(worked('arpeggiator').head).toEqual(['rate', 'mode']);
    // ⚠ Knobs first: the choices named for what the device is, wherever they stand.
    expect(worked('tape_echo').head).toEqual(['style', 'mode']);
    expect(worked('drive').head).toEqual(['circuit']);
    expect(worked('channel_strip').head).toEqual(['eq_family']);
    // ⚠ None of either: no head, and nothing invented for one.
    expect(worked('section_compressor').head).toEqual([]);
  });

  it('the main row is the headline knobs: three to six, in the device’s order', () => {
    expect(worked('section_compressor').main.map((cell) => cell.id)).toEqual([
      'threshold',
      'ratio',
      'attack',
    ]);
    // ⚠ Six where the device says so.
    expect(worked('sub').main).toHaveLength(6);
    // ⚠ A device with one control has a main row of one, and no detail at all.
    const wash = worked('granular_wash');
    expect(wash.main.map((cell) => cell.id)).toEqual(['amount']);
    expect(wash.sections).toEqual([]);
    // ⚠ A unit's knob is its unit's, never the main row's: a drum machine's pads' levels.
    expect(worked('drum_machine').main.map((cell) => cell.id)).toEqual([
      'root',
      'choke_fade',
      'level',
    ]);
  });

  it('⛔ a run of alike units is shown a unit at a time, under its word', () => {
    const pagesOf = (type: string) =>
      worked(type).sections.flatMap((section) => section.pages ?? []);
    const rack = pagesOf('instrument_rack');
    expect(rack).toHaveLength(1);
    expect(rack[0]).toMatchObject({ key: 'chain', count: 8 });
    expect(unitIds(rack[0] as (typeof rack)[number], 3)).toEqual([
      'chain3_engine',
      'chain3_key_low',
      'chain3_key_high',
      'chain3_gain',
    ]);
    // ⚠ A cabinet's first microphone is `mic_…`; its others run from 2.
    const mics = pagesOf('cabinet')[0];
    expect(mics).toMatchObject({ key: 'mic', first: 2 });
    expect(unitIds(mics as NonNullable<typeof mics>, 1)[0]).toMatch(/^mic2/);
    // ⚠ The saturator's bands and its matrix: seven kinds, each its own word.
    expect(pagesOf('saturator').map((pages) => pages.key)).toEqual([
      'band',
      'lfo',
      'envelope',
      'follower',
      'midi',
      'macro',
      'slot',
    ]);
    // ⛔ One control a unit is a row, never a run: sixteen pad levels are sixteen knobs in a
    // row, not sixteen presses of a picker.
    expect(pagesOf('drum_machine')).toEqual([]);
    expect(pagesOf('range_avoid')).toEqual([]);
    // ⚠ A number that is no unit's: a graphic EQ's band is named for its frequency.
    const strip = worked('channel_strip');
    const inRuns = strip.sections.flatMap((section) =>
      (section.pages ?? []).flatMap((pages) => pages.patterns),
    );
    expect(inRuns.some((pattern) => pattern.startsWith('graphic'))).toBe(false);
  });

  it('the rest is the device’s own order, a second tab past what one holds', () => {
    const small = worked('wavefolder');
    expect(small.sections.map((section) => section.key)).toEqual(['controls']);
    const big = worked('guitar_amp');
    expect(big.sections.map((section) => section.key)).toEqual(['controls', 'more']);
    expect(sectionIds(big.sections[0] as (typeof big.sections)[number])).toHaveLength(SECTION_ROOM);
    // ⛔ In the device's order: nothing sorted, nothing regrouped behind the producer's back.
    const order = deviceOf('wavefolder').params.map((param) => param.id);
    const rest = sectionIds(small.sections[0] as (typeof small.sections)[number]);
    expect(rest).toEqual(order.filter((id) => rest.includes(id)));
  });
});
