/**
 * One track selection, across every surface that has one.
 *
 * ⛔ **Owner's requirement, 2026-08-26:** *"ensure that whatever track you
 * select in the mixer is the track selected in the arrangement view and vice
 * versa, so that way you are working on the right track listing at all times,
 * and if you go to record you don't record into a track you didn't expect to
 * record into."*
 *
 * ⚠ **The claim is a SEAM claim, so the test has to be one.** Both components
 * reading `useMixer.selected` is easy to assert one at a time and proves
 * nothing about the pair: a future change that gave the arrangement its own
 * `selected` would leave both single-surface tests green and the product with
 * two answers to *which track am I working on*. So each case here drives **one**
 * surface and asserts on **the other** — which is the only shape that can fail
 * when they come apart.
 *
 * ⛔ **And selection is not arming.** What a take records into is the *armed*
 * track, and the two are deliberately different controls: collapsing them is
 * how a producer tracking a loud source in a small room gets feedback the
 * instant they click a strip. So the last cases are about the transport saying
 * which track it would capture into, out loud, before Record is pressed.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../i18n';

import type { ArrangementTrack } from '../bindings/ArrangementTrack';
import type { ChannelStrip as Strip } from '../bindings/ChannelStrip';
import { TrackHeader } from '../components/arrangement/TrackHeader';
import { MixerRack } from '../components/mixer/MixerRack';
import { TransportBar } from '../components/transport/TransportBar';

import { resetMixerForTest, selectStrip, useMixer } from './mixer';

const { callBackend, hasBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  hasBackend: vi.fn(() => true),
}));

vi.mock('../lib/backend', () => ({
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend,
  callBackendResult: (command: string, args?: Record<string, unknown>) =>
    callBackend(command, args).then((value) => ({ value })),
  hasBackend,
}));

/** ⚠ Real UUIDs: Rust parses these and refuses anything that is not one. */
const KICK = '11111111-1111-4111-8111-111111111111';
const BASS = '22222222-2222-4222-8222-222222222222';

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
    armed: false,
    monitor: false,
    input: null,
    notesFrom: null,
    meter: 0,
    ...overrides,
  };
}

function track(overrides: Partial<ArrangementTrack> = {}): ArrangementTrack {
  return {
    id: KICK,
    kind: 'audio',
    name: 'Kick',
    color: 0x00c8_5a5a,
    height: 96,
    parentId: null,
    depth: 0,
    muted: false,
    soloed: false,
    armed: false,
    monitor: false,
    frozen: false,
    hasGenerator: false,
    clipCount: 0,
    drumKit: false,
    comp: [],
    ...overrides,
  };
}

/**
 * Both surfaces, in one document, reading whatever the seam holds.
 *
 * ⚠ `await act` after the render: both components ask the backend for their
 * state in an effect, and a promise that settles after the test has finished is
 * a React warning on every case in this file.
 */
async function bothSurfaces(): Promise<void> {
  render(
    <>
      <MixerRack />
      <TrackHeader track={track()} />
      <TrackHeader track={track({ id: BASS, name: 'Bass' })} />
    </>,
  );
  await act(async () => {
    await Promise.resolve();
  });
  act(() => {
    useMixer.setState({
      loaded: true,
      strips: [
        strip({ id: 1, trackId: KICK, name: 'Kick' }),
        strip({ id: 2, trackId: BASS, name: 'Bass' }),
      ],
    });
  });
}

beforeEach(() => {
  act(() => {
    resetMixerForTest();
  });
  callBackend.mockClear();
});

afterEach(() => {
  act(() => {
    resetMixerForTest();
  });
});

describe('the track selection', () => {
  it('⛔ a strip clicked in the mixer is the track selected in the arrangement', async () => {
    await bothSurfaces();

    act(() => {
      fireEvent.pointerDown(screen.getByTestId('strip-2'), { button: 0, clientX: 0, clientY: 0 });
    });

    expect(screen.getByTestId(`track-header-${BASS}`)).toHaveAttribute('data-selected', 'true');
    expect(screen.getByTestId(`track-header-${KICK}`)).toHaveAttribute('data-selected', 'false');
  });

  it('⛔ a header clicked in the arrangement is the strip selected in the mixer', async () => {
    await bothSurfaces();

    act(() => {
      fireEvent.pointerDown(screen.getByTestId(`track-header-${BASS}`), {
        button: 0,
        clientX: 0,
        clientY: 0,
      });
    });

    expect(screen.getByTestId('strip-2')).toHaveAttribute('data-selected', 'true');
    expect(screen.getByTestId('strip-1')).toHaveAttribute('data-selected', 'false');
  });

  it('⚠ selecting one track deselects the other, so there is never a second answer', async () => {
    await bothSurfaces();

    act(() => {
      fireEvent.pointerDown(screen.getByTestId('strip-1'), { button: 0, clientX: 0, clientY: 0 });
    });
    act(() => {
      fireEvent.pointerDown(screen.getByTestId(`track-header-${BASS}`), {
        button: 0,
        clientX: 0,
        clientY: 0,
      });
    });

    const selected = [
      screen.getByTestId('strip-1'),
      screen.getByTestId('strip-2'),
      screen.getByTestId(`track-header-${KICK}`),
      screen.getByTestId(`track-header-${BASS}`),
    ].filter((element) => element.getAttribute('data-selected') === 'true');

    expect(selected).toHaveLength(2);
    expect(useMixer.getState().selected).toBe(BASS);
  });

  it('⚠ clicking the master clears the selection on both surfaces', async () => {
    // ⚠ The master has no track, so there is always a way to make Delete do
    // nothing without reaching for the keyboard — and the arrangement has to
    // agree that nothing is selected.
    render(
      <>
        <MixerRack />
        <TrackHeader track={track()} />
      </>,
    );
    await act(async () => {
      await Promise.resolve();
    });
    act(() => {
      useMixer.setState({
        loaded: true,
        selected: KICK,
        strips: [
          strip({ id: 1, trackId: KICK, name: 'Kick' }),
          strip({ id: 0, trackId: null, name: 'Master', kind: 'master' }),
        ],
      });
    });

    act(() => {
      fireEvent.pointerDown(screen.getByTestId('strip-0'), { button: 0, clientX: 0, clientY: 0 });
    });

    expect(useMixer.getState().selected).toBeNull();
    expect(screen.getByTestId(`track-header-${KICK}`)).toHaveAttribute('data-selected', 'false');
  });
});

describe('what Record would capture', () => {
  it('⛔ names the armed track, so a take cannot land somewhere unexpected', async () => {
    // ⛔ Owner's requirement. The armed track is what decides where the audio
    // goes, and until now nothing said which one it was.
    render(<TransportBar />);
    await act(async () => {
      await Promise.resolve();
    });
    act(() => {
      useMixer.setState({
        loaded: true,
        strips: [
          strip({ id: 1, trackId: KICK, name: 'Kick' }),
          strip({ id: 2, trackId: BASS, name: 'Bass', armed: true }),
        ],
      });
    });

    expect(screen.getByTestId('transport-armed')).toHaveTextContent('Bass');
  });

  it('⛔ says so when nothing is armed, rather than saying nothing', async () => {
    // ⚠ A readout that is only there when something is armed is one a producer
    // does not think to look for when nothing is.
    render(<TransportBar />);
    await act(async () => {
      await Promise.resolve();
    });
    act(() => {
      useMixer.setState({ loaded: true, strips: [strip({ id: 1, trackId: KICK, name: 'Kick' })] });
    });

    const armed = screen.getByTestId('transport-armed');
    expect(armed).toHaveAttribute('data-armed', 'false');
    expect(armed.textContent?.trim()).not.toBe('');
  });

  it('⛔ follows the ENGINE, not the selection', async () => {
    // ⛔ Arming and selecting are different acts on purpose: collapsing them is
    // how a producer tracking a loud source in a small room gets feedback the
    // instant they click a strip. So selecting Kick must not change what a take
    // would record into.
    render(<TransportBar />);
    await act(async () => {
      await Promise.resolve();
    });
    act(() => {
      useMixer.setState({
        loaded: true,
        strips: [
          strip({ id: 1, trackId: KICK, name: 'Kick' }),
          strip({ id: 2, trackId: BASS, name: 'Bass', armed: true }),
        ],
      });
      selectStrip(KICK);
    });

    expect(screen.getByTestId('transport-armed')).toHaveTextContent('Bass');
  });
});
