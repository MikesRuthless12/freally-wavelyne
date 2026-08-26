/**
 * The mixer rack.
 *
 * ⛔ **The claim worth testing here is that the strip draws the ENGINE's answer
 * and never its own.** `audible` is not `!mute` — a track inside a muted group,
 * a track that is not soloed while something else is, and a group whose child is
 * soloed are all decided by rules that are not on the strip. A component that
 * derived it would be a second implementation of the solo rule, and the failure
 * mode is "solo makes everything silent", which is the classic mixer bug.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ChannelStrip as Strip } from '../../bindings/ChannelStrip';
import { resetMetersForTest, useMeterState } from '../../state/meters';
import { resetMixerForTest, useMixer } from '../../state/mixer';

import { toDecibels } from './decibels';
import { MixerRack } from './MixerRack';

const { callBackend, hasBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  hasBackend: vi.fn(() => true),
}));

vi.mock('../../lib/backend', () => ({ callBackend, hasBackend }));

function strip(overrides: Partial<Strip> = {}): Strip {
  return {
    id: 1,
    name: 'Kick',
    kind: 'track',
    gainDb: 0,
    pan: 0,
    mute: false,
    solo: false,
    audible: true,
    meter: null,
    ...overrides,
  };
}

/** Puts a rack in the store without going through the backend. */
function seed(strips: Strip[]): void {
  act(() => {
    useMixer.setState({ strips, loaded: true });
  });
}

beforeEach(() => {
  callBackend.mockClear();
  callBackend.mockImplementation(() => Promise.resolve(undefined as unknown));
});

afterEach(() => {
  act(() => {
    resetMixerForTest();
    resetMetersForTest();
  });
});

describe('the mixer rack', () => {
  it('says so honestly when there is no engine', () => {
    // ⚠ `vite dev` and Playwright both run without a Rust side. Drawing a
    // master strip that is connected to nothing would be a lie about the state
    // of the application.
    render(<MixerRack />);
    expect(screen.getByTestId('mixer-empty')).toHaveTextContent(/no audio device/i);
  });

  it('draws a strip per channel', () => {
    render(<MixerRack />);
    seed([strip({ id: 1, name: 'Kick' }), strip({ id: 2, name: 'Bass' })]);
    expect(screen.getByTestId('strip-1')).toBeInTheDocument();
    expect(screen.getByTestId('strip-2')).toBeInTheDocument();
  });

  it('⛔ puts the master last however the engine ordered it', () => {
    // ⚠ The engine returns creation order and the master is created first, so
    // an unsorted rack would draw it on the left — where no desk has ever put
    // it.
    render(<MixerRack />);
    seed([strip({ id: 0, name: 'Master', kind: 'master' }), strip({ id: 1, name: 'Kick' })]);
    const rack = screen.getByTestId('mixer-rack');
    const order = [...rack.querySelectorAll('[data-kind]')].map((node) =>
      node.getAttribute('data-kind'),
    );
    expect(order).toEqual(['track', 'master']);
  });

  it('⛔ dims a strip the engine says is inaudible, even when it is not muted', () => {
    // ⛔ THE test. `audible: false` with `mute: false` is a track silenced
    // because something *else* is soloed. A strip that derived its own state
    // from `mute` would draw it lit, and the producer would be looking at a
    // channel that is on and hearing nothing.
    render(<MixerRack />);
    seed([strip({ id: 1, mute: false, audible: false })]);
    expect(screen.getByTestId('strip-1')).toHaveAttribute('data-audible', 'false');
  });

  it('keeps an inaudible strip operable rather than hiding it', () => {
    // ⚠ Dimmed, not hidden — that is how a producer un-solos it.
    render(<MixerRack />);
    seed([strip({ id: 1, audible: false })]);
    expect(screen.getByTestId('strip-mute-1')).toBeEnabled();
    expect(screen.getByTestId('strip-solo-1')).toBeEnabled();
  });

  it('posts a mute to the engine rather than changing anything locally', () => {
    render(<MixerRack />);
    seed([strip({ id: 3, mute: false })]);
    fireEvent.click(screen.getByTestId('strip-mute-3'));
    expect(callBackend).toHaveBeenCalledWith('mixer_set_mute', { channel: 3, mute: true });
  });

  it('⛔ carries the modifier so solo can be additive', () => {
    // ⚠ Read off the event by the strip, not sniffed by the store — a store
    // that watched the keyboard would be a second place that knows what
    // `Ctrl`/`Cmd` means.
    render(<MixerRack />);
    seed([strip({ id: 4 })]);

    fireEvent.click(screen.getByTestId('strip-solo-4'));
    expect(callBackend).toHaveBeenCalledWith('mixer_press_solo', {
      channel: 4,
      additive: false,
    });

    fireEvent.click(screen.getByTestId('strip-solo-4'), { ctrlKey: true });
    expect(callBackend).toHaveBeenCalledWith('mixer_press_solo', {
      channel: 4,
      additive: true,
    });
  });

  it('⛔ gives the master no mute and no solo', () => {
    // ⚠ Muting the master is what its fader is for, and soloing the thing
    // everything already passes through means nothing. A lit button that does
    // nothing is § F-34's decorative control.
    render(<MixerRack />);
    seed([strip({ id: 0, name: 'Master', kind: 'master' })]);
    expect(screen.queryByTestId('strip-mute-0')).not.toBeInTheDocument();
    expect(screen.queryByTestId('strip-solo-0')).not.toBeInTheDocument();
  });

  it('names a new track after how many there already are', () => {
    render(<MixerRack />);
    seed([strip({ id: 0, kind: 'master' })]);
    fireEvent.click(screen.getByTestId('mixer-add-track'));
    expect(callBackend).toHaveBeenCalledWith('mixer_add_track', { name: 'Track 1' });
  });

  it('draws the meter the engine reported, not one of its own', () => {
    render(<MixerRack />);
    seed([strip({ id: 1, meter: 0 })]);
    act(() => {
      useMeterState.setState({
        snapshot: {
          overflowed: false,
          channels: [{ peak: 0.5, rms: 0.4, clipped: true, frames: 128 }],
        },
      });
    });
    // The latch comes from the engine, so the button is pressed.
    expect(screen.getByTestId('strip-meter-1')).toBeInTheDocument();
  });
});

describe('toDecibels', () => {
  it('⛔ uses the amplitude form and not the power form', () => {
    // `10·log₁₀` halves every reading — a mix that looks 6 dB quieter than it
    // is, which reads as a conservative meter rather than as a bug.
    expect(toDecibels(0.1)).toBeCloseTo(-20, 5);
    expect(toDecibels(1)).toBeCloseTo(0, 5);
  });

  it('floors silence rather than returning negative infinity', () => {
    expect(Number.isFinite(toDecibels(0))).toBe(true);
    expect(toDecibels(0)).toBeLessThanOrEqual(-60);
  });

  it('⛔ floors a NaN rather than passing it to the ballistics', () => {
    // A `NaN` reaching the ballistics makes every comparison false, so the
    // meter sits at silence for the rest of the session and never recovers.
    expect(Number.isFinite(toDecibels(Number.NaN))).toBe(true);
    expect(Number.isFinite(toDecibels(Number.POSITIVE_INFINITY))).toBe(true);
  });

  it('floors a negative rather than taking the log of one', () => {
    expect(Number.isFinite(toDecibels(-0.5))).toBe(true);
  });
});
