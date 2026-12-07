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
import { LOOKS, lookFor, placedIds, sectionIds, unitIds, type Look } from './layouts';
import { wearsTheLook } from './wears';

/** One device of the engine's roster. */
interface RosterDevice {
  readonly name: string;
  readonly domain: string;
  readonly face: Face;
  /** The controls its rack card carries (`plugins::card`), in the card's order. */
  readonly card: readonly string[];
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
    lookFor(
      type,
      device.params.filter((param) => param.retired !== true).map((param) => param.id),
    ) ??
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
  const ids = device.params.filter((param) => param.retired !== true).map((param) => param.id);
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
  it('⛔ works for EVERY device on the roster: each control once, whatever the device', () => {
    for (const type of ROSTER.order) {
      const look = worked(type);
      const ids = deviceOf(type)
        .params.filter((param) => param.retired !== true)
        .map((param) => param.id);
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
      for (const id of deviceOf(type).card) {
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

describe('⛔ the looks written by hand for the large devices', () => {
  // ▶ TASK-991: the look worked out from a device's list puts a large device's controls behind
  // two tabs in list order. A written look groups them the way a producer thinks of the device.

  const WRITTEN = Object.keys(LOOKS);

  it('there is one for each large device that wears the look', () => {
    for (const type of [
      'guitar_amp',
      'channel_strip',
      'cabinet',
      'tape_echo',
      'doubler',
      'saturator',
      'modelled_synth',
      'program_eq',
      'siren',
      'sub',
      'storm',
      'drum_machine',
      'groove',
    ]) {
      expect(LOOKS[type]?.type, type).toBe(type);
    }
    // ⛔ And each is a device on the engine's roster that the look draws.
    for (const type of WRITTEN) {
      expect(ROSTER.devices[type], type).toBeDefined();
      expect(wearsTheLook(type), type).toBe(true);
    }
  });

  it('⛔ a card is its face in small: every knob a written look’s card carries is on its main row', () => {
    for (const type of WRITTEN) {
      const look = LOOKS[type] as Look;
      const main = new Set(
        look.main.flatMap((cell) => (cell.sync === undefined ? [cell.id] : [cell.id, cell.sync])),
      );
      const card = deviceOf(type).card;
      expect(card.length, type).toBeGreaterThan(0);
      for (const id of card) expect(main.has(id), `${type}: ${id}`).toBe(true);
      // ⚠ And in the main row's order: the card reads as the face does.
      const order = [...main].filter((id) => card.includes(id));
      expect(card, type).toEqual(order);
    }
  });

  it('no section holds more than a screen of controls outside its runs, and none is empty', () => {
    for (const type of WRITTEN) {
      const look = LOOKS[type] as Look;
      for (const section of look.sections) {
        const loose = (section.clusters ?? []).flatMap((cluster) => cluster.ids);
        expect(loose.length, `${type} › ${section.key}`).toBeLessThanOrEqual(26);
        expect(sectionIds(section).length, `${type} › ${section.key}`).toBeGreaterThan(0);
        // ⛔ A cluster's title is said once a section: two clusters of one name are one.
        const keys = (section.clusters ?? []).map((cluster) => cluster.key);
        expect(new Set(keys).size, `${type} › ${section.key}`).toBe(keys.length);
      }
      const sections = look.sections.map((section) => section.key);
      expect(new Set(sections).size, type).toBe(sections.length);
    }
  });

  it('a guitar amp is read as the signal runs it: its amp, its pedals, its drives, its effects, its cabinet', () => {
    const amp = LOOKS.guitar_amp as Look;
    expect(amp.head).toEqual(['model', 'input_channel']);
    expect(amp.main.map((cell) => cell.id)).toEqual([
      'gain',
      'bass',
      'mid',
      'treble',
      'presence',
      'master',
    ]);
    expect(amp.sections.map((section) => section.key)).toEqual([
      'amp',
      'pedals',
      'drive',
      'effects',
      'cabinet',
    ]);
    // ⚠ Its card is turned for its gain and its tone stack, not its input and output trims
    // (the first knobs of its list).
    expect(deviceOf('guitar_amp').card).toEqual(['gain', 'bass', 'mid', 'treble']);
  });

  it('a cabinet’s other microphones run from 2, one at a time', () => {
    const cabinet = LOOKS.cabinet as Look;
    const mics = cabinet.sections[0]?.pages?.[0];
    expect(mics).toMatchObject({ key: 'mic', count: 7, first: 2 });
    expect(unitIds(mics as NonNullable<typeof mics>, 1)[0]).toBe('mic2');
    expect(unitIds(mics as NonNullable<typeof mics>, 7)[0]).toBe('mic8');
  });

  it('⛔ a factory instrument wears the modelled synth’s look, under its own type', () => {
    // ▶ The 248 factory instruments are Wavelyne Modelled Synth with a patch installed, each
    // under a type of its own: looked up by type alone, the most played devices in the product
    // drew the worked-out look.
    const synth = deviceOf('modelled_synth');
    const ids = synth.params.map((param) => param.id);
    const piano = lookFor('keys.0', ids);
    expect(piano?.type).toBe('keys.0');
    expect(piano?.head).toEqual(['engine']);
    expect(piano?.sections.map((section) => section.key)).toEqual([
      'volume',
      'filter',
      'pitch',
      'pan',
    ]);
    // ⚠ In any order: a device IS its controls, however its list is sorted.
    expect(lookFor('factory.cello', [...ids].reverse())?.type).toBe('factory.cello');
    // ⚠ A device with one control more, or one less, is another device: no look is lent to it.
    expect(lookFor('keys.0', [...ids, 'extra'])).toBeUndefined();
    expect(lookFor('keys.0', ids.slice(1))).toBeUndefined();
    // ⚠ And a device nobody has written a look for has none: its look is worked out.
    const folder = deviceOf('wavefolder');
    expect(
      lookFor(
        'wavefolder',
        folder.params.map((param) => param.id),
      ),
    ).toBeUndefined();
  });
});
