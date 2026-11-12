/**
 * ⛔⛔ **A FILTER WITH NO VISIBLE CONTROL MUST NOT ACT.**
 *
 * ▶ Owner, 2026-09-05: *"none of the MIDI effects are showing when i click to
 * add a MIDI effect, even though it says there are 16"*, and on the follow-up:
 * *"the MIDI effects list is completely empty, even though it shows i have 16
 * MIDI effects for the count, there are no MIDI effects to drag in."*
 *
 * ⛔⛔ **THE COUNT AND THE LIST CAME FROM TWO PLACES AND ONLY ONE OF THEM WAS
 * FILTERED.** The count is Rust's — `browser_home` → `PlaceRow.count` →
 * `devices_in(place).len()`, unfiltered, and it was telling the truth. The list
 * ran through `keepPitchMod` and `keepTagged` in **every** place, while the
 * pitch-mod pills and `TagFilter` were drawn only over the instruments. The
 * filter state lives in `usePreview` — module-level zustand — so it survives
 * navigating away, and every MIDI effect, audio effect and plugin row carries
 * `pitchMod: false`, `family: ''` and `roles: []`. One family pill pressed while
 * browsing Instruments therefore deleted all sixteen note devices, with no
 * control anywhere on the screen to explain why.
 *
 * ⚠ **Every failure below is a silent one.** Nothing throws, nothing fails to
 * typecheck, and the number beside the empty list keeps saying 16 — which is
 * exactly why the owner reported it as a missing feature rather than as a bug.
 *
 * ⛔ **So this gate walks the product the way the owner did**, through the pills
 * and the arrows, rather than seeding `usePreview` and calling the predicate. A
 * test that set the store by hand would pass over a fix that only cleared the
 * filters on navigation — and clearing them is the wrong fix: a producer coming
 * back to Instruments must find their pills where they left them.
 */

import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

// ⚠ **The real catalogue, not a stub.** The Back arrow is found by its
// translated accessible name, so a test against a key would pass while the
// shipped app drew `explorer.back` on the button.
import '../../i18n';
import type { Axes } from '../../bindings/Axes';
import type { DeviceRow } from '../../bindings/DeviceRow';
import type { Home } from '../../bindings/Home';
import { resetBrowserForTest } from '../../state/browser';
import { resetPreviewForTest } from '../../state/preview';
import { kitPick, kitTicked } from '../../test/kit';

import { Browser } from './Browser';

vi.mock('../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve(undefined)),
}));

const { callBackend } = await import('../../lib/backend');

/**
 * ⛔ **One effect row, with the three fields at the heart of the defect.**
 *
 * ⚠ Rust fills all three with the empty answer for anything that is not a
 * factory instrument — an EQ has no pitch to modulate, belongs to no family and
 * serves no part. Under a filter that is running anyway, "has no family" is
 * indistinguishable from "does not match the family you picked".
 */
const effect = (
  typeId: string,
  name: string,
  whatItIs: string,
  domain: 'note' | 'audio',
): DeviceRow => ({
  typeId,
  name,
  whatItIs,
  domain,
  // ⚠ An effect has no voice to demonstrate itself with, so no ▶ is drawn.
  canHear: false,
  needsSample: false,
  pitchMod: false,
  family: '',
  roles: [],
});

/**
 * ⛔⛔ **THE SIXTEEN, BY THEIR OWN NAMES.**
 *
 * ⚠ **Wavelyne's actual note devices**, taken from `Category::NoteEffect` in
 * `crates/wavelyne-dsp/src/registry.rs` — whose own gate asserts there are exactly
 * sixteen of them, which is the number the owner read off the home screen. A
 * fixture of invented names would make this test agree with nothing.
 */
const MIDI_EFFECTS: readonly DeviceRow[] = (
  [
    ['arpeggiator', 'Wavelyne Arpeggiator', 'arpeggiator with a step-sequenced pattern lane'],
    ['chord_builder', 'Wavelyne Chord Builder', 'chord builder that stacks in the project key'],
    ['scale', 'Wavelyne Scale', "scale corrector sharing the piano roll's scale"],
    ['velocity', 'Wavelyne Velocity', 'velocity shaper — scale, compress, curve, randomise'],
    ['note_length', 'Wavelyne Note Length', 'note length device with legato and gate modes'],
    ['randomizer', 'Wavelyne Randomizer', 'seeded randomiser over pitch, velocity and timing'],
    ['note_echo', 'Wavelyne Note Echo', 'note delay and echo with decay'],
    ['humanizer', 'Wavelyne Humanizer', 'humaniser with real player timing distributions'],
    [
      'voice_leading',
      'Wavelyne Voice Leading',
      'voice leading between chords by part-writing rules',
    ],
    ['range_avoid', 'Wavelyne Range Avoid', "keeps a part clear of another track's register"],
    ['fill_builder', 'Wavelyne Fill Builder', 'builds a fill into the next section boundary'],
    [
      'groove_extract',
      'Wavelyne Groove Extract',
      'extracts groove from a played take, applies it',
    ],
    ['strummer', 'Wavelyne Strummer', 'strum and roll with real hand timing'],
    ['auto_comp', 'Wavelyne Auto Comp', "turns a held chord into an instrument's comping pattern"],
    [
      'phrase_mutate',
      'Wavelyne Phrase Mutate',
      'mutates a phrase, re-rolls identically from seed',
    ],
    ['mpe_shaper', 'Wavelyne MPE Shaper', 'MPE shaper for pressure, slide and glide'],
  ] as const
).map(([typeId, name, whatItIs]) => effect(typeId, name, whatItIs, 'note'));

/**
 * ⚠ **A slice of the audio effects, by their own names too.** The place has the
 * same shape of defect for the same reason — `Category::CoreEffect` rows carry
 * no family either — so it gets the same walk rather than a comment saying it
 * probably works.
 */
const AUDIO_EFFECTS: readonly DeviceRow[] = (
  [
    ['eq', 'Wavelyne EQ', 'transient designer'],
    ['channel_strip', 'Wavelyne Channel Strip', 'gate'],
    ['program_eq', 'Wavelyne Program EQ', 'dynamics'],
    ['compressor', 'Wavelyne Compressor', 'compressor'],
    ['bus_compressor', 'Wavelyne Bus Compressor', 'glue bus compressor'],
    ['multiband', 'Wavelyne Multiband', 'multiband dynamics'],
  ] as const
).map(([typeId, name, whatItIs]) => effect(typeId, name, whatItIs, 'audio'));

/**
 * ⚠ **The same instrument fixture `tagfilter.test.tsx` uses**, deliberately:
 * `Harp` and `Piano` both serve chords from different families, and `Guitar`
 * shares `Harp`'s family without serving chords — so an intersection can be told
 * from a union, and the two files cannot drift into disagreeing about what the
 * pills mean.
 */
const INSTRUMENTS: readonly DeviceRow[] = [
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
 * ⛔⛔ **A FACTORY EXPANSION SHELF — THE PLACES THE RULE ACTUALLY TURNS ON.**
 *
 * ▶ Owner, 2026-09-05: *"those are Factory Expansions that I made last night"*,
 * and *"the factory expansions aren't showing"*. There are four of them and
 * they are live: `Place::ALL` carries `Expansion`..`Expansion4`, `src/bindings/
 * Place.ts` ships their names, and `devices_in` routes all five instrument
 * shelves through `place.shelf()` — one narrowing of `secretarium::catalogue`,
 * never five lists.
 *
 * ⛔⛔ **AND SO THEIR ROWS CARRY REAL TAGS**, unlike an effect's: `devices_in`
 * stamps `family: i.family.name()` and `roles: tags::roles_of(...)` on every row
 * it returns from a shelf. That is the whole reason this fixture exists — the
 * three places above cannot tell the roster question apart from a hand-written
 * list of place names, because for them the two answer the same. Here they
 * disagree, and the shelf is where a producer would meet the difference.
 *
 * ⚠ **Real rows from `freally-library`'s `presets/expansion_1_analog.rs`** — *"subtractive
 * analog"*, the first of the four — with the families the taxonomy gives them.
 * ⛔ Never an invented instrument name: a fixture of made-up rows would agree
 * with nothing in the product.
 *
 * ⚠ **Every one is pitch-modulatable**, and that is not a convenience: the
 * expansion instruments are not in `engine_map`, so `engine_of` returns its
 * `None => EngineKind::Wavetable` answer and `has_pitch_mod(Wavetable)` is true
 * for all of them. The pitch-mod pills are therefore drawn on a shelf too.
 *
 * ⚠ The exact role set per instrument is the taxonomy's business — `roles()`
 * widens `role()` and `roles_of` never returns an empty list — so this file only
 * states them non-empty and in the vocabulary the pills speak.
 */
const EXPANSION: readonly DeviceRow[] = (
  [
    // ⚠ **In the order the command returns them** — `devices_in` ends a shelf
    // with `sort_by_cached_key(|row| row.name.to_lowercase())`, so a fixture in
    // any other order would let an assertion about the list's order pass here
    // and fail in the product.
    ['airkeys', 'Air Keys', 'Keys', ['chords', 'melody']],
    ['ashpiano', 'Ash Piano', 'Keys', ['chords', 'melody']],
    ['ashfall', 'Ashfall', 'Pad', ['chords']],
    ['aurora', 'Aurora', 'Pad', ['chords']],
    ['bellguitar', 'Bell Guitar', 'Plucked', ['counter', 'melody', 'chords']],
    ['chapelstring', 'Chapel String', 'Plucked', ['counter', 'melody', 'chords']],
    ['laddermono', 'Ladder Mono', 'Bass', ['bassline']],
  ] as const
).map(([slug, name, family, roles]) => ({
  // ⚠ `factory.{slug}`, the way `secretarium::slug` builds it.
  typeId: `factory.${slug}`,
  name,
  // ⚠ **The family twice, deliberately.** A shelf row's `what_it_is` IS
  // `i.family.name()` — the same string — so a fixture that made them differ
  // would be testing a row shape the product never returns.
  whatItIs: family,
  domain: 'instrument' as const,
  canHear: true,
  needsSample: false,
  pitchMod: true,
  family,
  roles: [...roles],
}));

/** What each place answers, keyed the way `browser_place` is asked. */
const ROSTER: Readonly<Record<string, readonly DeviceRow[]>> = {
  instruments: INSTRUMENTS,
  midiEffects: MIDI_EFFECTS,
  audioEffects: AUDIO_EFFECTS,
  expansion: EXPANSION,
};

/**
 * ⛔⛔ **THE COUNT IS RUST'S, AND IT IS UNFILTERED — WHICH IS THE OTHER HALF OF
 * THE REPORT.** `PlaceRow.count` is `devices_in(place).len()`, so the home
 * screen says sixteen no matter what any pill is doing. The fixture states it
 * from the roster's own length, so the number on the row and the number of rows
 * behind it cannot drift inside this file either.
 */
const HOME: Home = {
  places: [
    {
      place: 'instruments',
      labelKey: 'places.instruments',
      count: INSTRUMENTS.length,
      needsNotes: true,
    },
    {
      place: 'midiEffects',
      labelKey: 'places.midiEffects',
      count: MIDI_EFFECTS.length,
      needsNotes: true,
    },
    {
      place: 'audioEffects',
      labelKey: 'places.audioEffects',
      count: AUDIO_EFFECTS.length,
      needsNotes: false,
    },
    // ⚠ **Directly after Instruments in `Place::ALL`**, because that is what a
    // shelf is. It needs notes for the same reason Instruments does.
    {
      place: 'expansion',
      labelKey: 'places.expansion',
      count: EXPANSION.length,
      needsNotes: true,
    },
  ],
  roots: [],
  kits: [],
};

/**
 * ⚠ **The axes are the TAXONOMY's, not the place's.** `browser_axes` answers
 * once from `Family::ALL` and the role vocabulary, and the pills it draws do not
 * change as a producer walks between places — which is exactly how a family
 * pressed over the instruments is still pressed over a shelf. The families here
 * are `factory::taxonomy::Family::ALL`, in its order; `Pad` is on the list
 * because Factory Expansion holds pads and Instruments does not, so the walk
 * below can press something the two rosters disagree about.
 */
const AXES: Axes = {
  families: [
    'Bass',
    'Lead',
    'Pad',
    'Keys',
    'Plucked',
    'Mallet',
    'Orchestral',
    'Vocal',
    'Percussion',
    'Rhythmic',
    'Fx',
  ],
  roles: [
    { role: 'melody', labelKey: 'roles.melody' },
    { role: 'counter', labelKey: 'roles.counter' },
    { role: 'bassline', labelKey: 'roles.bassline' },
    { role: 'chords', labelKey: 'roles.chords' },
    { role: 'percussion', labelKey: 'roles.percussion' },
  ],
};

/**
 * ⛔⛔ **THE BACKEND, ANSWERING PER PLACE.**
 *
 * ▶ `Browser.tsx` re-fetches on every mount *and* on every navigation, so a
 * fixture that only seeds `useBrowser.devices` empties itself one microtask
 * later — `pitchmod.test.tsx` records that trap at length. ⚠ This walk navigates
 * between three places, so seeding could not have worked in any case: the list
 * has to come from the command, keyed on the `place` argument, exactly as it
 * does in the shipped app.
 */
function serveEverything(): void {
  vi.mocked(callBackend).mockImplementation((command: string, args?: Record<string, unknown>) => {
    if (command === 'browser_home') return Promise.resolve(HOME);
    if (command === 'browser_axes') return Promise.resolve(AXES);
    if (command === 'browser_place') {
      // ⚠ **Narrowed rather than stringified.** `args` is `Record<string,
      // unknown>`, and `String(unknown)` is how a mistyped argument arrives as
      // the literal `[object Object]` and quietly matches no place at all.
      const place = typeof args?.place === 'string' ? args.place : '';
      return Promise.resolve([...(ROSTER[place] ?? [])]);
    }
    return Promise.resolve(undefined);
  });
}

/**
 * ⚠ **Lets the fetch behind a click land.** `go()` awaits `browser_place` before
 * it writes `devices`, so an assertion made straight after a navigation would
 * read the *previous* place's list — and the state arriving afterwards draws
 * React's *"an update was not wrapped in act"*.
 *
 * ⚠ **Several turns, not one.** `go` → `load` → `callBackend` is three `await`s
 * deep and each one costs a microtask, even on an already-resolved promise.
 */
const settle = async (): Promise<void> => {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
  });
};

/**
 * The device NAMES on screen.
 *
 * ⚠ **The name span, not the row's text.** A row can also carry the pitch-mod
 * mark, whose `<title>` reads as text — so `row.textContent` would be
 * `"HarpPitch mod"` and every assertion would be about the mark as well.
 *
 * ⚠ **`queryAll`, so an empty list is an empty array rather than a throw.**
 * Emptiness IS the defect here; `getAllByRole` would report it as *"unable to
 * find an accessible element"*, which reads like a broken selector instead of
 * *"expected 16, received 0"*.
 */
const shown = (): string[] =>
  within(screen.getByTestId('browser-devices'))
    .queryAllByRole('row')
    .map((row) => row.querySelector('.wavelyne-browser-name')?.textContent?.trim() ?? '');

/** The number the home screen prints beside a place. */
const countOn = (place: string): string =>
  within(screen.getByTestId(`browser-place-${place}`))
    .getByTestId('browser-place-count')
    .textContent?.trim() ?? '';

beforeEach(() => {
  resetBrowserForTest();
  resetPreviewForTest();
  vi.mocked(callBackend).mockClear();
  serveEverything();
});

/**
 * ⛔ **The walk the owner took**, from the categories into Instruments, through
 * the two pill rows, and back out towards a category those pills say nothing
 * about.
 */
async function withBothFiltersSetInInstruments(
  user: ReturnType<typeof userEvent.setup>,
): Promise<void> {
  await user.click(screen.getByTestId('browser-place-instruments'));
  await settle();

  // ⚠ Both controls, because the report is reproduced by *either* of them and
  // the fix has to cover both predicates rather than whichever one was noticed.
  kitPick('tag-filter-families', 'Plucked');
  await user.click(screen.getByTestId('browser-pitchmod-with'));

  // ⛔ The pills genuinely narrow where they are drawn — otherwise everything
  // below would be green over a "fix" that simply stopped filtering at all.
  expect(shown()).toEqual(['Harp', 'Guitar']);
}

/** ⚠ Out to the categories and into another place, the way the arrows do it. */
async function goVia(user: ReturnType<typeof userEvent.setup>, place: string): Promise<void> {
  await user.click(screen.getByLabelText('Back'));
  await settle();
  await user.click(screen.getByTestId(`browser-place-${place}`));
  await settle();
}

describe('⛔⛔ a filter with no visible control does not act', () => {
  it('lists all sixteen MIDI effects with the instrument pills still set', async () => {
    const user = userEvent.setup();
    render(<Browser />);
    await settle();

    await withBothFiltersSetInInstruments(user);

    // Back to the categories, where the count the owner read is still sixteen.
    await user.click(screen.getByLabelText('Back'));
    await settle();
    expect(countOn('midiEffects')).toBe('16');

    await user.click(screen.getByTestId('browser-place-midiEffects'));
    await settle();

    // ⛔⛔ **THE REPORT, INVERTED.** Sixteen on the row, sixteen rows behind it.
    expect(shown()).toHaveLength(MIDI_EFFECTS.length);
    expect(shown()).toEqual(MIDI_EFFECTS.map((row) => row.name));
  });

  it('lists every audio effect through the same walk', async () => {
    const user = userEvent.setup();
    render(<Browser />);
    await settle();

    await withBothFiltersSetInInstruments(user);
    await goVia(user, 'audioEffects');

    expect(shown()).toEqual(AUDIO_EFFECTS.map((row) => row.name));
  });

  it('⛔ draws neither control there — which is the whole reason it must not act', async () => {
    // ⚠ **The other side of the same expression.** A producer facing an empty
    // list with no pill on screen has nothing to un-press; that is what turned a
    // filter into *"there are no MIDI effects to drag in"*.
    const user = userEvent.setup();
    render(<Browser />);
    await settle();

    await withBothFiltersSetInInstruments(user);
    await goVia(user, 'midiEffects');

    expect(screen.queryByTestId('browser-pitchmod-pills')).toBeNull();
    expect(screen.queryByTestId('tag-filter')).toBeNull();
  });

  it('⛔ leaves the pills where the producer left them, rather than clearing them', async () => {
    // ⛔ **Not applying a filter is not the same as forgetting it.** Clearing on
    // navigation would also make the symptom go away, and would lose a
    // producer's narrowing every time they glanced at another category.
    const user = userEvent.setup();
    render(<Browser />);
    await settle();

    await withBothFiltersSetInInstruments(user);
    await goVia(user, 'midiEffects');
    await goVia(user, 'instruments');

    expect(kitTicked('tag-filter-families')).toContain('Plucked');
    expect(screen.getByTestId('browser-pitchmod-with')).toHaveAttribute('aria-checked', 'true');
    expect(shown()).toEqual(['Harp', 'Guitar']);
  });
});

describe('⚠ and each control still narrows where it IS drawn', () => {
  it('the family pills narrow the instruments', async () => {
    const user = userEvent.setup();
    render(<Browser />);
    await settle();
    await user.click(screen.getByTestId('browser-place-instruments'));
    await settle();

    expect(shown()).toHaveLength(INSTRUMENTS.length);
    kitPick('tag-filter-families', 'Percussion');
    expect(shown()).toEqual(['Cabasa']);
  });

  it('the pitch-mod pill narrows the instruments', async () => {
    const user = userEvent.setup();
    render(<Browser />);
    await settle();
    await user.click(screen.getByTestId('browser-place-instruments'));
    await settle();

    await user.click(screen.getByTestId('browser-pitchmod-without'));
    expect(shown()).toEqual(['Cabasa']);
  });
});

/**
 * ⛔⛔ **THE OTHER HALF OF THE RULE, AND THE HALF THE THREE PLACES ABOVE CANNOT
 * SEE: WHERE THE CONTROL *IS* DRAWN, IT ACTS — INCLUDING SOMEWHERE THE PRODUCER
 * DID NOT PRESS IT.**
 *
 * ⛔⛔ **WHY THIS BLOCK EXISTS.** For Instruments, MIDI Effects and Audio
 * Effects, *"is this place called `instruments`?"* and *"do these rows carry
 * tags?"* give the same answer — so every walk above stays green whichever of
 * the two the page asks, and a gate made only of those walks cannot see the
 * difference. The four **Factory Expansion** shelves are where they part: their
 * rows come from `secretarium::catalogue` through `Place::shelf`, so they carry
 * a real `family` and real `roles`, and they are *not* called `instruments`.
 *
 * ▶ The reconciliation item this closes, in the owner's words: *"the tag /
 * pitch-mod filters must apply on the four expansion shelves too"*. A page that
 * asked for the place's NAME would draw no pills there and narrow nothing —
 * three hundred and fifty rows under a filter a producer cannot see or reach.
 *
 * ⚠ **So a revert of that one condition turns this block red**, which is the
 * only reason it is safe to have written the condition as a question about the
 * roster in the first place. Everything else in this file would let it through.
 */
describe('⛔⛔ a Factory Expansion shelf keeps its pills, and they narrow it', () => {
  it('narrows the shelf by the family pressed over the instruments', async () => {
    const user = userEvent.setup();
    render(<Browser />);
    await settle();

    // Plucked, plus "with pitch mod" — set over the instruments, as always.
    await withBothFiltersSetInInstruments(user);
    await goVia(user, 'expansion');

    // ⛔ **The control came with the producer**, because the shelf has something
    // for it to say. This is the assertion a place-name test fails.
    expect(screen.getByTestId('tag-filter')).toBeInTheDocument();
    expect(kitTicked('tag-filter-families')).toContain('Plucked');

    // ⛔ **And it acted.** The shelf's two Plucked rows, not all seven — and not
    // the instruments' Harp and Guitar, which live in a different place.
    expect(shown()).toEqual(['Bell Guitar', 'Chapel String']);
  });

  it('⛔ empties the shelf only with the pill on screen, and one press brings it back', async () => {
    // ⛔⛔ **THIS IS THE LINE BETWEEN THE FIX AND THE DEFECT.** An empty list is
    // not by itself the bug the owner reported: *"there are no MIDI effects to
    // drag in"* was a bug because **nothing on screen explained it and nothing
    // could undo it**. Percussion is a family the analog shelf does not hold, so
    // the shelf legitimately narrows to nothing — with the pressed pill right
    // there above the empty list, and Clear one click away.
    const user = userEvent.setup();
    render(<Browser />);
    await settle();

    await user.click(screen.getByTestId('browser-place-instruments'));
    await settle();
    kitPick('tag-filter-families', 'Percussion');
    expect(shown()).toEqual(['Cabasa']);

    await goVia(user, 'expansion');

    expect(shown()).toEqual([]);
    expect(kitTicked('tag-filter-families')).toContain('Percussion');

    await user.click(screen.getByTestId('tag-filter-clear'));
    expect(shown()).toEqual(EXPANSION.map((row) => row.name));
  });

  it('⚠ draws the pitch-mod pills there too, and they narrow the shelf', async () => {
    // ⚠ **Both controls, because the reconciliation names both.** Every
    // expansion row is pitch-modulatable — they fall to `engine_of`'s wavetable
    // answer — so "with" keeps the shelf whole and "without" empties it. Under a
    // predicate that had been switched off here, "without" would list all seven.
    const user = userEvent.setup();
    render(<Browser />);
    await settle();
    await user.click(screen.getByTestId('browser-place-expansion'));
    await settle();

    expect(screen.getByTestId('browser-pitchmod-pills')).toBeInTheDocument();

    await user.click(screen.getByTestId('browser-pitchmod-with'));
    expect(shown()).toEqual(EXPANSION.map((row) => row.name));

    await user.click(screen.getByTestId('browser-pitchmod-without'));
    expect(shown()).toEqual([]);
  });

  it('counts the whole shelf on the home row whatever the pills are doing', async () => {
    // ⚠ **The same unfiltered count that made the original report confusing**,
    // asserted here so the shelf cannot quietly acquire the other half of it.
    const user = userEvent.setup();
    render(<Browser />);
    await settle();

    await withBothFiltersSetInInstruments(user);
    await user.click(screen.getByLabelText('Back'));
    await settle();

    expect(countOn('expansion')).toBe(String(EXPANSION.length));
  });
});
