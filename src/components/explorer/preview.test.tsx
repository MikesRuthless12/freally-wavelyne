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
import {
  formatSeconds,
  matching,
  previewDevice,
  progressOf,
  usePreview,
} from '../../state/preview';

import { PreviewPlayer } from './PreviewPlayer';
import { outlineOf } from './waveform';
import type { BrowseEntry } from '../../bindings/BrowseEntry';

vi.mock('../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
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
    rms: [],
    seconds: 2,
  };
}

beforeEach(() => {
  vi.mocked(callBackend).mockClear();
  usePreview.setState({
    state: state(),
    shape: shape(),
    // ⚠ `listing` and `auditionable` were seeded here too, and both were
    // fields of `usePreview` that **no component read**: `state/browser.ts`
    // owns the folder listing and `DeviceRow.needsSample` owns the second
    // answer. Deleted with them on 2026-09-17.
    loaded: { label: 'Wavelyne Modelled Synth', kind: 'device' },
    refusal: null,
  });
});

describe('the preview player', () => {
  it('shows elapsed and total seconds, as the owner asked', () => {
    usePreview.setState({ state: state({ position: 24_000 }) });
    render(<PreviewPlayer />);
    // ⚠ 24 000 frames at 48 kHz is half a second; 96 000 is two.
    // ⚠ Freally MIDI Master's format, which is what the owner asked Wavelyne's
    // browser to look like.
    expect(screen.getByTestId('preview-time')).toHaveTextContent('0:00.5 / 0:02.0');
  });

  it('⛔ moves the coloured background as it plays', () => {
    // ▶ Owner instruction: *"the background of the waveform should turn a
    // different color as the sample/one shot plays"*. A fill that never widens
    // is the whole feature not working, and it draws perfectly.
    // ⚠ **The custom property, not a rectangle's width.** Ported from FMM, the
    // played part is the same path clipped by `--preview-progress` — which is
    // what keeps a 30 Hz playhead off the layout path.
    usePreview.setState({ state: state({ position: 0 }) });
    const { rerender } = render(<PreviewPlayer />);
    const at_start = screen
      .getByTestId('preview-wave')
      .style.getPropertyValue('--preview-progress');

    usePreview.setState({ state: state({ position: 48_000 }) });
    rerender(<PreviewPlayer />);
    const half_way = screen
      .getByTestId('preview-wave')
      .style.getPropertyValue('--preview-progress');

    expect(Number.parseFloat(at_start)).toBe(0);
    expect(Number.parseFloat(half_way)).toBeCloseTo(50, 1);
  });

  it('⛔ never draws the playhead past the end of the waveform', () => {
    // ⚠ The audio thread can report a position equal to the length, and a
    // rounding slip could put it beyond. A playhead outside the view box is
    // invisible, which reads as "it stopped drawing".
    usePreview.setState({ state: state({ position: 999_999 }) });
    render(<PreviewPlayer />);
    const at = Number.parseFloat(
      screen.getByTestId('preview-wave').style.getPropertyValue('--preview-progress'),
    );
    expect(at).toBeLessThanOrEqual(100);
    expect(at).toBeGreaterThanOrEqual(0);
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
    // ⚠ Pause, not stop — they are two controls now, as they are in FMM.
    expect(screen.getByTestId('preview-playstop')).toHaveAccessibleName('preview.pause');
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
    // ⚠ Forward is chosen to begin with, because that is what it is doing. ⚠ THE LAYOUT PASS
    // (TASK-437I): the two arrows are one segmented switch, so each reports `aria-checked`.
    expect(screen.getByTestId('preview-forward')).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByTestId('preview-reverse')).toHaveAttribute('aria-checked', 'false');

    await user.click(screen.getByTestId('preview-reverse'));
    expect(callBackend).toHaveBeenCalledWith('preview_set_reverse', { reverse: true });

    act(() => {
      usePreview.setState({ state: state({ reverse: true }) });
    });
    expect(screen.getByTestId('preview-reverse')).toHaveAttribute('aria-checked', 'true');
  });

  it('⛔ says why a sampler is silent rather than offering a dead button', () => {
    // ▶ Five of the eleven instruments cannot sound until a file is in them.
    // "Nothing happened" and "load a sample first" are very different messages.
    usePreview.setState({
      refusal: 'needsSample',
      loaded: null,
      shape: { low: [], high: [], rms: [], seconds: 0 },
    });
    render(<PreviewPlayer />);
    expect(screen.getByTestId('preview-refusal')).toBeInTheDocument();
    expect(screen.getByTestId('preview-playstop')).toBeDisabled();
  });

  it('the transport is disabled while nothing is loaded', () => {
    usePreview.setState({ shape: { low: [], high: [], rms: [], seconds: 0 }, loaded: null });
    render(<PreviewPlayer />);
    for (const id of [
      'preview-playstop',
      'preview-stop',
      'preview-loop',
      'preview-reverse',
      'preview-forward',
    ]) {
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
    expect(formatSeconds(Number.NaN)).toBe('0:00.0');
    expect(formatSeconds(-1)).toBe('0:00.0');
  });

  it('progress is clamped to the buffer', () => {
    expect(progressOf(state({ position: 999_999, frames: 100 }))).toBe(1);
  });

  it('⛔ a device that cannot demonstrate itself sets the refusal', async () => {
    // ⚠ `preview_device` answers `false` rather than throwing, so a caller that
    // ignored the answer would set a title and draw an empty waveform with no
    // explanation at all.
    // ⚠ **The row says which it is.** `Wavelyne Sampler` is a sampler, so the caller
    // passes `needsSample` — see `DeviceRow`.
    vi.mocked(callBackend).mockResolvedValueOnce(false);
    await previewDevice('sampler', 'Wavelyne Sampler', true);
    expect(usePreview.getState().refusal).toBe('needsSample');
    expect(usePreview.getState().loaded).toBeNull();
  });

  it('⛔ an effect is told it has no voice, not that it needs a sample', async () => {
    // ▶ **This shipped wrong for one build.** Clicking `Wavelyne EQ`, a
    // compressor, answered *"this instrument is silent until you load a sample
    // into it"* — which is true of a sampler and nonsense about an effect.
    vi.mocked(callBackend).mockResolvedValueOnce(false);
    await previewDevice('eq', 'Wavelyne EQ', false);
    expect(usePreview.getState().refusal).toBe('noVoice');
  });
});

describe('the waveform outline', () => {
  it('draws nothing for no peaks rather than an empty path element', () => {
    expect(outlineOf([], [])).toBe('');
  });

  it('⛔ draws BOTH halves of the wave', () => {
    // ⚠ A single amplitude per column draws a half-waveform that reads as a
    // DC-offset recording rather than as audio.
    const path = outlineOf([-0.5, -0.5], [0.5, 0.5]);
    expect(path.startsWith('M')).toBe(true);
    expect(path.endsWith('Z')).toBe(true);
    // 50 is the centre line; a both-halves outline has points above and below.
    const ys = [...path.matchAll(/,(-?[\d.]+)/g)].map((m) => Number(m[1]));
    expect(ys.some((y) => y < 50)).toBe(true);
    expect(ys.some((y) => y > 50)).toBe(true);
  });

  it('clamps past full scale so a clipped file is not cropped flat', () => {
    const path = outlineOf([-9], [9]);
    const ys = [...path.matchAll(/,(-?[\d.]+)/g)].map((m) => Number(m[1]));
    expect(Math.min(...ys)).toBeGreaterThanOrEqual(0);
    expect(Math.max(...ys)).toBeLessThanOrEqual(100);
  });

  it('formats seconds the way Freally MIDI Master does', () => {
    expect(formatSeconds(0)).toBe('0:00.0');
    expect(formatSeconds(1.5)).toBe('0:01.5');
    expect(formatSeconds(75)).toBe('1:15.0');
    expect(formatSeconds(Number.NaN)).toBe('0:00.0');
    expect(formatSeconds(-1)).toBe('0:00.0');
  });
});

describe('filtering the folder you are looking at', () => {
  const rows: BrowseEntry[] = [
    { name: 'Kicks', path: '/s/Kicks', kind: 'folder' },
    { name: 'kick-808.wav', path: '/s/kick-808.wav', kind: 'audio' },
    { name: 'clap-01.wav', path: '/s/clap-01.wav', kind: 'audio' },
  ];

  it('keeps everything when nothing is typed', () => {
    expect(matching(rows, '')).toHaveLength(3);
    expect(matching(rows, '   ')).toHaveLength(3);
  });

  it('matches case-insensitively, anywhere in the name', () => {
    expect(matching(rows, 'KICK').map((r) => r.name)).toEqual(['Kicks', 'kick-808.wav']);
    expect(matching(rows, '808').map((r) => r.name)).toEqual(['kick-808.wav']);
  });

  it('⛔ keeps a folder on its own name and does not search into it', () => {
    // ⚠ A filter that silently descended would show a file from a folder the
    // producer is not looking at, with nothing on the row to say where it came
    // from. `Kicks` matches; its contents are not consulted.
    expect(matching(rows, 'Kicks').map((r) => r.name)).toEqual(['Kicks']);
  });

  it('answers nothing rather than everything when there is no match', () => {
    expect(matching(rows, 'zzz')).toEqual([]);
  });
});
