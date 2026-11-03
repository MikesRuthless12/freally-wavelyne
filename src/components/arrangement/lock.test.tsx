/**
 * ⛔⛔ **THE TRACK'S LOCK, IN THE HEADER AND ON THE MIXER STRIP** — TASK-393A
 * (owner, 2026-11-02: *"the tray's chip, the track's header and the mixer show
 * the same lock"*).
 *
 * ▶ Three claims, each against what a producer presses:
 *
 *   1. The header and the strip draw the track row's `locked` as a pressed
 *      toggle — the one truth the tray's chip draws too — and a press sends
 *      the arrangement's one door, `setTrackLocked`, the other way.
 *   2. Only a track that holds notes or clips has one: a bus and the master
 *      have nothing to lock.
 *   3. It is a strip button with `aria-pressed`, so it wears the toggles' look
 *      (gray, white under the pointer, Freally green on) that
 *      `styles/toggles.test.ts` pins — and its label names the track.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import type { ChannelStrip as Strip } from '../../bindings/ChannelStrip';
import type { SeamState } from '../../bindings/SeamState';
import { absorb, resetSeamForTest } from '../../state/seam';
import { ChannelStripView } from '../mixer/ChannelStrip';

import { TrackHeader } from './TrackHeader';

const { setTrackLocked } = vi.hoisted(() => ({
  setTrackLocked: vi.fn((_track: string, _locked: boolean) => Promise.resolve(true)),
}));

vi.mock('../../state/arrangement', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  setTrackLocked,
}));

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

/** ⚠ Real UUIDs: Rust parses these and refuses anything that is not one. */
const BASS = '11111111-1111-4111-8111-111111111111';
const BUS = '22222222-2222-4222-8222-222222222222';

function row(overrides: Partial<ArrangementTrack> = {}): ArrangementTrack {
  return {
    id: BASS,
    kind: 'midi',
    name: 'Bass',
    color: 0x00c8_5a5a,
    height: 96,
    parentId: null,
    depth: 0,
    muted: false,
    soloed: false,
    armed: false,
    monitor: false,
    frozen: false,
    hasGenerator: true,
    clipCount: 1,
    drumKit: false,
    comp: [],
    locked: false,
    ...overrides,
  };
}

function strip(overrides: Partial<Strip> = {}): Strip {
  return {
    id: 1,
    trackId: BASS,
    parentId: null,
    name: 'Bass',
    kind: 'midi',
    gainDb: 0,
    pan: 0,
    mute: false,
    solo: false,
    audible: true,
    meter: null,
    input: null,
    monitor: false,
    armed: false,
    notesFrom: null,
    ...overrides,
  };
}

/** ⚠ What every seam answer carries: the arrangement's rows beside the rack. */
function seamWith(tracks: ArrangementTrack[], serial: number): SeamState {
  return {
    serial,
    summary: {},
    mixer: { strips: [] },
    arrangement: {
      tracks,
      lengthTicks: 0,
      contentEndTicks: 0,
      maxLengthTicks: 0,
      maxLengthMinutes: 120,
      ppq: 960,
      tempoMap: [],
      timeSigMap: [],
      loopSpan: { start: 0, end: 0, enabled: false },
      markers: [],
      settings: { snap: 'bar', metronome: false, seed: 0 },
      lengthSeconds: 0,
    },
  } as unknown as SeamState;
}

beforeEach(() => {
  setTrackLocked.mockClear();
  resetSeamForTest();
});

describe('the track lock in the header', () => {
  it('⛔ draws the lock the row carries, and a press locks the track', () => {
    render(<TrackHeader track={row()} />);
    const lock = screen.getByTestId(`track-lock-${BASS}`);
    expect(lock.getAttribute('aria-pressed')).toBe('false');
    expect(lock.className).toContain('wavelyne-strip-button');
    expect(lock.getAttribute('aria-label')).toContain('Bass');

    fireEvent.click(lock);
    expect(setTrackLocked).toHaveBeenCalledWith(BASS, true);
  });

  it('⛔ a locked track draws pressed, and a press unlocks it', () => {
    render(<TrackHeader track={row({ locked: true })} />);
    const lock = screen.getByTestId(`track-lock-${BASS}`);
    expect(lock.getAttribute('aria-pressed')).toBe('true');
    fireEvent.click(lock);
    expect(setTrackLocked).toHaveBeenCalledWith(BASS, false);
  });

  it('⚠ a short row still shows its lock — the name line keeps it', () => {
    render(<TrackHeader track={row({ height: 40, locked: true })} />);
    expect(screen.getByTestId(`track-lock-${BASS}`).getAttribute('aria-pressed')).toBe('true');
  });

  it('⚠ a bus has no lock: it holds no notes and no clips', () => {
    render(<TrackHeader track={row({ id: BUS, kind: 'group', name: 'Bus' })} />);
    expect(screen.queryByTestId(`track-lock-${BUS}`)).toBeNull();
  });
});

describe('the track lock on the mixer strip', () => {
  it('⛔ draws the SAME lock the header does — the track row’s — and a press locks it', () => {
    absorb(seamWith([row({ locked: false })], 1));
    const { unmount } = render(<ChannelStripView strip={strip()} />);
    const lock = screen.getByTestId('strip-lock-1');
    expect(lock.getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(lock);
    expect(setTrackLocked).toHaveBeenCalledWith(BASS, true);
    unmount();

    absorb(seamWith([row({ locked: true })], 2));
    render(<ChannelStripView strip={strip()} />);
    expect(screen.getByTestId('strip-lock-1').getAttribute('aria-pressed')).toBe('true');
  });

  it('⚠ the master and a bus have no lock', () => {
    render(
      <>
        <ChannelStripView strip={strip({ id: 2, trackId: null, kind: 'master', name: 'Master' })} />
        <ChannelStripView strip={strip({ id: 3, trackId: BUS, kind: 'group', name: 'Bus' })} />
      </>,
    );
    expect(screen.queryByTestId('strip-lock-2')).toBeNull();
    expect(screen.queryByTestId('strip-lock-3')).toBeNull();
  });
});
