/**
 * TASK-091B — the two axes, and the intersection that is the feature.
 *
 * ⛔⛔ **THE RULE IS STATED IN TWO LANGUAGES, SO IT IS ASSERTED IN BOTH.**
 * `tags::matching` narrows in Rust for anything asking the backend;
 * `keepTagged` narrows on the page, over tags that travelled with the rows, so
 * a keystroke is not a round trip. ⚠ Two implementations of one rule is exactly
 * the shape that drifts — so `the two narrowings agree` drives the same cases
 * through the page's and asserts the answers the Rust gates assert.
 *
 * ⚠ **The Rust half owns the DATA claims** — every instrument tagged, the axes
 * not being the same information, TRAP 11's closed vocabulary. Those are
 * assertions about the shipped roster and belong where the roster is.
 */

import { fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { Browser } from './Browser';
import type { Axes } from '../../bindings/Axes';
import type { DeviceRow } from '../../bindings/DeviceRow';
import type { Home } from '../../bindings/Home';
import type { Role } from '../../bindings/Role';
import { resetBrowserForTest, useBrowser } from '../../state/browser';
import { keepTagged, resetPreviewForTest, usePreview } from '../../state/preview';
import { kitOptions, kitPick, kitTicked } from '../../test/kit';

vi.mock('../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve(undefined)),
}));

const { callBackend } = await import('../../lib/backend');

const HOME: Home = {
  places: [{ place: 'instruments', labelKey: 'places.instruments', count: 5, needsNotes: true }],
  roots: [],
  kits: [],
};

const AXES: Axes = {
  families: ['Bass', 'Keys', 'Plucked', 'Percussion'],
  roles: [
    { role: 'melody', labelKey: 'roles.melody' },
    { role: 'counter', labelKey: 'roles.counter' },
    { role: 'bassline', labelKey: 'roles.bassline' },
    { role: 'chords', labelKey: 'roles.chords' },
    { role: 'percussion', labelKey: 'roles.percussion' },
  ],
};

/**
 * ⚠ **Chosen so the intersection can be told from a union.** `Harp` and
 * `Piano` both serve chords but sit in different families; `Guitar` shares
 * `Harp`'s family and serves melody as well. A fixture where family and role
 * lined up would pass under either rule.
 */
const DEVICES: DeviceRow[] = [
  {
    typeId: 'factory.subbass',
    name: 'Sub Bass',
    whatItIs: 'Bass',
    domain: 'instrument',
    canHear: true,
    needsSample: false,
    pitchMod: true,
    family: 'Bass',
    roles: ['bassline'],
  },
  {
    typeId: 'factory.piano',
    name: 'Piano',
    whatItIs: 'Keys',
    domain: 'instrument',
    canHear: true,
    needsSample: false,
    pitchMod: true,
    family: 'Keys',
    roles: ['chords', 'melody', 'counter'],
  },
  {
    typeId: 'factory.harp',
    name: 'Harp',
    whatItIs: 'Plucked',
    domain: 'instrument',
    canHear: true,
    needsSample: false,
    pitchMod: true,
    family: 'Plucked',
    roles: ['counter', 'melody', 'chords'],
  },
  {
    typeId: 'factory.guitar',
    name: 'Guitar',
    whatItIs: 'Plucked',
    domain: 'instrument',
    canHear: true,
    needsSample: false,
    pitchMod: true,
    family: 'Plucked',
    roles: ['melody'],
  },
  {
    typeId: 'factory.cabasa',
    name: 'Cabasa',
    whatItIs: 'Percussion',
    domain: 'instrument',
    canHear: true,
    needsSample: false,
    pitchMod: false,
    family: 'Percussion',
    roles: ['percussion'],
  },
];

/**
 * ⛔⛔ **THE BROWSER RE-FETCHES ITS PLACE ON EVERY MOUNT** — the lane effect in
 * `Browser.tsx`, whose ref starts `undefined` so a remount cannot leave a
 * producer looking at the previous lane's plugins.
 *
 * ⚠ **So seeding `useBrowser.devices` alone is a fixture that empties itself**
 * one microtask after render, because `load()` writes `devices ?? []` and this
 * file's mock answers `undefined`. ▶ Every test below drives the pills with
 * `fireEvent`, which is synchronous and never lets that fetch resolve — so they
 * pass, and they would pass with the filter deleted the moment anybody awaited
 * a click. That is exactly how `pitchmod.test.tsx` went red on 2026-09-04 while
 * this file stayed green over the same defect. Answering the command the way the
 * backend does removes the dependence on nothing having flushed.
 */
function serve(devices: readonly DeviceRow[]): void {
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(command === 'browser_place' ? [...devices] : undefined),
  );
}

function inInstruments(): void {
  serve(DEVICES);
  useBrowser.setState({
    home: HOME,
    devices: DEVICES,
    history: {
      entries: [{ kind: 'categories' }, { kind: 'place', place: 'instruments' }],
      cursor: 1,
    },
  });
  usePreview.setState({ axes: AXES });
}

beforeEach(() => {
  resetBrowserForTest();
  resetPreviewForTest();
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackend).mockResolvedValue(undefined);
});

/**
 * The instrument NAMES currently on screen.
 *
 * ⚠ **The name span, not the row's text.** A row also carries the pitch-mod
 * mark, whose `<title>` is read as text — so `row.textContent` is
 * `"HarpPitch mod"`, and every assertion below would be about the mark as much
 * as the filter.
 */
const shown = (): string[] =>
  within(screen.getByTestId('browser-devices'))
    .getAllByRole('row')
    .map((row) => row.querySelector('.wavelyne-browser-name')?.textContent?.trim() ?? '');

describe('the filter is drawn where it can do something', () => {
  it('⛔⛔ has a CALLER — it is rendered by the browser, not only by its own test', () => {
    // ▶ Instance eight of this project's signature defect is *why this module
    // exists*: `roles()` was fully authored upstream and nothing read it. A
    // `TagFilter` importable only from a test would be instance nine.
    inInstruments();
    render(<Browser />);

    expect(screen.getByTestId('tag-filter')).toBeTruthy();
    expect(screen.getByTestId('tag-filter-families')).toBeTruthy();
    expect(screen.getByTestId('tag-filter-roles')).toBeTruthy();
  });

  it('⛔ is NOT drawn on a category with no families and no parts', () => {
    // ⚠ An EQ has no family and serves no part. Two empty rows of pills above
    // the effects would be a control that can only ever do nothing.
    serve([]);
    useBrowser.setState({
      home: HOME,
      devices: [],
      history: {
        entries: [{ kind: 'categories' }, { kind: 'place', place: 'audioEffects' }],
        cursor: 1,
      },
    });
    usePreview.setState({ axes: AXES });
    render(<Browser />);

    expect(screen.queryByTestId('tag-filter')).toBeNull();
  });

  it('draws every family and every role', () => {
    // ⚠ THE LAYOUT PASS (TASK-437I): each axis is the kit's multi-select dropdown, its
    // choices in its list.
    inInstruments();
    render(<Browser />);

    expect(kitOptions('tag-filter-families')[1]).toEqual(AXES.families);
    expect(kitOptions('tag-filter-roles')[1]).toEqual(AXES.roles.map((row) => row.role));
  });

  it('⛔ a family is the taxonomy’s own word and a role is TRANSLATED', () => {
    // ⚠ A family is a name the crate owns; translating `Plucked` would make the
    // pill and the roster disagree. A part is read in the producer's language.
    inInstruments();
    render(<Browser />);

    const [families] = kitOptions('tag-filter-families');
    const [roles, values] = kitOptions('tag-filter-roles');
    expect(families).toContain('Plucked');
    expect(roles[values.indexOf('bassline')]).toBe('Bassline');
    for (const role of roles) expect(role).not.toContain('roles.');
  });
});

describe('⛔⛔ OR within an axis, AND between them', () => {
  it('no pills means every instrument, not none', () => {
    // ⚠ The alternative is a screen that starts empty and stays empty until the
    // producer has made two separate discoveries.
    inInstruments();
    render(<Browser />);

    expect(shown()).toHaveLength(DEVICES.length);
  });

  it('one family narrows to that family', () => {
    inInstruments();
    render(<Browser />);

    kitPick('tag-filter-families', 'Plucked');

    expect(shown()).toEqual(['Harp', 'Guitar']);
  });

  it('⛔ a SECOND family WIDENS — pills are an OR within an axis', () => {
    // ⚠ A producer who presses Bass, then Keys, and watches the list shrink to
    // nothing has met a filter doing the opposite of what pills say they do.
    inInstruments();
    render(<Browser />);

    kitPick('tag-filter-families', 'Bass');
    const one = shown().length;
    kitPick('tag-filter-families', 'Keys');

    expect(shown().length).toBeGreaterThan(one);
    expect(shown()).toEqual(['Sub Bass', 'Piano']);
  });

  it('⚠ All ticks every family at once, and lifting it unticks every one (TASK-437I)', () => {
    // ⚠ The kit's multi-select dropdown has *All* on top; the store toggles one family at a
    // time, so the field hands it every family whose ticking changed.
    inInstruments();
    render(<Browser />);

    kitPick('tag-filter-families', 'Bass');
    fireEvent.click(screen.getByTestId('tag-filter-families-all'));
    expect(kitTicked('tag-filter-families')).toEqual(AXES.families);
    expect(usePreview.getState().families).toHaveLength(AXES.families.length);
    expect(shown()).toHaveLength(DEVICES.length);

    fireEvent.click(screen.getByTestId('tag-filter-families-all'));
    expect(kitTicked('tag-filter-families')).toEqual([]);
    expect(usePreview.getState().families).toEqual([]);
  });

  it('⛔⛔ family AND role INTERSECT — this is the feature', () => {
    // ▶ *"A single flat tag list cannot express 'a plucked instrument that
    // works for chords', and that intersection is the entire point."*
    inInstruments();
    render(<Browser />);

    kitPick('tag-filter-families', 'Plucked');
    kitPick('tag-filter-roles', 'chords');

    // ⛔ Harp serves chords; Guitar (same family) does not; Piano serves chords
    // but is a different family. Only the intersection survives.
    expect(shown()).toEqual(['Harp']);
  });

  it('⛔ the intersection is narrower than either axis alone', () => {
    inInstruments();
    render(<Browser />);

    kitPick('tag-filter-families', 'Plucked');
    const familyOnly = shown().length;
    kitPick('tag-filter-families', 'Plucked');
    kitPick('tag-filter-roles', 'chords');
    const roleOnly = shown().length;
    kitPick('tag-filter-families', 'Plucked');
    const both = shown().length;

    expect(both).toBeLessThan(familyOnly);
    expect(both).toBeLessThan(roleOnly);
  });

  it('ticking a family that is ticked unticks it', () => {
    inInstruments();
    render(<Browser />);

    kitPick('tag-filter-families', 'Plucked');
    expect(kitTicked('tag-filter-families')).toEqual(['Plucked']);

    kitPick('tag-filter-families', 'Plucked');
    expect(kitTicked('tag-filter-families')).toEqual([]);
    expect(shown()).toHaveLength(DEVICES.length);
  });

  it('⛔ Clear lifts BOTH axes, and only exists while it can', () => {
    inInstruments();
    render(<Browser />);

    expect(screen.queryByTestId('tag-filter-clear')).toBeNull();

    kitPick('tag-filter-families', 'Plucked');
    kitPick('tag-filter-roles', 'chords');
    fireEvent.click(screen.getByTestId('tag-filter-clear'));

    expect(shown()).toHaveLength(DEVICES.length);
    expect(screen.queryByTestId('tag-filter-clear')).toBeNull();
  });

  it('an empty intersection says so by showing nothing, not by refusing', () => {
    inInstruments();
    render(<Browser />);

    kitPick('tag-filter-families', 'Bass');
    kitPick('tag-filter-roles', 'chords');

    // ⚠ A sub-bass does not serve chords. Zero rows is the honest answer.
    expect(within(screen.getByTestId('browser-devices')).queryAllByRole('row')).toHaveLength(0);
  });
});

describe('⛔ the two narrowings agree — Rust’s and the page’s', () => {
  /** The same cases `tags::matching`'s gates drive in Rust. */
  const CASES: ReadonlyArray<{
    families: string[];
    roles: Role[];
    expect: string[];
  }> = [
    { families: [], roles: [], expect: ['Sub Bass', 'Piano', 'Harp', 'Guitar', 'Cabasa'] },
    { families: ['Plucked'], roles: [], expect: ['Harp', 'Guitar'] },
    { families: [], roles: ['chords'], expect: ['Piano', 'Harp'] },
    { families: ['Plucked'], roles: ['chords'], expect: ['Harp'] },
    { families: ['Bass', 'Keys'], roles: [], expect: ['Sub Bass', 'Piano'] },
    { families: ['Bass'], roles: ['chords'], expect: [] },
    { families: ['Plucked'], roles: ['melody', 'chords'], expect: ['Harp', 'Guitar'] },
  ];

  it('keepTagged answers what tags::matching answers', () => {
    for (const testCase of CASES) {
      const got = DEVICES.filter((device) =>
        keepTagged(device, testCase.families, testCase.roles),
      ).map((device) => device.name);
      expect(got, JSON.stringify(testCase)).toEqual(testCase.expect);
    }
  });
});
