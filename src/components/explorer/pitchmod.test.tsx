/**
 * ⛔⛔ **THE PITCH-MODULATION PILL, DRIVEN THE WAY A PRODUCER DRIVES IT.**
 *
 * ▶ Owner instruction, 2026-09-02: *"i also want to ensure that this app
 * actually 'filters' the 'pitch modulateable' instruments by a pill just like
 * 'Freally MIDI Master' does, so that way you know exactly which instruments
 * you can modulate the pitch within"*.
 *
 * ⚠ **Every failure below is a silent one.** A pill that narrows nothing, a
 * pill that cannot be un-pressed, a mark drawn on the wrong half, or a pill
 * offered on a list of somebody else's plugins where the question does not
 * apply — none of them throws, and none shows up in a typecheck. The roster is
 * 248 rows long, so "it looked fine" is not a check anybody performs.
 */

import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { DeviceRow } from '../../bindings/DeviceRow';
// ⚠ **The real catalogue, not a stub.** These assertions read the mark's
// accessible name, which is a translated string — a test against a key would
// pass while the shipped app drew `browser.withPitchMod` on every row.
import '../../i18n';
import { useBrowser } from '../../state/browser';
import { usePlugins, useRack } from '../../state/plugins';
import { usePreview } from '../../state/preview';
import { useMixer } from '../../state/seam';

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
 * What `browser_place` answers, which is what the LIST ends up holding.
 *
 * ⛔⛔ **THE BROWSER RE-FETCHES ITS PLACE ON EVERY MOUNT**, deliberately — see
 * the lane effect in `Browser.tsx`, whose ref starts `undefined` so a remount
 * cannot leave a producer looking at the previous lane's plugins. So seeding
 * `useBrowser.devices` and answering `undefined` to every command is a fixture
 * that **empties itself** one microtask after render: the store is overwritten
 * with `devices ?? []`.
 *
 * ⚠ **And that is why this file was the only one that went red.** Its siblings
 * drive the pills with `fireEvent`, which is synchronous and never lets the
 * pending fetch resolve; `userEvent` awaits, so the wipe lands between the click
 * and the assertion. ▶ A gate that only passes because nothing flushed the
 * microtask queue is a gate passing for the wrong reason — so this answers the
 * command the way the backend does instead.
 */
let served: readonly DeviceRow[] = [];

/**
 * ⚠ **Lets the mount-time fetch land.** The three tests below that press nothing
 * would otherwise assert before it resolves and draw React's *"an update was not
 * wrapped in act"* warning as the state arrived afterwards — the same fetch the
 * clicking tests flush by awaiting `user.click`.
 */
const settle = async (): Promise<void> => {
  await act(async () => {
    await Promise.resolve();
  });
};

/** Puts a set of rows behind `browser_place`, the way the backend serves them. */
function serve(devices: readonly DeviceRow[]): void {
  served = devices;
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(command === 'browser_place' ? [...served] : undefined),
  );
}

/** One row, with the two fields these tests care about. */
function device(name: string, pitchMod: boolean): DeviceRow {
  return {
    typeId: `factory.${name.toLowerCase().replace(/\s+/g, '')}`,
    name,
    // ⚠ **Deliberately free of the letter the search test types.** The first
    // draft used *Orchestral*, and `keep()` matches `whatItIs` as well as the
    // name — so *Flute* survived a search for "c" through its family and the
    // test failed for a reason that had nothing to do with the pill.
    whatItIs: pitchMod ? 'Strings & Winds' : 'Struck',
    domain: 'instrument',
    canHear: true,
    needsSample: false,
    pitchMod,
    // ⚠ The tag axes. These tests are about the pitch-mod pill, so the values
    // only have to be present and consistent — a pitched instrument holds a
    // line, a struck one is percussion.
    family: pitchMod ? 'Orchestral' : 'Percussion',
    roles: pitchMod ? ['melody'] : ['percussion'],
  };
}

/**
 * ⚠ **A slice of the real split, not a symmetric fixture.** Two that have it and
 * three that do not, drawn from families that genuinely straddle the line —
 * because the whole reason this is a filter and not a folder is that the split
 * cuts *through* the families.
 */
const DEVICES: readonly DeviceRow[] = [
  device('Cello', true),
  device('Flute', true),
  device('Marimba', false),
  device('Cabasa', false),
  device('Chau Gong', false),
];

beforeEach(() => {
  serve(DEVICES);
  useBrowser.setState({
    home: { places: [], roots: [], kits: [] },
    // ⚠ **A history whose cursor sits on the place**, rather than a `view`
    // field — where the browser is is derived from the cursor now.
    history: {
      entries: [{ kind: 'categories' }, { kind: 'place', place: 'instruments' }],
      cursor: 1,
    },
    devices: [...DEVICES],
    listing: { path: '', parent: null, entries: [], hasRoot: false },
  });
  usePreview.setState({ filter: '', pitchMod: null });
  usePlugins.setState({ state: undefined });
  useRack.setState({
    view: {
      track: null,
      cards: [],
      totalLatencySamples: 0,
      totalLatencyMs: 0,
      collapsed: false,
      groups: [],
      drops: [],
    },
  });
  useMixer.setState({ selected: null });
});

describe('the pitch-modulation pill', () => {
  it('starts unpressed, showing both halves of the roster', async () => {
    // ⛔ **`null` is the default and it is "both".** A browser that opened
    // filtered would hide 157 instruments from a producer who never asked it to.
    render(<Browser />);
    await settle();
    // ⚠ THE LAYOUT PASS (TASK-437I): the pills are one segmented switch, so `aria-checked`.
    expect(screen.getByTestId('browser-pitchmod-any')).toHaveAttribute('aria-checked', 'true');
    for (const row of DEVICES) {
      expect(screen.getByText(row.name)).toBeInTheDocument();
    }
  });

  it('narrows to the instruments whose pitch can be modulated', async () => {
    const user = userEvent.setup();
    render(<Browser />);
    await user.click(screen.getByTestId('browser-pitchmod-with'));

    expect(screen.getByText('Cello')).toBeInTheDocument();
    expect(screen.getByText('Flute')).toBeInTheDocument();
    // ⚠ The point of the pill: the other three are gone, not greyed.
    expect(screen.queryByText('Marimba')).not.toBeInTheDocument();
    expect(screen.queryByText('Cabasa')).not.toBeInTheDocument();
    expect(screen.queryByText('Chau Gong')).not.toBeInTheDocument();
  });

  it('narrows the other way too', async () => {
    // ⚠ **Both halves are useful.** "Show me what I cannot bend" is how a
    // producer finds the struck instruments for a percussion pass.
    const user = userEvent.setup();
    render(<Browser />);
    await user.click(screen.getByTestId('browser-pitchmod-without'));

    expect(screen.getByText('Marimba')).toBeInTheDocument();
    expect(screen.queryByText('Cello')).not.toBeInTheDocument();
  });

  it('clears when the pressed pill is pressed again', async () => {
    // ⛔ **The other product's gesture**, and the one a producer who uses both
    // already has in their hands. Without it the only way back to the full list
    // is a third button, which is a control that exists to undo a control.
    const user = userEvent.setup();
    render(<Browser />);
    const withPitch = screen.getByTestId('browser-pitchmod-with');

    await user.click(withPitch);
    expect(withPitch).toHaveAttribute('aria-checked', 'true');
    expect(screen.queryByText('Marimba')).not.toBeInTheDocument();

    await user.click(withPitch);
    expect(withPitch).toHaveAttribute('aria-checked', 'false');
    expect(screen.getByTestId('browser-pitchmod-any')).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByText('Marimba')).toBeInTheDocument();
  });

  it('marks the rows that have it and only those', async () => {
    // ⛔ **The half of the question the pill does not answer.** A filter only
    // helps somebody who already knows to look for one; this is what tells a
    // producer who is just scrolling. ⚠ Drawn on the ones that HAVE it — an
    // absent mark beside an inert knob reads the same way as a "no" mark would.
    render(<Browser />);
    await settle();
    const marks = screen.getAllByRole('img', { name: 'Pitch mod' });
    expect(marks).toHaveLength(2);

    // And it is an SVG, never the `∿` glyph — U+223F is absent from Noto Sans
    // and drew an empty box in the other product.
    for (const mark of marks) {
      expect(mark.tagName.toLowerCase()).toBe('svg');
    }
  });

  it('composes with the text filter rather than replacing it', async () => {
    // ⚠ Two narrowings, both applied. A producer who typed "c" and then pressed
    // the pill means both, and a pill that reset the search would be a control
    // that undoes the one above it.
    const user = userEvent.setup();
    usePreview.setState({ filter: 'c' });
    render(<Browser />);
    await user.click(screen.getByTestId('browser-pitchmod-with'));

    expect(screen.getByText('Cello')).toBeInTheDocument();
    // Cabasa and Chau Gong match "c" but have no pitch mod; Flute has pitch mod
    // but does not match "c".
    expect(screen.queryByText('Cabasa')).not.toBeInTheDocument();
    expect(screen.queryByText('Flute')).not.toBeInTheDocument();
  });

  it('is absent where the question does not apply', async () => {
    // ⛔ **Not disabled — absent.** An effect rack has no pitch to modulate, so
    // a pill there could only ever answer "none of these". This project refuses
    // controls that can only fail.
    // ⚠ **Both ends, because the browser re-reads on mount** — see `serve`.
    serve([device('Wavelyne EQ', false), device('Wavelyne Compressor', false)]);
    useBrowser.setState({
      devices: [device('Wavelyne EQ', false), device('Wavelyne Compressor', false)],
    });
    render(<Browser />);
    await settle();
    expect(screen.queryByTestId('browser-pitchmod-pills')).not.toBeInTheDocument();
  });
});
