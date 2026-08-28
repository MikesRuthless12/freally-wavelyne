/**
 * ⛔ **The audio clip editor's controls** — TASK-055A.
 *
 * ⚠ Trap 8: the seam is tested, the model is tested, and neither proves a
 * producer can reach any of it. These are about the panel's own surface — the
 * three buttons and the one sentence.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

// ⚠ The real catalogue: the rate warning is asserted by its NUMBERS, and a
// stub that answered with the key would make that assertion vacuous.
import '../../../i18n';

import type { AudioEditorView } from '../../../bindings/AudioEditorView';
import { AudioClipEditor } from './AudioClipEditor';
import {
  resetAudioEditorForTest,
  setCanvasWidth,
  useAudioEditor,
} from '../../../state/audioEditor';

const sent: unknown[] = [];

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown>) => {
    if (name === 'audio_editor_edit') {
      sent.push(args.edit);
      // ⚠ Refused, so the store does not re-open the clip and overwrite the
      // view this test set up. What is asserted is what was SENT.
      return Promise.resolve({ value: undefined, error: undefined });
    }
    return Promise.resolve({ value: undefined, error: 'no such command' });
  }),
}));

vi.mock('../../../state/arrangement', () => ({
  peaksFor: vi.fn(() => Promise.resolve(undefined)),
  // ⚠ The FADES and the TRIM are the arrangement's own operations — the
  // roadmap says *"the same handles the arrangement uses"* — so what is asserted
  // is that this panel sends them there rather than inventing a second edit.
  edit: vi.fn((change: unknown) => {
    sent.push(change);
    return Promise.resolve(true);
  }),
  SUBTICKS_PER_TICK: 16,
}));

/** One open clip, at the session's own rate. */
function open(over: Partial<AudioEditorView> = {}): void {
  useAudioEditor.setState({
    view: {
      clip: 'clip-1',
      sourceId: 'take-1',
      name: 'Vocal 3',
      lengthTicks: 3840,
      startTick: 0,
      clipFrames: 96_000,
      sourceStartFrame: 0,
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
      ...over,
    },
    problem: undefined,
  });
}

describe('the audio clip editor', () => {
  beforeEach(() => {
    sent.length = 0;
    resetAudioEditorForTest();
  });

  it('names the clip that is open', () => {
    open();
    render(<AudioClipEditor />);
    expect(screen.getByTestId('audio-editor-name').textContent).toBe('Vocal 3');
  });

  it('reverses the clip when the button is pressed', () => {
    // ⛔ Trap 8. The flag, the operation and the playback are all built and
    // tested; this is the only assertion that a producer can turn it on.
    open();
    render(<AudioClipEditor />);
    fireEvent.click(screen.getByTestId('audio-reverse'));
    expect(sent).toEqual([{ do: 'reverse', clip: 'clip-1', on: true }]);
  });

  it('turns reverse back off, rather than only ever on', () => {
    open({ reversed: true });
    render(<AudioClipEditor />);
    fireEvent.click(screen.getByTestId('audio-reverse'));
    expect(sent).toEqual([{ do: 'reverse', clip: 'clip-1', on: false }]);
  });

  it('normalises, and says so while it is on', () => {
    open({ normalized: true });
    render(<AudioClipEditor />);
    expect(screen.getByTestId('audio-normalize').getAttribute('aria-pressed')).toBe('true');
    fireEvent.click(screen.getByTestId('audio-normalize'));
    expect(sent).toEqual([{ do: 'normalize', clip: 'clip-1', on: false }]);
  });

  it('erases the envelope to nothing rather than to silence', () => {
    // ⚠ An EMPTY envelope is unity everywhere. A "clear" that wrote zeros would
    // mute the clip, which is the opposite of what the button says.
    open({ gainPoints: [{ tick: 0, gain: 0.5 }] });
    render(<AudioClipEditor />);
    fireEvent.click(screen.getByTestId('audio-clear-envelope'));
    expect(sent).toEqual([{ do: 'drawEnvelope', clip: 'clip-1', points: [] }]);
  });

  it('says a rate mismatch out loud', () => {
    // ⛔ Sample-rate conversion is carried. Until it lands, the producer is TOLD
    // their 44.1 kHz file plays sharp rather than left to work it out.
    open({ sourceRate: 44_100 });
    render(<AudioClipEditor />);
    const said = screen.getByTestId('audio-rate-warning').textContent ?? '';
    expect(said).toContain('44100');
    expect(said).toContain('48000');
  });

  it('says nothing about the rate when the file matches the session', () => {
    open();
    render(<AudioClipEditor />);
    expect(screen.queryByTestId('audio-rate-warning')).toBeNull();
  });

  it('⛔ sends a range drag to the selection, and silences what it selected', () => {
    // ⛔ *"Silence a selection"* — FR-021. The span is what the drag covered,
    // and the button is dead until there is one.
    open();
    render(<AudioClipEditor />);
    const surface = screen.getByTestId('audio-editor-canvas');
    // ⚠ jsdom lays nothing out, so the canvas measures 0 x 0. The rect is
    // stubbed to the width the store was told about — otherwise every pointer
    // lands at tick zero and the assertion is about nothing.
    surface.getBoundingClientRect = () =>
      ({
        left: 0,
        top: 0,
        width: 1_000,
        height: 200,
        right: 1_000,
        bottom: 200,
        x: 0,
        y: 0,
      }) as DOMRect;
    act(() => {
      setCanvasWidth(1_000);
    });

    expect(screen.getByTestId('audio-silence')).toBeDisabled();
    fireEvent.pointerDown(surface, { button: 0, clientX: 250, clientY: 100 });
    fireEvent.pointerMove(surface, { clientX: 500, clientY: 100 });
    fireEvent.pointerUp(surface, { clientX: 500, clientY: 100 });

    expect(useAudioEditor.getState().selection).toEqual({ fromTick: 960, toTick: 1920 });
    expect(screen.getByTestId('audio-silence')).toBeEnabled();

    fireEvent.click(screen.getByTestId('audio-silence'));
    expect(sent).toEqual([{ do: 'silence', clip: 'clip-1', fromTick: 960, toTick: 1920 }]);
  });

  it('⛔ a click rather than a drag selects nothing', () => {
    // ⚠ Otherwise every press on the waveform arms a *Silence* over a span
    // of zero — a button that looks ready for a gesture nobody made.
    open();
    render(<AudioClipEditor />);
    const surface = screen.getByTestId('audio-editor-canvas');
    surface.getBoundingClientRect = () =>
      ({
        left: 0,
        top: 0,
        width: 1_000,
        height: 200,
        right: 1_000,
        bottom: 200,
        x: 0,
        y: 0,
      }) as DOMRect;
    act(() => {
      setCanvasWidth(1_000);
    });

    fireEvent.pointerDown(surface, { button: 0, clientX: 400, clientY: 100 });
    fireEvent.pointerUp(surface, { clientX: 400, clientY: 100 });
    expect(useAudioEditor.getState().selection).toBeUndefined();
    expect(screen.getByTestId('audio-silence')).toBeDisabled();
  });

  it('measures the DC offset on the press, and puts it back on the next', () => {
    open();
    render(<AudioClipEditor />);
    fireEvent.click(screen.getByTestId('audio-remove-dc'));
    expect(sent).toEqual([{ do: 'removeDc', clip: 'clip-1', on: true }]);
  });

  it('turns DC removal off when it is already on', () => {
    // ⚠ The button reads the MEASURED number, not a flag of its own: a
    // non-zero offset is what "on" means.
    open({ dcOffset: 0.25 });
    render(<AudioClipEditor />);
    expect(screen.getByTestId('audio-remove-dc').getAttribute('aria-pressed')).toBe('true');
    fireEvent.click(screen.getByTestId('audio-remove-dc'));
    expect(sent).toEqual([{ do: 'removeDc', clip: 'clip-1', on: false }]);
  });

  it("⛔ drags the fade handle through the ARRANGEMENT's own edit", () => {
    // ⛔ *"the same handles the arrangement uses"* — a second fade operation
    // would be a second answer to what a fade is.
    open({ fadeInTicks: 960 });
    render(<AudioClipEditor />);
    const surface = screen.getByTestId('audio-editor-canvas');
    surface.getBoundingClientRect = () =>
      ({
        left: 0,
        top: 0,
        width: 1_000,
        height: 200,
        right: 1_000,
        bottom: 200,
        x: 0,
        y: 0,
      }) as DOMRect;
    act(() => {
      setCanvasWidth(1_000);
    });

    fireEvent.pointerDown(surface, { button: 0, clientX: 250, clientY: 100 });
    fireEvent.pointerUp(surface, { clientX: 500, clientY: 100 });
    expect(sent).toEqual([
      {
        do: 'setClipFades',
        clip: 'clip-1',
        fadeInTicks: 1920,
        fadeOutTicks: 0,
        curve: 'linear',
      },
    ]);
  });
});
