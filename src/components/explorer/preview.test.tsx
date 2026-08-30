/**
 * ⛔⛔ **THE PREVIEW PANEL, DRIVEN THE WAY A PRODUCER DRIVES IT.**
 *
 * ▶ Every one of these is a thing that would be **silently** wrong. A progress
 * fill that never moves, a playhead drawn off the end, a loop button that
 * latches on, a sampler that plays silence instead of saying why — none of them
 * throws, and none of them shows up in a typecheck.
 */

import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { PreviewShape } from '../../bindings/PreviewShape';
import type { PreviewState } from '../../bindings/PreviewState';
import { formatSeconds, previewDevice, progressOf, usePreview } from '../../state/preview';

import { PreviewPlayer } from './PreviewPlayer';

vi.mock('../../lib/backend', () => ({
  // ⚠ `Promise.resolve` rather than an `async` arrow: the arrow awaits
  // nothing, and the lint that says so is right.
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve(undefined)),
}));

const { callBackend } = await import('../../lib/backend');

/** A state, with sensible defaults for whatever a test does not care about. */
function state(over: Partial<PreviewState> = {}): PreviewState {
  return {
    playing: false,
    looping: false,
    reverse: false,
    position: 0,
    frames: 96_000,
    sampleRate: 48_000,
    generation: 1,
    ...over,
  };
}

/** A shape with `columns` bars, all full height. */
function shape(columns = 8): PreviewShape {
  return {
    low: Array.from({ length: columns }, () => -0.5),
    high: Array.from({ length: columns }, () => 0.5),
    seconds: 2,
  };
}

beforeEach(() => {
  vi.mocked(callBackend).mockClear();
  usePreview.setState({
    state: state(),
    shape: shape(),
    listing: { path: '', parent: null, entries: [], hasRoot: false },
    loaded: { label: 'Crucible', kind: 'device' },
    refusal: null,
  });
});

describe('the preview player', () => {
  it('shows elapsed and total seconds, as the owner asked', () => {
    usePreview.setState({ state: state({ position: 24_000 }) });
    render(<PreviewPlayer />);
    // ⚠ 24 000 frames at 48 kHz is half a second; 96 000 is two.
    expect(screen.getByTestId('preview-time')).toHaveTextContent('0.5s / 2.0s');
  });

  it('⛔ moves the coloured background as it plays', () => {
    // ▶ Owner instruction: *"the background of the waveform should turn a
    // different color as the sample/one shot plays"*. A fill that never widens
    // is the whole feature not working, and it draws perfectly.
    usePreview.setState({ state: state({ position: 0 }) });
    const { rerender } = render(<PreviewPlayer />);
    const at_start = screen.getByTestId('preview-played').getAttribute('width');

    usePreview.setState({ state: state({ position: 48_000 }) });
    rerender(<PreviewPlayer />);
    const half_way = screen.getByTestId('preview-played').getAttribute('width');

    expect(Number(at_start)).toBe(0);
    expect(Number(half_way)).toBeGreaterThan(Number(at_start));
  });

  it('⛔ never draws the playhead past the end of the waveform', () => {
    // ⚠ The audio thread can report a position equal to the length, and a
    // rounding slip could put it beyond. A playhead outside the view box is
    // invisible, which reads as "it stopped drawing".
    usePreview.setState({ state: state({ position: 999_999 }) });
    render(<PreviewPlayer />);
    const head = Number(screen.getByTestId('preview-head').getAttribute('x1'));
    expect(head).toBeLessThanOrEqual(1000);
    expect(head).toBeGreaterThanOrEqual(0);
  });

  it('play and stop are one control that says which it will do', async () => {
    const user = userEvent.setup();
    render(<PreviewPlayer />);
    // ⚠ **The key, not the English.** i18n is not initialised in this
    // environment, so `t` answers the key — and that the eighteen catalogues
    // all carry it is `locales.test.ts`'s job, not this one's. What matters
    // here is that the name CHANGES with the state.
    const button = screen.getByTestId('preview-playstop');
    expect(button).toHaveAccessibleName('preview.play');
    await user.click(button);
    expect(callBackend).toHaveBeenCalledWith('preview_play', {});

    // ⚠ `act`, because a store write after `render` is not flushed to the
    // DOM until React has been given the chance. Without it this reads the
    // markup from before the click and passes or fails for the wrong reason.
    act(() => {
      usePreview.setState({ state: state({ playing: true }) });
    });
    expect(screen.getByTestId('preview-playstop')).toHaveAccessibleName('preview.stop');
  });

  it('⛔ the loop button can be turned off again', async () => {
    // ▶ Owner instruction: *"loop button that can be enabled/disabled"*. A
    // toggle that only ever sends `true` would strand a producer in a loop, and
    // the button would look right the whole time.
    const user = userEvent.setup();
    render(<PreviewPlayer />);
    await user.click(screen.getByTestId('preview-loop'));
    expect(callBackend).toHaveBeenCalledWith('preview_set_looping', { looping: true });

    usePreview.setState({ state: state({ looping: true }) });
    await user.click(screen.getByTestId('preview-loop'));
    expect(callBackend).toHaveBeenCalledWith('preview_set_looping', { looping: false });
  });

  it('the arrows set a direction and report which one is set', async () => {
    const user = userEvent.setup();
    render(<PreviewPlayer />);
    // ⚠ Forward is pressed to begin with, because that is what it is doing.
    expect(screen.getByTestId('preview-forward')).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByTestId('preview-reverse')).toHaveAttribute('aria-pressed', 'false');

    await user.click(screen.getByTestId('preview-reverse'));
    expect(callBackend).toHaveBeenCalledWith('preview_set_reverse', { reverse: true });

    act(() => {
      usePreview.setState({ state: state({ reverse: true }) });
    });
    expect(screen.getByTestId('preview-reverse')).toHaveAttribute('aria-pressed', 'true');
  });

  it('⛔ says why a sampler is silent rather than offering a dead button', () => {
    // ▶ Five of the eleven instruments cannot sound until a file is in them.
    // "Nothing happened" and "load a sample first" are very different messages.
    usePreview.setState({
      refusal: 'needsSample',
      loaded: null,
      shape: { low: [], high: [], seconds: 0 },
    });
    render(<PreviewPlayer />);
    expect(screen.getByTestId('preview-refusal')).toBeInTheDocument();
    expect(screen.getByTestId('preview-playstop')).toBeDisabled();
  });

  it('the transport is disabled while nothing is loaded', () => {
    usePreview.setState({ shape: { low: [], high: [], seconds: 0 }, loaded: null });
    render(<PreviewPlayer />);
    for (const id of ['preview-playstop', 'preview-loop', 'preview-reverse', 'preview-forward']) {
      expect(screen.getByTestId(id)).toBeDisabled();
    }
  });

  it('names what is loaded, whether it is a device or a file', () => {
    usePreview.setState({ loaded: { label: 'kick_01.wav', kind: 'file' } });
    render(<PreviewPlayer />);
    expect(screen.getByTestId('preview-title')).toHaveTextContent('kick_01.wav');
  });
});

describe('the numbers behind the panel', () => {
  it('⛔ a preview with nothing in it does not divide by zero', () => {
    // ⚠ `NaN%` is a width the browser silently ignores, so the fill would just
    // never appear and nothing would say why.
    expect(progressOf(state({ frames: 0, position: 0 }))).toBe(0);
    expect(formatSeconds(Number.NaN)).toBe('0.0s');
    expect(formatSeconds(-1)).toBe('0.0s');
  });

  it('progress is clamped to the buffer', () => {
    expect(progressOf(state({ position: 999_999, frames: 100 }))).toBe(1);
  });

  it('⛔ a device that cannot demonstrate itself sets the refusal', async () => {
    // ⚠ `preview_device` answers `false` rather than throwing, so a caller that
    // ignored the answer would set a title and draw an empty waveform with no
    // explanation at all.
    vi.mocked(callBackend).mockResolvedValueOnce(false);
    await previewDevice('flint', 'Flint');
    expect(usePreview.getState().refusal).toBe('needsSample');
    expect(usePreview.getState().loaded).toBeNull();
  });
});
