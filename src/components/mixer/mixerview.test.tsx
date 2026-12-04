/**
 * ⛔⛔ **THE MIXER'S SIMPLE AND FULL VIEWS** — TASK-866 (the owner, 2026-11-14: *"complex &
 * simple view of mixer - everything (knobs and view meter), or just faders and regular
 * meters"*).
 *
 * A switch in the rack's *Show* group:
 * - **Simple**: each strip is its name, pan, fader, plain level meter, solo, mute and arm, on a
 *   narrower strip. Nothing else is drawn, and the rack's Meters and Knobs keys (which have
 *   nothing left to act on) are put away with it;
 * - **Full**: every control of every strip, as the mixer has always drawn it.
 *
 * ⛔ **The project's, not the machine's** (`ProjectSettings::mixer_view`): a press is one
 * project operation, like the snap mode, and every window and every peer shows the same view.
 * ⚠ A project that has never chosen, or holds a token this build does not know, is shown Full.
 *
 * Coverage id: `@mixer.simple-full-view`.
 */

import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ChannelStrip as Strip } from '../../bindings/ChannelStrip';
import { useAudioStatus } from '../../state/audio';
import { resetMetersForTest } from '../../state/meters';
import { resetMixerForTest, selectStrip, useMixer } from '../../state/mixer';
import { mixerViewOf } from '../../state/mixerView';
import { resetPreferencesForTest, usePreferences } from '../../state/preferences';
import { useArrangement } from '../../state/seam';

import { MixerRack } from './MixerRack';
import { holdStrip, leadingStrip } from './scrollAnchor';

const { callBackend, hasBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  hasBackend: vi.fn(() => true),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult: (command: string, args?: Record<string, unknown>) =>
    callBackend(command, args).then((value) => ({ value })),
  hasBackend,
}));

const KICK = '11111111-1111-4111-8111-111111111111';
const BASS = '22222222-2222-4222-8222-222222222222';

/** ⚠ A strip with everything a full strip can draw: its knobs, an input, a note source. */
function strip(overrides: Partial<Strip> = {}): Strip {
  return {
    id: 1,
    trackId: KICK,
    parentId: null,
    name: 'Kick',
    kind: 'audio',
    gainDb: 0,
    pan: 0,
    mute: false,
    solo: false,
    audible: true,
    meter: 0,
    input: null,
    notesFrom: null,
    monitor: false,
    armed: false,
    fx: {
      low: 0,
      mid: 0,
      high: 0,
      room: 0,
      echo: 0,
      heat: 0,
      pitchMod: 0,
      granular: 0,
      compressorOn: 0,
      threshold: -18,
      ratio: 4,
      attack: 10,
      release: 120,
      makeup: 0,
      heatCharacter: 0,
      compressorSource: 0,
      tame: 0,
    } as never,
    ...overrides,
  };
}

const RACK: Strip[] = [
  strip({ id: 1, trackId: KICK, name: 'Kick', meter: 0 }),
  strip({ id: 2, trackId: BASS, name: 'Bass', kind: 'midi', meter: 1 }),
  strip({ id: 3, trackId: null, name: 'Master', kind: 'master', meter: 2 }),
];

/** The project says which view: `undefined` is a project that has never chosen. */
function project(mixerView: string | undefined): void {
  act(() => {
    useArrangement.setState({
      view: {
        tracks: [
          { id: KICK, locked: false },
          { id: BASS, locked: false },
        ],
        settings: mixerView === undefined ? { snap: 'adaptive' } : { snap: 'adaptive', mixerView },
      } as never,
    });
  });
}

function rack(mixerView: string | undefined): void {
  project(mixerView);
  render(<MixerRack />);
  act(() => {
    useMixer.setState({ strips: RACK, loaded: true });
    useAudioStatus.setState({ status: { inputChannels: 2 } as never });
    // ⚠ Everything the Show group can ask for, so Full has it all to draw.
    usePreferences.getState().update({ mixerKnobs: true, mixerMeters: 'both' });
  });
}

/** Whether `strip-<part>-<id>` is drawn. */
const drawn = (part: string, id: number): boolean =>
  screen.queryByTestId(`strip-${part}-${String(id)}`) !== null;

/** What only the full view draws on a track's strip. */
const FULL_ONLY = [
  'vu',
  'fx',
  'heatCharacter',
  'comp',
  // ⛔ TASK-867: the compressor's source and Tame are the full view's too.
  'compressorSource',
  'tame',
  'monitor',
  'notes-from',
  'input',
  'lock',
] as const;
/** What both views draw on a track's strip. */
const BOTH = ['pan', 'fader', 'meter', 'solo', 'mute', 'arm'] as const;

beforeEach(() => {
  callBackend.mockClear();
  callBackend.mockImplementation(() => Promise.resolve(undefined as unknown));
});

afterEach(() => {
  act(() => {
    resetMixerForTest();
    resetMetersForTest();
    resetPreferencesForTest();
    useArrangement.setState({ view: undefined });
    useAudioStatus.setState({ status: null });
  });
});

describe('⛔ which view the project is on', () => {
  it('⛔ a project that has never chosen is shown Full', () => {
    rack(undefined);
    expect(screen.getByTestId('mixer-view-full')).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByTestId('mixer-view-simple')).toHaveAttribute('aria-checked', 'false');
    expect(screen.getByTestId('mixer-rack')).toHaveAttribute('data-view', 'full');
  });

  it('⛔ a project left on Simple opens on Simple', () => {
    rack('simple');
    expect(screen.getByTestId('mixer-view-simple')).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByTestId('mixer-rack')).toHaveAttribute('data-view', 'simple');
  });

  it('⚠ a token this build does not know is the full view, never a blank rack', () => {
    for (const token of [undefined, '', 'narrow', 'Simple', 'FULL']) {
      expect(mixerViewOf(token), String(token)).toBe('full');
    }
    expect(mixerViewOf('simple')).toBe('simple');
    expect(mixerViewOf('full')).toBe('full');
  });

  it('⛔ a press is ONE project operation, through the project’s own door', async () => {
    rack(undefined);
    fireEvent.click(screen.getByTestId('mixer-view-simple'));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('arrangement_edit', {
        edit: { do: 'setMixerView', view: 'simple' },
      });
    });
    // ⚠ And not a preference: the view is the project's.
    expect(usePreferences.getState()).not.toHaveProperty('mixerView');
  });

  it('⛔ the switch is reached and worked from the keyboard', () => {
    rack(undefined);
    const group = screen.getByTestId('mixer-view');
    expect(group).toHaveAttribute('role', 'radiogroup');
    // ⚠ One stop in the tab order, on the view that is chosen.
    expect(screen.getByTestId('mixer-view-full')).toHaveAttribute('tabindex', '0');
    expect(screen.getByTestId('mixer-view-simple')).toHaveAttribute('tabindex', '-1');
    expect(within(group).getAllByRole('radio')).toHaveLength(2);
  });
});

describe('⛔ Simple: faders, pan, mute, solo, arm and plain meters', () => {
  it('⛔ every track’s strip draws those, and nothing else', () => {
    rack('simple');
    for (const id of [1, 2]) {
      for (const part of BOTH) expect(drawn(part, id), `${part} on strip ${id}`).toBe(true);
      for (const part of FULL_ONLY) {
        expect(drawn(part, id), `${part} on strip ${id} in Simple`).toBe(false);
      }
    }
  });

  it('⛔ every strip stays reachable: all of them drawn, the master with its fader and meter', () => {
    rack('simple');
    for (const id of [1, 2, 3]) {
      expect(screen.getByTestId(`strip-${String(id)}`)).toBeInTheDocument();
      expect(drawn('fader', id)).toBe(true);
      expect(drawn('meter', id)).toBe(true);
    }
    // ⚠ The name is still there to read, and to rename by double-click.
    expect(screen.getByTestId('strip-1')).toHaveTextContent('Kick');
    expect(drawn('vu', 3)).toBe(false);
    expect(drawn('fx', 3)).toBe(false);
  });

  it('⛔ the meter is the plain ladder even when the rack’s Meters key asks for needles alone', () => {
    rack('simple');
    act(() => {
      usePreferences.getState().update({ mixerMeters: 'vu' });
    });
    expect(drawn('meter', 1)).toBe(true);
    expect(drawn('vu', 1)).toBe(false);
  });

  it('⛔ the keys that have nothing left to act on are put away; Loudness and Radar stay', () => {
    rack('simple');
    expect(screen.queryByTestId('mixer-meters')).toBeNull();
    expect(screen.queryByTestId('mixer-vu-reference')).toBeNull();
    expect(screen.queryByTestId('mixer-knobs')).toBeNull();
    expect(screen.getByTestId('mixer-loudness')).toBeInTheDocument();
    expect(screen.getByTestId('mixer-radar')).toBeInTheDocument();
    // ⚠ And the tracks' own keys: a track is still added and removed here.
    expect(screen.getByTestId('mixer-add-track')).toBeInTheDocument();
  });
});

describe('⛔ Full: every control of every strip', () => {
  it('⛔ draws what the strip has always drawn', () => {
    rack('full');
    for (const id of [1, 2]) {
      for (const part of [...BOTH, ...FULL_ONLY]) {
        expect(drawn(part, id), `${part} on strip ${id} in Full`).toBe(true);
      }
    }
    expect(screen.getByTestId('mixer-meters')).toBeInTheDocument();
    expect(screen.getByTestId('mixer-knobs')).toBeInTheDocument();
  });

  it('⚠ and still folds its knobs by the rack’s Knobs key', () => {
    rack('full');
    act(() => {
      usePreferences.getState().update({ mixerKnobs: false });
    });
    expect(drawn('fx', 1)).toBe(false);
    expect(drawn('input', 1)).toBe(true);
    expect(drawn('vu', 1)).toBe(true);
  });
});

describe('⛔ switching keeps the selection and the scroll', () => {
  it('⛔ the selected strip is still selected in the other view', () => {
    rack('full');
    act(() => {
      selectStrip(BASS);
    });
    expect(screen.getByTestId('strip-2')).toHaveAttribute('data-selected', 'true');
    project('simple');
    expect(screen.getByTestId('mixer-rack')).toHaveAttribute('data-view', 'simple');
    expect(screen.getByTestId('strip-2')).toHaveAttribute('data-selected', 'true');
    expect(useMixer.getState().selected).toBe(BASS);
  });

  /** A row of strips at these left edges, each `width` wide, the row's own edge at 100. */
  function row(lefts: number[], width: number): HTMLElement {
    const box = document.createElement('div');
    box.getBoundingClientRect = () => ({ left: 100, right: 500 }) as DOMRect;
    lefts.forEach((left, at) => {
      const each = document.createElement('section');
      each.dataset.strip = String(at + 1);
      each.getBoundingClientRect = () =>
        ({ left: left - box.scrollLeft, right: left + width - box.scrollLeft }) as DOMRect;
      box.append(each);
    });
    return box;
  }

  it('⛔ the strip at the leading edge is found, and how far past the edge it starts', () => {
    // Full strips, 140 apart; scrolled 200: strip 1 is gone, strip 2 straddles the edge.
    const full = row([100, 240, 380, 520], 136);
    full.scrollLeft = 200;
    expect(leadingStrip(full)).toEqual({ id: '2', offset: -60 });
    full.scrollLeft = 0;
    expect(leadingStrip(full)).toEqual({ id: '1', offset: 0 });
  });

  it('⛔ and it is put back there when the strips change width', () => {
    // Full, scrolled 320: strips 1 and 2 are past the edge, strip 3 straddles it.
    const full = row([100, 240, 380, 520], 136);
    full.scrollLeft = 320;
    const anchor = leadingStrip(full);
    expect(anchor).toEqual({ id: '3', offset: -40 });
    // The same rack in Simple: 108 apart. Unheld, the same scroll shows strip 4.
    const simple = row([100, 208, 316, 424], 104);
    simple.scrollLeft = 320;
    expect(leadingStrip(simple)?.id).toBe('4');
    if (anchor !== null) holdStrip(simple, anchor);
    // ⛔ Strip 3 leads again, as far past the edge as it was.
    expect(leadingStrip(simple)).toEqual({ id: '3', offset: -40 });
    expect(simple.scrollLeft).toBe(256);
  });

  it('⚠ a strip that is gone moves nothing', () => {
    const simple = row([100, 208], 104);
    simple.scrollLeft = 40;
    holdStrip(simple, { id: '9', offset: 0 });
    expect(simple.scrollLeft).toBe(40);
  });
});
