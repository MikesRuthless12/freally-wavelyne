/**
 * ⛔⛔ **THE MASTER'S EFFECTS KEY** — TASK-869 (the owner, 2026-11-14: *"all
 * effects on off for master"*).
 *
 * What the page owes the producer:
 *
 * - the key is on the master strip alone, in both of the mixer's views;
 * - it says what is true: lit while the master's effects play, unlit with words
 *   beside it while they are held off (an export made then has none);
 * - a press is ONE project edit, `setMasterEffects`, asking for the other
 *   state: no device's switch is written and no knob is moved;
 * - held off, the master's Granular knob is drawn at rest and still turns.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ChannelStrip as Strip } from '../../bindings/ChannelStrip';
import { useAudioStatus } from '../../state/audio';
import { resetMetersForTest } from '../../state/meters';
import { resetMixerForTest, useMixer } from '../../state/mixer';
import { resetPreferencesForTest, usePreferences } from '../../state/preferences';
import { useArrangement } from '../../state/seam';

import { MixerRack } from './MixerRack';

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
      granular: 0.4,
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

const MASTER = 2;
const RACK: Strip[] = [
  strip({ id: 1, trackId: KICK, name: 'Kick', meter: 0 }),
  strip({ id: MASTER, trackId: null, name: 'Master', kind: 'master', meter: 1 }),
];

/** The project as the seam answers it: `off` is what its settings hold, or nothing at all. */
function rack(off: boolean | undefined, mixerView = 'full'): void {
  act(() => {
    useArrangement.setState({
      view: {
        tracks: [{ id: KICK, locked: false }],
        settings:
          off === undefined
            ? { snap: 'adaptive', mixerView }
            : { snap: 'adaptive', mixerView, masterEffectsOff: off },
      } as never,
    });
  });
  render(<MixerRack />);
  act(() => {
    useMixer.setState({ strips: RACK, loaded: true });
    useAudioStatus.setState({ status: { inputChannels: 2 } as never });
    usePreferences.getState().update({ mixerKnobs: true, mixerMeters: 'both' });
  });
}

const key = (): HTMLElement => screen.getByTestId('master-effects-key');
const master = (): HTMLElement => screen.getByTestId(`strip-${String(MASTER)}`);

/** The edits the page sent through the project's own door. */
const edits = (): unknown[] =>
  callBackend.mock.calls
    .filter(([command]) => command === 'arrangement_edit')
    .map(([, args]) => (args as { edit: unknown }).edit);

beforeEach(() => {
  callBackend.mockClear();
  resetMixerForTest();
  resetMetersForTest();
  resetPreferencesForTest();
});

afterEach(() => {
  act(() => {
    useArrangement.setState({ view: null } as never);
  });
});

describe("the master's effects key", () => {
  it('is on the master strip alone', () => {
    rack(false);
    expect(screen.getAllByTestId('master-effects-key')).toHaveLength(1);
    expect(master().contains(key())).toBe(true);
    expect(screen.getByTestId('strip-1').querySelector('[data-testid="strip-effects"]')).toBeNull();
  });

  it('is lit while the effects play, and says nothing more', () => {
    rack(false);
    expect(key().getAttribute('aria-pressed')).toBe('true');
    expect(screen.queryByTestId('master-effects-badge')).toBeNull();
    expect(master().getAttribute('data-effects')).toBeNull();
  });

  it('a project that has never held them off plays them', () => {
    // ⛔ A `.wavelyne` from before the key holds no such setting at all.
    rack(undefined);
    expect(key().getAttribute('aria-pressed')).toBe('true');
    expect(screen.queryByTestId('master-effects-badge')).toBeNull();
  });

  it('held off: unlit, with words beside it, and the strip says so for its knob', () => {
    rack(true);
    expect(key().getAttribute('aria-pressed')).toBe('false');
    const badge = screen.getByTestId('master-effects-badge');
    expect(badge.textContent).toBe('Effects off');
    // ⚠ Words for a screen reader too, and what it means for an export.
    expect(badge.getAttribute('role')).toBe('status');
    expect(badge.getAttribute('title')).toMatch(/export/i);
    expect(master().getAttribute('data-effects')).toBe('off');
  });

  it('pressed while playing, asks the project to hold them off: one edit, nothing else', async () => {
    rack(false);
    fireEvent.click(key());
    await waitFor(() => {
      expect(edits()).toEqual([{ do: 'setMasterEffects', on: false }]);
    });
    // ⛔ No device's switch, no knob, no other command: the one setting.
    const others = callBackend.mock.calls
      .map(([command]) => command)
      .filter((command) => /device_|mixer_set|strip/.test(command));
    expect(others).toEqual([]);
  });

  it('pressed while held off, asks for them back', async () => {
    rack(true);
    fireEvent.click(key());
    await waitFor(() => {
      expect(edits()).toEqual([{ do: 'setMasterEffects', on: true }]);
    });
  });

  it('is there in the simple view too: held off must never be out of sight', () => {
    rack(true, 'simple');
    expect(key().getAttribute('aria-pressed')).toBe('false');
    expect(screen.getByTestId('master-effects-badge')).not.toBeNull();
  });

  it("the held master's Granular knob is still there to turn", () => {
    rack(true);
    const knob = screen.getByTestId(`strip-granular-${String(MASTER)}`);
    expect(knob).not.toBeNull();
    expect(knob.closest('[disabled]')).toBeNull();
  });
});

describe("the held master's look", () => {
  const css = readFileSync(join(__dirname, '..', '..', 'styles', 'layout.css'), 'utf8');

  it('draws the knobs at rest only on a strip that says its effects are off', () => {
    const rule = /\.wavelyne-strip\[data-effects='off'\] \.wavelyne-strip-fx\s*\{([^}]*)\}/.exec(
      css,
    );
    expect(rule, 'the held look has no rule').not.toBeNull();
    expect(rule?.[1]).toMatch(/opacity:\s*0\.\d+/);
  });

  it('says held off in words whose colour is the text, not a colour that means something', () => {
    const rule = /\.wavelyne-strip-effects-badge\s*\{([^}]*)\}/.exec(css);
    expect(rule, 'the badge has no rule').not.toBeNull();
    expect(rule?.[1]).toMatch(/color:\s*var\(--color-text\)/);
  });
});
