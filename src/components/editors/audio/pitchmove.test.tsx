/**
 * ⛔⛔ **A SPAN MOVED IN PITCH, AND A CLIP STRETCHED, FROM THE PANEL** —
 * TASK-412 (FR-120) and TASK-413 (FR-121).
 *
 * ⚠ Trap 8: the DSP, the model, the rendition and the export are each tested
 * in Rust; these are the only assertions that a producer can REACH them — the
 * two knobs, *Move pitch*, *Clear pitch moves*, the stretch that is no longer
 * disabled, the bar while a rendition is made, and the moved spans drawn.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { AudioEditorView } from '../../../bindings/AudioEditorView';
import { CONVERT_NONE, CONVERT_SHIFTING, type MeterSnapshot } from '../../../lib/meterBridge';
import { absorb, resetConvertForTest } from '../../../state/convert';
import { commitSeam } from '../../../state/commit';
import {
  movePitch,
  openAudioClip,
  resetAudioEditorForTest,
  select,
  setStretch,
  useAudioEditor,
} from '../../../state/audioEditor';
import { AudioClipEditor } from './AudioClipEditor';
import { paintWave } from './draw';

/** Every command the panel asked for, in order. */
const asked: { name: string; args: Record<string, unknown> }[] = [];
/** What `audio_editor_view` answers — the clip as the backend has it now. */
let answered: AudioEditorView | undefined;
/** ⚠ When set, each rendition is made only when the test lets it land, oldest first. */
let held: (() => void)[] | undefined;

vi.mock('../../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown>) => {
    asked.push({ name, args });
    if (name === 'audio_editor_view') {
      return Promise.resolve(
        answered === undefined
          ? { value: undefined, error: 'gone' }
          : { value: answered, error: undefined },
      );
    }
    if (name === 'audio_clip_render') {
      const waiting = held;
      if (waiting === undefined) return Promise.resolve({ value: true, error: undefined });
      return new Promise((resolve) => {
        waiting.push(() => resolve({ value: true, error: undefined }));
      });
    }
    return Promise.resolve({ value: undefined, error: 'no such command' });
  }),
}));

// ⚠ Every committing command LANDS here, so the panel goes on to what it does
// after a landing (re-read the clip, make a stretch); the seam it would absorb
// is `state/commit`'s own business and its own tests'.
vi.mock('../../../state/commit', () => ({
  commitSeam: vi.fn((name: string, args: Record<string, unknown>) => {
    asked.push({ name, args });
    return Promise.resolve(true);
  }),
}));

vi.mock('../../../state/arrangement', () => ({
  peaksFor: vi.fn(() => Promise.resolve(undefined)),
  edit: vi.fn(() => Promise.resolve(true)),
  projectChanged: vi.fn(),
  SUBTICKS_PER_TICK: 16,
}));

function view(over: Partial<AudioEditorView> = {}): AudioEditorView {
  return {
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
    ...over,
  };
}

function open(over: Partial<AudioEditorView> = {}): void {
  useAudioEditor.setState({ view: view(over), problem: undefined });
}

function sent(name: string): Record<string, unknown>[] {
  return asked.filter((call) => call.name === name).map((call) => call.args);
}

describe('pitch moves and the stretch, in the audio editor', () => {
  beforeEach(() => {
    asked.length = 0;
    answered = undefined;
    held = undefined;
    resetAudioEditorForTest();
    resetConvertForTest();
  });

  it('cannot move nothing: no span, or a move of zero, keeps Move pitch disabled and says why', () => {
    open();
    render(<AudioClipEditor />);
    const press = screen.getByTestId('audio-pitch-move');
    expect(press).toHaveProperty('disabled', true);
    expect(press.getAttribute('data-tip')).toMatch(/span on the waveform/);
    // A span chosen, the knobs still at zero: still a press that changes no sound.
    act(() => select({ fromTick: 960, toTick: 1920 }));
    expect(screen.getByTestId('audio-pitch-move')).toHaveProperty('disabled', true);
  });

  it('sends the selection and the two knobs as one move, then re-reads the clip', async () => {
    open();
    answered = view({ pitchMoves: [{ fromTick: 960, toTick: 1920, semitones: 3, cents: -10 }] });
    render(<AudioClipEditor />);
    act(() => select({ fromTick: 960, toTick: 1920 }));
    const semitones = screen.getByTestId('audio-pitch-semitones');
    for (let i = 0; i < 3; i += 1) fireEvent.keyDown(semitones, { key: 'ArrowUp' });
    const cents = screen.getByTestId('audio-pitch-cents');
    for (let i = 0; i < 10; i += 1) fireEvent.keyDown(cents, { key: 'ArrowDown' });
    expect(semitones.getAttribute('aria-valuenow')).toBe('3');
    expect(cents.getAttribute('aria-valuenow')).toBe('-10');
    // ⚠ The readouts with a real minus sign, as every signed readout in the
    // product (`mixer/pan.ts`'s `signed`), never a hyphen — 425.2.
    expect(semitones.getAttribute('aria-valuetext')).toBe('+3');
    expect(cents.getAttribute('aria-valuetext')).toBe('−10');

    fireEvent.click(screen.getByTestId('audio-pitch-move'));
    await waitFor(() => {
      expect(sent('audio_pitch_move')).toEqual([
        { clip: 'clip-1', fromTick: 960, toTick: 1920, semitones: 3, cents: -10 },
      ]);
    });
    // ⚠ The view is re-read once it lands, so the moved span is what the panel
    // now shows — and *Clear* can take it away.
    await waitFor(() => {
      expect(screen.getByTestId('audio-pitch-count').textContent).toBe('Pitch moves: 1');
    });
    expect(screen.getByTestId('audio-pitch-clear')).toHaveProperty('disabled', false);
  });

  it('keeps Move pitch held while a rendition is made, even when another clip opens', async () => {
    // ⛔ 425.2: the guard against a second render was part of what opening a
    // clip resets, so opening another mid-render let a second one start beside
    // it — two whole renders at once — and the first, landing, let go of the
    // second's guard.
    open();
    answered = view();
    let land: (landed: boolean) => void = () => undefined;
    vi.mocked(commitSeam).mockImplementationOnce(
      () =>
        new Promise<boolean>((resolve) => {
          land = resolve;
        }),
    );
    act(() => select({ fromTick: 0, toTick: 960 }));
    const moving = movePitch(2, 0);
    expect(useAudioEditor.getState().rendering).toBe(true);
    answered = view({ clip: 'clip-2' });
    await act(async () => {
      await openAudioClip('clip-2');
    });
    expect(useAudioEditor.getState().view?.clip).toBe('clip-2');
    expect(useAudioEditor.getState().rendering).toBe(true);
    await act(async () => {
      land(true);
      await moving;
    });
    expect(useAudioEditor.getState().rendering).toBe(false);
  });

  it('clears every move in one press, and only when there is one', async () => {
    open();
    const { unmount } = render(<AudioClipEditor />);
    expect(screen.getByTestId('audio-pitch-clear')).toHaveProperty('disabled', true);
    expect(screen.queryByTestId('audio-pitch-count')).toBeNull();
    unmount();
    open({ pitchMoves: [{ fromTick: 0, toTick: 480, semitones: -2, cents: 0 }] });
    render(<AudioClipEditor />);
    fireEvent.click(screen.getByTestId('audio-pitch-clear'));
    await waitFor(() => {
      expect(sent('audio_editor_edit')).toEqual([
        { edit: { do: 'clearPitchMoves', clip: 'clip-1' } },
      ]);
    });
  });

  it('offers Stretch, and choosing it makes the stretch at once rather than leaving it to the worker', async () => {
    open({ warpBars: 4 });
    answered = view({ stretch: 'stretch', warpBars: 4 });
    render(<AudioClipEditor />);
    const fit = screen.getByTestId<HTMLSelectElement>('audio-stretch');
    const stretch = [...fit.options].find((option) => option.value === 'stretch');
    expect(stretch?.disabled).toBe(false);
    expect(stretch?.textContent).toBe('Stretch (keeps the pitch)');
    fireEvent.change(fit, { target: { value: 'stretch' } });
    await waitFor(() => {
      expect(sent('audio_clip_render')).toEqual([{ clip: 'clip-1' }]);
    });
    expect(sent('audio_editor_edit')).toEqual([
      { edit: { do: 'stretch', clip: 'clip-1', mode: 'stretch' } },
    ]);
  });

  it("⛔ ER8' (425.2): Stretch chosen while another rendition is made is said, and made when that one lands", async () => {
    // ▶ With clip 1's rendition on its way, Stretch chosen on clip 2 returned in silence: no bar,
    // nothing made — only the background worker's, later, with none.
    held = [];
    open({ warpBars: 4 });
    answered = view({ stretch: 'stretch', warpBars: 4 });
    const first = setStretch('stretch');
    await waitFor(() => {
      expect(sent('audio_clip_render')).toEqual([{ clip: 'clip-1' }]);
    });
    answered = view({ clip: 'clip-2', warpBars: 4 });
    await act(async () => {
      await openAudioClip('clip-2');
    });
    answered = view({ clip: 'clip-2', stretch: 'stretch', warpBars: 4 });
    render(<AudioClipEditor />);
    fireEvent.change(screen.getByTestId('audio-stretch'), { target: { value: 'stretch' } });
    await waitFor(() => {
      expect(useAudioEditor.getState().view?.stretch).toBe('stretch');
    });
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    const said = screen.queryByTestId('audio-rendition-waits')?.textContent ?? null;
    expect(sent('audio_clip_render')).toEqual([{ clip: 'clip-1' }]);
    // Clip 1's lands: clip 2's is made next, with the bar, and the line goes.
    await act(async () => {
      held?.shift()?.();
      await first;
    });
    await waitFor(() => {
      expect({ said, made: sent('audio_clip_render') }).toEqual({
        said: 'Another rendition is being made; this clip is stretched as soon as it finishes.',
        made: [{ clip: 'clip-1' }, { clip: 'clip-2' }],
      });
    });
    expect(useAudioEditor.getState().rendering).toBe(true);
    expect(screen.queryByTestId('audio-rendition-waits')).toBeNull();
    await act(async () => {
      held?.shift()?.();
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    expect(useAudioEditor.getState().rendering).toBe(false);
  });

  it('asks for no rendition when the clip is not stretched', async () => {
    open();
    answered = view({ stretch: 'repitch' });
    render(<AudioClipEditor />);
    fireEvent.change(screen.getByTestId('audio-stretch'), { target: { value: 'repitch' } });
    await waitFor(() => {
      expect(sent('audio_editor_edit')).toHaveLength(1);
    });
    expect(sent('audio_clip_render')).toEqual([]);
  });

  it('shows the bar while a rendition is made, with the engine’s own figure', () => {
    open();
    render(<AudioClipEditor />);
    expect(screen.queryByTestId('audio-rendition-progress')).toBeNull();
    const snapshot = (state: number, permille: number) =>
      ({ signals: { convertState: state, convertPermille: permille } }) as unknown as MeterSnapshot;
    act(() => absorb(snapshot(CONVERT_SHIFTING, 420)));
    const bar = screen.getByTestId('audio-rendition-progress');
    expect(bar.getAttribute('aria-valuenow')).toBe('42');
    expect(bar.getAttribute('aria-label')).toBe('Moving the pitch…');
    act(() => absorb(snapshot(CONVERT_NONE, 0)));
    expect(screen.queryByTestId('audio-rendition-progress')).toBeNull();
  });

  it('draws a bar under every moved span, in the green ink', () => {
    const fills: { x: number; w: number; style: string }[] = [];
    const pen = { fillStyle: '' as unknown };
    const ctx = {
      get fillStyle(): unknown {
        return pen.fillStyle;
      },
      set fillStyle(style: unknown) {
        pen.fillStyle = style;
      },
      strokeStyle: '',
      lineWidth: 1,
      globalAlpha: 1,
      clearRect: vi.fn(),
      fillRect(x: number, _y: number, w: number) {
        fills.push({ x, w, style: String(pen.fillStyle) });
      },
      beginPath: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      stroke: vi.fn(),
      save: vi.fn(),
      restore: vi.fn(),
    } as unknown as CanvasRenderingContext2D;
    const colours = {
      bg: 'bg',
      surface: 'surface',
      surface2: 'surface2',
      border: 'border',
      gridBar: 'gridBar',
      gridBeat: 'gridBeat',
      text: 'text',
      textMuted: 'muted',
      primary: 'lime',
      primaryInk: 'ink',
      signal: 'signal',
      trackAudio: 'audio',
      trackMidi: 'midi',
      trackGroup: 'group',
      error: 'error',
    };
    paintWave({
      ctx,
      width: 384,
      height: 100,
      colours,
      view: view({ pitchMoves: [{ fromTick: 960, toTick: 1920, semitones: 4, cents: 0 }] }),
      layout: { scrollTicks: 0, shownTicks: 3840, width: 384 },
      peaks: undefined,
      window: undefined,
      selection: undefined,
      playheadTick: null,
      pending: new Map(),
      transients: undefined,
    });
    expect(fills).toContainEqual({ x: 96, w: 96, style: 'ink' });
  });
});
