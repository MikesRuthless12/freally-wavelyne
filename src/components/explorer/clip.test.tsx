/**
 * TASK-093 — a `.mid` draws as a clip, and the playhead sits over the note.
 *
 * ⛔⛔ **THE PLAYHEAD RULE WAS BROKEN IN THIS FILE'S OWN PRODUCT WHEN IT WAS
 * WRITTEN.** TASK-093 records that Freally MIDI Master got it wrong twice —
 * *"once by drawing to the bar line and once by rendering a longer buffer than
 * the clip"* — and **the second one was live in `PreviewPlayer` until this
 * task**: `progress` divided by `state.frames`, which for a `.mid` is the
 * rendered buffer **including its two-second release tail**. The playhead
 * reached four fifths of the way as the final note ended and then crawled
 * through the decay.
 *
 * ⚠ **Both bugs are one mistake in two coats: a position divided by the wrong
 * length.** So both gates are about which number is the divisor.
 *
 * ⚠ **The bar-line half is Rust** — `midi_preview::the_clip_is_as_long_as_the_
 * music_not_as_long_as_the_bar` — because it is a claim about reading a file.
 * This half is about what the strip does with the answer.
 */

import { render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { PreviewPlayer } from './PreviewPlayer';
import type { MidiShape } from '../../bindings/MidiShape';
import type { PreviewState } from '../../bindings/PreviewState';
import { resetPreviewForTest, usePreview } from '../../state/preview';

vi.mock('../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve(undefined)),
}));

const { callBackend } = await import('../../lib/backend');

/**
 * ⚠ **The numbers are the bug, so they are chosen to expose it.** Half a second
 * of music rendered into a two-and-a-half-second buffer: the ratio the release
 * tail actually produces for a short clip, and the one that made the playhead
 * read 20 % where it should read 100 %.
 */
const MUSIC_SECONDS = 0.5;
const BUFFER_SECONDS = 2.5;
const RATE = 48_000;

const CLIP: MidiShape = {
  notes: [
    { at: 0, width: 0.5, row: 0.25, velocity: 0.8 },
    { at: 0.5, width: 0.5, row: 0.75, velocity: 0.5 },
  ],
  seconds: MUSIC_SECONDS,
  lowKey: 60,
  highKey: 67,
};

function state(over: Partial<PreviewState> = {}): PreviewState {
  return {
    playing: false,
    looping: false,
    reverse: false,
    position: 0,
    // ⛔ The BUFFER, tail and all — which is what the engine actually holds.
    frames: BUFFER_SECONDS * RATE,
    sampleRate: RATE,
    generation: 1,
    ...over,
  };
}

/** A `.mid` loaded, at `seconds` into its music. */
function atSecond(seconds: number): void {
  usePreview.setState({
    state: state({ position: seconds * RATE, playing: true }),
    shape: { low: [], high: [], rms: [], seconds: 0 },
    loaded: { label: 'groove.mid', kind: 'midi', music: MUSIC_SECONDS, clip: CLIP },
    refusal: null,
  });
}

beforeEach(() => {
  resetPreviewForTest();
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackend).mockResolvedValue(undefined);
});

describe('a .mid draws as a CLIP, not as a waveform', () => {
  it('⛔ draws one rectangle per note', () => {
    atSecond(0);
    render(<PreviewPlayer />);

    const clip = screen.getByTestId('preview-clip');
    expect(clip.querySelectorAll('rect')).toHaveLength(CLIP.notes.length);
  });

  it('⛔ draws NO waveform for a .mid', () => {
    // ⚠ The waveform of the render is a picture of the piano, not of the music.
    // Two bars of block chords and two bars of a busy hi-hat line have nearly
    // the same envelope and completely different clips.
    atSecond(0);
    render(<PreviewPlayer />);

    expect(screen.queryByTestId('preview-clip')).toBeTruthy();
    expect(document.querySelector('.wavelyne-preview-outline')).toBeNull();
  });

  it('a higher note draws HIGHER, so the strip reads like a piano roll', () => {
    // ⚠ `row` is 0 at the bottom; an SVG's y is 0 at the top. The flip happens
    // once, in the strip. If it were missed, the clip would be upside down and
    // every other assertion here would still pass.
    atSecond(0);
    render(<PreviewPlayer />);

    const rects = Array.from(screen.getByTestId('preview-clip').querySelectorAll('rect'));
    const [low, high] = rects.map((rect) => Number(rect.getAttribute('y')));
    expect(high).toBeLessThan(low ?? 0);
  });

  it('velocity reaches the drawing', () => {
    atSecond(0);
    render(<PreviewPlayer />);

    const rects = Array.from(screen.getByTestId('preview-clip').querySelectorAll('rect'));
    const opacities = rects.map((rect) => Number(rect.getAttribute('opacity')));
    expect(opacities[0]).not.toBe(opacities[1]);
  });

  it('still gets a playhead and a played region — a clip is not a lesser strip', () => {
    atSecond(0);
    render(<PreviewPlayer />);

    expect(screen.getByTestId('preview-head')).toBeTruthy();
    expect(screen.getByTestId('preview-played-region')).toBeTruthy();
  });
});

describe('⛔⛔ the playhead divides by the MUSIC, not by the rendered buffer', () => {
  /** The `--preview-progress` the strip was given, as a number 0…100. */
  const drawnPercent = (): number => {
    const strip = screen.getByTestId('preview-wave');
    const raw = strip.style.getPropertyValue('--preview-progress');
    return Number.parseFloat(raw.replace('%', ''));
  };

  it('⛔⛔ is at 100 % when the LAST NOTE ends, not at 20 %', () => {
    // ▶ **This is the recorded bug, as a number.** 0.5 s of music in a 2.5 s
    // buffer: dividing by the buffer puts the playhead at 20 % exactly when the
    // producer hears the clip finish.
    atSecond(MUSIC_SECONDS);
    render(<PreviewPlayer />);

    expect(drawnPercent()).toBeCloseTo(100, 1);
  });

  it('is halfway through the clip at half of the MUSIC', () => {
    atSecond(MUSIC_SECONDS / 2);
    render(<PreviewPlayer />);

    expect(drawnPercent()).toBeCloseTo(50, 1);
  });

  it('⛔ does not run past the end while the tail rings', () => {
    // ⚠ The buffer keeps playing after the music ends — a piano's last chord
    // rings. The playhead has arrived and stays arrived; it must not walk off
    // the right-hand edge.
    atSecond(BUFFER_SECONDS);
    render(<PreviewPlayer />);

    expect(drawnPercent()).toBeLessThanOrEqual(100);
    expect(drawnPercent()).toBeCloseTo(100, 1);
  });

  it('⛔ the READOUT says the music’s length too, not the buffer’s', () => {
    // ⚠ Same divisor, same reason. A clip that says `0:00 / 0:02` when it is
    // half a second long is the bar-line bug in text.
    atSecond(0);
    render(<PreviewPlayer />);

    const time = screen.getByTestId('preview-time').textContent ?? '';
    expect(time).toContain('0.5');
    expect(time).not.toContain('2.5');
  });
});

describe('an audio file is unaffected by any of this', () => {
  it('a .wav still divides by its own frames', () => {
    // ⚠ **The regression this could have caused.** A `.wav` has no `music`, so
    // the fallback must still be the buffer — for audio the two are the same
    // length, and there is no tail.
    usePreview.setState({
      state: state({ position: 1.25 * RATE, playing: true }),
      shape: { low: [-0.5, -0.4], high: [0.5, 0.4], rms: [], seconds: BUFFER_SECONDS },
      loaded: { label: 'kick.wav', kind: 'file' },
      refusal: null,
    });
    render(<PreviewPlayer />);

    const strip = screen.getByTestId('preview-wave');
    const raw = strip.style.getPropertyValue('--preview-progress');
    expect(Number.parseFloat(raw.replace('%', ''))).toBeCloseTo(50, 1);
  });
});
