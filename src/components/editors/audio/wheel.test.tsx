/**
 * ⛔⛔ **A WHEEL OVER THE WAVEFORM IS THE WAVEFORM'S** — M3's closeout
 * (2026-10-31), the timeline's and the piano roll's lesson carried to the
 * audio clip editor.
 *
 * ▶ The waveform moved along its clip on the wheel and never stopped the
 * native scroll, so in an editor taller than its region every notch also
 * scrolled the region under it. ⚠ React's `onWheel` is passive, so nothing it
 * does can stop the page — see `lib/useWheel.ts`.
 */

import { act, createEvent, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

vi.mock('../../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
}));

vi.mock('../../../state/arrangement', () => ({
  peaksFor: vi.fn(() => Promise.resolve(undefined)),
  edit: vi.fn(() => Promise.resolve(true)),
  SUBTICKS_PER_TICK: 16,
}));

const { AudioClipEditor } = await import('./AudioClipEditor');
const { resetAudioEditorForTest, useAudioEditor } = await import('../../../state/audioEditor');

/** One open clip, at the session's own rate. */
function open(): HTMLElement {
  act(() => {
    useAudioEditor.setState({
      view: {
        clip: 'clip-1',
        sourceId: 'take-1',
        name: 'Vocal 3',
        lengthTicks: 3840,
        startTick: 0,
        looping: false,
        clipFrames: 96_000,
        sourceStartFrame: 0,
        contentOffsetTicks: 0,
        sourceFrames: 96_000,
        sourceRate: 48_000,
        sessionRate: 48_000,
        ppq: 960,
        fadeInTicks: 0,
        fadeOutTicks: 0,
        gainDb: 0,
        reversed: false,
        normalized: false,
        gainPoints: [],
        dcOffset: 0,
        stretch: 'off',
        warpBars: 0,
        canRepitch: true,
        pitchMoves: [],
      },
      problem: undefined,
    });
  });
  render(<AudioClipEditor />);
  return screen.getByTestId('audio-editor-canvas');
}

/** A cancelable wheel on the waveform; whether the page's own scroll was stopped. */
function wheel(surface: HTMLElement, init: WheelEventInit): boolean {
  const event = createEvent.wheel(surface, { ...init, cancelable: true });
  fireEvent(surface, event);
  return event.defaultPrevented;
}

beforeEach(() => {
  resetAudioEditorForTest();
});

describe('⛔ the wheel over the waveform', () => {
  it('⛔ stops the native scroll, so the editor region never moves under it', () => {
    const surface = open();
    expect(wheel(surface, { deltaY: 120 }), 'the editor region scrolled with the waveform').toBe(
      true,
    );
  });

  it('⛔ and sideways, and on a zoom', () => {
    const surface = open();
    expect(wheel(surface, { deltaX: 120, deltaY: 0 }), 'a sideways scroll leaked').toBe(true);
    expect(wheel(surface, { deltaY: -120, ctrlKey: true }), 'a zoom leaked').toBe(true);
  });

  it('⚠ still moves along the clip, as it always did', () => {
    const surface = open();
    act(() => {
      useAudioEditor.setState({ scrollTicks: 0 });
    });
    wheel(surface, { deltaY: -120, ctrlKey: true });
    wheel(surface, { deltaX: 120, deltaY: 0 });
    expect(useAudioEditor.getState().scrollTicks).toBeGreaterThan(0);
  });
});
