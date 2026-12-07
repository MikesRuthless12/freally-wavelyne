/**
 * ⛔⛔ **A LOOK FOR EVERY STOCK DEVICE: THE LAYOUT WORKED OUT FROM THE DEVICE ITSELF** —
 * TASK-679C and TASK-992 (the owner, 2026-11-16, on the approved samples: *"now can you have the
 * rest of my stock plugins look that good? and can you create the face and UI cards of all of
 * them"*; *"make all my plugins look that good for the ui card and the main ui"*).
 *
 * ▶ Two devices had a look and sixty drew the plain grid: every control one size, in list order,
 * under nothing. A layout written by hand for each (`layouts.ts`) is the best a face can be, and
 * it is written family by family; until a device has one — and for every device that never
 * needs one — its look is worked out here from what the device itself declares, by the same
 * reading order every look face has:
 *
 * 1. **the head** — what the device IS: the choices its list opens with (a model, an engine, an
 *    algorithm), else the ones named for it (`mode`, `type`, `style`…); two at most. Its
 *    switches of state (`freeze`, `latch`, `bypass`…) at the head's end;
 * 2. **the main row** — its headline knobs: the first of its list (every device's list is
 *    written headline first, and says how many: `Face.headline`), three to six of them. ⚠ The
 *    card carries the first four of the same list (`plugins::card_knobs`), so a card is its face
 *    in small;
 * 3. **the detail** — every other control: a run of alike units (`band1_…`, `band2_…`) one unit
 *    at a time; the rest in the order the device lists them.
 *
 * ⛔ Every control the device has is placed exactly once, whatever the device (`auto.test.ts`
 * holds it for every stock device on the engine's roster). ⚠ No React, and no words: titles are
 * the `look` namespace's, from a small vocabulary — a run of units whose kind has no word is a
 * *Unit*.
 */

import type { PanelParam } from '../../../bindings/PanelParam';
import { isSwitch } from '../faceControl';

import type { Family } from './families';
import type { Look, MainCell, Pages, Section } from './layouts';

/** ⛔ Choices that say what a device IS, wherever its list puts them. */
const HEAD_WORDS: ReadonlySet<string> = new Set([
  'mode',
  'type',
  'style',
  'model',
  'character',
  'era',
  'kind',
  'algorithm',
  'engine',
  'circuit',
  'family',
  'object',
  'voicing',
  'eq_family',
]);

/** ⛔ Switches of the device's state, at the head's end. */
const HEAD_SWITCHES: ReadonlySet<string> = new Set(['freeze', 'latch', 'bypass', 'power', 'learn']);

/** How many choices a head carries, and how many switches. */
const MOST_HEAD = 2;
const MOST_SWITCHES = 2;

/** ⛔ The main row: three to six knobs (MASTER § 3: four to six, three where a device has few). */
const MAIN_FROM = 3;
const MAIN_TO = 6;

/** How many controls the first section holds before the rest go behind a second tab. */
export const SECTION_ROOM = 24;

/** ⛔ A run of units' word, by the name its controls share: `look.pages.<key>`. */
const PAGE_WORDS: Readonly<Record<string, string>> = {
  band: 'band',
  lfo: 'lfo',
  env: 'envelope',
  follower: 'follower',
  midi: 'midi',
  filter: 'filter',
  macro: 'macro',
  mod: 'slot',
  voice: 'voice',
  mic: 'mic',
  chain: 'chain',
  sub: 'sub',
  dyn: 'dynamics',
};

/** The word for a run of units whose kind has none. */
const UNIT = 'unit';

/** A control's id read as one of a run: `band3_gain` is band, 3, `_gain`. */
interface Numbered {
  readonly id: string;
  readonly prefix: string;
  readonly number: number;
  readonly suffix: string;
}

/**
 * ⚠ A letter before the number: `graphic_31` (a frequency, not a unit) is no member of a run,
 * and neither is `graphic_1k`.
 */
function numbered(id: string): Numbered | null {
  const match = /^([a-z][a-z_]*[a-z]|[a-z])(\d+)((?:_[a-z0-9]+)*)$/.exec(id);
  if (match === null) return null;
  const [, prefix, digits, suffix] = match;
  if (prefix === undefined || digits === undefined) return null;
  return { id, prefix, number: Number(digits), suffix: suffix ?? '' };
}

/** A run of alike units found in a device's list, and the ids it takes. */
interface Run {
  readonly pages: Pages;
  readonly ids: readonly string[];
}

/** What a device's numbered controls are: its runs, and every control that is one of a number. */
interface Numbering {
  readonly runs: readonly Run[];
  /**
   * ⛔ Every control that is one of a numbered set, run or row (`level1` … `level16`): none is
   * a main-row knob. A pad's level is a pad's, not the device's headline.
   */
  readonly members: ReadonlySet<string>;
}

/**
 * ⛔ **The runs of alike units in `ids`** — controls that share a name and differ by a number,
 * the numbers consecutive, each unit holding the same two or more controls. ⚠ A control only
 * some units have is no part of the run (it stays where the list puts it), and a run of ONE
 * control a unit (`level1` … `level16`) is no run: a row of sixteen knobs reads as one, behind a
 * picker it would be sixteen presses.
 */
function numbering(ids: readonly string[]): Numbering {
  const byPrefix = new Map<string, Numbered[]>();
  for (const id of ids) {
    const read = numbered(id);
    if (read === null) continue;
    const held = byPrefix.get(read.prefix);
    if (held === undefined) byPrefix.set(read.prefix, [read]);
    else held.push(read);
  }
  const runs: Run[] = [];
  const members = new Set<string>();
  // ⚠ One run a word: the picker tells kinds apart by their word, so a second run whose kind
  // has no word of its own is left where the device lists it rather than share *Unit*.
  const words = new Set<string>();
  for (const [prefix, group] of byPrefix) {
    const numbers = [...new Set(group.map((member) => member.number))].sort((a, b) => a - b);
    const first = numbers[0];
    const last = numbers[numbers.length - 1];
    if (first === undefined || last === undefined || numbers.length < 2) continue;
    if (last - first + 1 !== numbers.length) continue;
    for (const member of group) members.add(member.id);
    const suffixesOf = (number: number) =>
      group.filter((member) => member.number === number).map((member) => member.suffix);
    // ⚠ In the first unit's order: the order the device lists a unit's controls in.
    const common = suffixesOf(first).filter((suffix) =>
      numbers.every((number) => suffixesOf(number).includes(suffix)),
    );
    if (common.length < 2) continue;
    const word = PAGE_WORDS[prefix] ?? UNIT;
    if (words.has(word)) continue;
    words.add(word);
    runs.push({
      pages: {
        key: word,
        count: numbers.length,
        patterns: common.map((suffix) => `${prefix}#${suffix}`),
        ...(first === 1 ? {} : { first }),
      },
      ids: group.filter((member) => common.includes(member.suffix)).map((member) => member.id),
    });
  }
  return { runs, members };
}

/** Whether a control is a choice that is no switch: a dropdown or a segmented switch. */
function isChoice(param: PanelParam): boolean {
  return param.choices.length > 0 && !isSwitch(param);
}

/**
 * ⛔⛔ **`type`'s look, worked out from its own controls** — `params` in the panel's order
 * (headline first), `headline` how many of them the device calls its headline (`Face.headline`).
 */
export function autoLook(
  type: string,
  family: Family,
  all: readonly PanelParam[],
  headline: number,
): Look {
  // ⛔ A retired control is placed nowhere (no live patent, 2026-12-05).
  const params = all.filter((param) => param.retired !== true);
  const ids = params.map((param) => param.id);
  const taken = new Set<string>();
  const take = (id: string): string => {
    taken.add(id);
    return id;
  };

  // ── Runs of alike units: theirs first, so no unit's control is drawn as the device's own. ──
  const { runs, members } = numbering(ids);
  for (const run of runs) for (const id of run.ids) taken.add(id);

  // ── The head: what the device is. ──
  const firstKnob = params.findIndex((param) => param.choices.length === 0);
  const opening = params
    .slice(0, firstKnob === -1 ? params.length : firstKnob)
    .filter((param) => isChoice(param) && !taken.has(param.id));
  const named = params.filter(
    (param) => isChoice(param) && HEAD_WORDS.has(param.id) && !taken.has(param.id),
  );
  const head = (opening.length > 0 ? opening : named)
    .slice(0, MOST_HEAD)
    .map((param) => take(param.id));

  // ── Its switches of state. ──
  const switches = params
    .filter((param) => isSwitch(param) && HEAD_SWITCHES.has(param.id) && !taken.has(param.id))
    .slice(0, MOST_SWITCHES)
    .map((param) => take(param.id));

  // ── The main row: its headline knobs. ──
  const most = Math.min(MAIN_TO, Math.max(MAIN_FROM, Math.round(headline)));
  const main: MainCell[] = params
    .filter((param) => param.choices.length === 0 && !taken.has(param.id) && !members.has(param.id))
    .slice(0, most)
    .map((param) => ({ id: take(param.id) }));

  // ── The detail: every other control in the device's order, then its runs. ──
  const rest = ids.filter((id) => !taken.has(id));
  const sections: Section[] = [];
  if (rest.length > 0) {
    sections.push({
      key: 'controls',
      clusters: [{ key: 'controls', ids: rest.slice(0, SECTION_ROOM) }],
    });
  }
  if (rest.length > SECTION_ROOM) {
    sections.push({ key: 'more', clusters: [{ key: 'controls', ids: rest.slice(SECTION_ROOM) }] });
  }
  if (runs.length > 0) sections.push({ key: 'units', pages: runs.map((run) => run.pages) });

  return { type, family, head, switches, main, sections };
}
