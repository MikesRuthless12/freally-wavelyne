/**
 * ⛔⛔ **A CAMERA TURNING ON MUST NOT RE-MOUNT EVERYBODY'S VOICE.**
 *
 * ▶ `Tiles` returned a fragment of `<audio>`s while nobody had a camera on and
 * a `<section>` holding the same `<audio>`s once somebody did. A different root
 * type is a different tree to React, so every voice element in the room was
 * torn down and rebuilt — `srcObject` cleared, `play()` re-asked — each time
 * anybody pressed Camera. ⚠ On an engine that refuses `play()` without a fresh
 * gesture, that is a room that goes silent because somebody turned a camera on.
 *
 * ⚠ Asserted on DOM node IDENTITY: "an audio element exists afterwards" would
 * be true of the remounting version too.
 */

import { act, render, screen } from '@testing-library/react';
import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import { useRoom } from '../../state/room';
import type { Member } from '../../state/room';
import { Tiles } from './Tiles';

const members: Member[] = [
  { id: 'peer-a', handle: 'Ada', colour: 1, link: 'open' },
  { id: 'peer-b', handle: 'Kai', colour: 2, link: 'open' },
];

/** ⚠ jsdom has no WebRTC: a track is only ever an identity here. */
const track = (name: string) => ({ id: name }) as unknown as MediaStreamTrack;

beforeAll(() => {
  // ⚠ jsdom has no `MediaStream` and no media playback.
  vi.stubGlobal(
    'MediaStream',
    class {
      constructor(readonly tracks: MediaStreamTrack[]) {}
    },
  );
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockImplementation(() => Promise.resolve());
});

afterAll(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

afterEach(() => {
  act(() => {
    useRoom.setState({ media: new Map() });
  });
});

describe('the room tiles', () => {
  it('⛔⛔ keeps the same <audio> element when somebody turns a camera on', () => {
    const voice = track('voice-a');
    act(() => {
      useRoom.setState({
        media: new Map([['peer-a', { voice, camera: null, screen: null }]]),
      });
    });
    render(<Tiles members={members} />);
    const before = screen.getByTestId('room-voice-peer-a');
    expect(screen.queryByTestId('room-tiles')).toBeNull();

    act(() => {
      useRoom.setState({
        media: new Map([
          ['peer-a', { voice, camera: null, screen: null }],
          ['peer-b', { voice: null, camera: track('camera-b'), screen: null }],
        ]),
      });
    });
    // ⚠ The camera really did arrive — otherwise "the same node" is true of a
    // render in which nothing changed.
    expect(screen.getByTestId('room-camera-peer-b')).toBeTruthy();
    expect(screen.getByTestId('room-voice-peer-a')).toBe(before);

    act(() => {
      useRoom.setState({
        media: new Map([['peer-a', { voice, camera: null, screen: null }]]),
      });
    });
    // ⛔ And back again, when the camera goes off.
    expect(screen.queryByTestId('room-camera-peer-b')).toBeNull();
    expect(screen.getByTestId('room-voice-peer-a')).toBe(before);
  });
});
