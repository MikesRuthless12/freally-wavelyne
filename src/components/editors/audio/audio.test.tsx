/**
 * ⛔ **The audio clip editor's controls** — TASK-055A.
 *
 * ⚠ Trap 8: the seam is tested, the model is tested, and neither proves a
 * producer can reach any of it. These are about the panel's own surface — the
 * three buttons and the one sentence.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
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
/** Every command the panel asked for, in order. */
const asked: { name: string; args: Record<string, unknown> }[] = [];

vi.mock('../../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown>) => {
    asked.push({ name, args });
    if (name === 'audio_editor_transients') {
      return Promise.resolve({ value: [], error: undefined });
    }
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
      // ⚠ Unwarped and repitchable, which is what a dropped clip is.
      stretch: 'off',
      warpBars: 0,
      canRepitch: true,
      pitchMoves: [],
      ...over,
    },
    problem: undefined,
  });
}

describe('the audio clip editor', () => {
  beforeEach(() => {
    sent.length = 0;
    asked.length = 0;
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

  it('⛔ turns the clip repeat on — the field nothing could set', () => {
    // ⛔ **Trap 10, closed.** `Clip::loop_enabled` has existed since Phase 3,
    // the arrangement has drawn the repeat marks since Phase 4, and until this
    // button no gesture in the product could turn it on.
    open();
    render(<AudioClipEditor />);
    expect(screen.getByTestId('audio-loop').getAttribute('aria-checked')).toBe('false');
    fireEvent.click(screen.getByTestId('audio-loop'));
    expect(sent).toEqual([{ do: 'repeat', clip: 'clip-1', on: true }]);
  });

  it('⚠ and off again, rather than only ever on', () => {
    open({ looping: true });
    render(<AudioClipEditor />);
    expect(screen.getByTestId('audio-loop').getAttribute('aria-checked')).toBe('true');
    fireEvent.click(screen.getByTestId('audio-loop'));
    expect(sent).toEqual([{ do: 'repeat', clip: 'clip-1', on: false }]);
  });

  it('⛔ finds the hits only when it is asked to', async () => {
    // ⛔ **A gesture, never automatic.** The scan reads the whole take, and a
    // producer who opened a clip to move its fade has not asked for that.
    open();
    render(<AudioClipEditor />);
    expect(asked.every((call) => call.name !== 'audio_editor_transients')).toBe(true);

    fireEvent.click(screen.getByTestId('audio-transients'));
    await waitFor(() => {
      expect(asked.some((call) => call.name === 'audio_editor_transients')).toBe(true);
    });
    const call = asked.find((entry) => entry.name === 'audio_editor_transients');
    expect(call?.args.clip).toBe('clip-1');
  });

  it('⚠ takes the markers off again, rather than only ever on', () => {
    open();
    act(() => {
      useAudioEditor.setState({ transients: [100, 200] });
    });
    render(<AudioClipEditor />);
    expect(screen.getByTestId('audio-transients').getAttribute('aria-checked')).toBe('true');
    fireEvent.click(screen.getByTestId('audio-transients'));
    expect(useAudioEditor.getState().transients).toBeUndefined();
  });

  it('normalises, and says so while it is on', () => {
    open({ normalized: true });
    render(<AudioClipEditor />);
    expect(screen.getByTestId('audio-normalize').getAttribute('aria-checked')).toBe('true');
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
    expect(screen.getByTestId('audio-remove-dc').getAttribute('aria-checked')).toBe('true');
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
  it('⛔⛔ fitting to tempo sends a real edit, not a field nobody reads', () => {
    // ▶ **`StretchMode` was dead until 2026-09-17.** `playback.rs` built a
    // per-clip piece with no rate and every read was 1:1, so the mode changed
    // the project file and NOT the sound. `playback::rate_of` reads it now, and
    // this is the control that sets it.
    open();
    render(<AudioClipEditor />);
    fireEvent.change(screen.getByTestId('audio-stretch'), { target: { value: 'repitch' } });
    expect(sent.at(-1)).toEqual({ do: 'stretch', clip: 'clip-1', mode: 'repitch' });
  });

  it('⛔⛔ says how many bars the material is, so a ratio exists at all', () => {
    // ▶ "Follow the tempo" is only a number once the source's own length is
    // tied to a span of grid. The MARKS are computed in Rust, where the tempo
    // and time-signature maps are.
    open();
    render(<AudioClipEditor />);
    const field = screen.getByTestId('audio-warp-bars');
    fireEvent.change(field, { target: { value: '4' } });
    fireEvent.blur(field);
    expect(sent.at(-1)).toEqual({ do: 'warpBars', clip: 'clip-1', bars: 4 });
  });

  it('⛔ typing 16 is ONE edit of 16, not a 1 and then a 16', () => {
    // ⛔ The field committed on every keystroke: typing `16` sent `1` first —
    // an undo step and an audible re-warp to a number nobody meant — and it
    // never clamped, so `9999` went straight to the model.
    open();
    render(<AudioClipEditor />);
    sent.length = 0;
    const field = screen.getByTestId('audio-warp-bars');
    fireEvent.change(field, { target: { value: '1' } });
    fireEvent.change(field, { target: { value: '16' } });
    expect(sent, 'a keystroke committed').toHaveLength(0);
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(sent).toEqual([{ do: 'warpBars', clip: 'clip-1', bars: 16 }]);
  });

  it('⚠ clamps a typed number to the 512 bars the field allows', () => {
    open();
    render(<AudioClipEditor />);
    sent.length = 0;
    const field = screen.getByTestId('audio-warp-bars');
    fireEvent.change(field, { target: { value: '9999' } });
    fireEvent.blur(field);
    expect(sent.at(-1)).toEqual({ do: 'warpBars', clip: 'clip-1', bars: 512 });
  });

  it('⚠ a half-typed number does not clear the warp', () => {
    // ⚠ An empty field parses as NaN. Sending it would clear the mapping on
    // the way to a two-digit number, which reads as the control fighting back.
    open();
    render(<AudioClipEditor />);
    sent.length = 0;
    const field = screen.getByTestId('audio-warp-bars');
    fireEvent.change(field, { target: { value: '' } });
    fireEvent.blur(field);
    expect(sent).toHaveLength(0);
  });

  it('⛔⛔ a reversed clip cannot follow the tempo, and the control SAYS so', () => {
    // ⛔ § F-34: a disabled control carries the reason. Reverse chooses which
    // frames to read; combining that with a fractional cursor is a second
    // mapping that is not built, and letting a producer set it and hear nothing
    // change is the worse answer.
    open({ canRepitch: false });
    render(<AudioClipEditor />);
    const select = screen.getByTestId('audio-stretch');
    expect(select).toBeDisabled();
    expect(select.getAttribute('title')).toMatch(/cannot follow the tempo/i);
  });

  it('⛔ pitch-preserving stretch can be chosen now that it is built (TASK-413)', () => {
    // ▶ It was offered DISABLED while nothing could stretch without moving the
    // pitch — a mode in the model and the file format a producer could see and
    // not choose. TASK-413 built it (WSOLA, made off the audio thread into the
    // clip's rendition), so the option is live and its name says what it does.
    open();
    render(<AudioClipEditor />);
    const option = screen
      .getByTestId('audio-stretch')
      .querySelector('option[value="stretch"]') as HTMLOptionElement;
    expect(option.disabled).toBe(false);
    expect(option.textContent).toBe('Stretch (keeps the pitch)');
  });
});

describe('⛔ TASK-1343 (1): the waveform from the keyboard, its span said', () => {
  beforeEach(() => {
    sent.length = 0;
    asked.length = 0;
    resetAudioEditorForTest();
  });

  it('is reached by Tab and says nothing is selected', () => {
    open();
    render(<AudioClipEditor />);
    expect(screen.getByTestId('audio-editor-canvas').getAttribute('tabindex')).toBe('0');
    expect(screen.getByTestId('audio-span-said').textContent).toBe('Nothing selected');
  });

  it('the arrows select a beat at a time, Shift stretches the span, Home and End jump', () => {
    // ⚠ A four-beat clip at bar 2 (4/4, 960 a beat): its first beat is bar 2 beat 1.
    open({ startTick: 3840 });
    render(<AudioClipEditor />);
    const canvas = screen.getByTestId('audio-editor-canvas');
    const said = () => screen.getByTestId('audio-span-said').textContent;
    fireEvent.keyDown(canvas, { key: 'ArrowRight' });
    expect(useAudioEditor.getState().selection).toEqual({ fromTick: 0, toTick: 960 });
    expect(said()).toBe('Selected from bar 2 beat 1 to bar 2 beat 2');
    fireEvent.keyDown(canvas, { key: 'ArrowRight' });
    expect(useAudioEditor.getState().selection).toEqual({ fromTick: 960, toTick: 1920 });
    fireEvent.keyDown(canvas, { key: 'ArrowRight', shiftKey: true });
    expect(useAudioEditor.getState().selection).toEqual({ fromTick: 960, toTick: 2880 });
    fireEvent.keyDown(canvas, { key: 'ArrowLeft', shiftKey: true });
    fireEvent.keyDown(canvas, { key: 'ArrowLeft', shiftKey: true });
    // ⚠ Never shrunk below one beat.
    expect(useAudioEditor.getState().selection).toEqual({ fromTick: 960, toTick: 1920 });
    fireEvent.keyDown(canvas, { key: 'End' });
    expect(useAudioEditor.getState().selection).toEqual({ fromTick: 2880, toTick: 3840 });
    expect(said()).toBe('Selected from bar 2 beat 4 to bar 3 beat 1');
    fireEvent.keyDown(canvas, { key: 'Home' });
    expect(useAudioEditor.getState().selection).toEqual({ fromTick: 0, toTick: 960 });
    fireEvent.keyDown(canvas, { key: 'Escape' });
    expect(useAudioEditor.getState().selection).toBeUndefined();
    expect(said()).toBe('Nothing selected');
    // ⚠ Selecting edits nothing.
    expect(sent).toEqual([]);
  });

  it('a span chosen by keys is what Silence acts on', () => {
    open();
    render(<AudioClipEditor />);
    const canvas = screen.getByTestId('audio-editor-canvas');
    expect(screen.getByTestId('audio-silence')).toBeDisabled();
    fireEvent.keyDown(canvas, { key: 'ArrowRight' });
    expect(screen.getByTestId('audio-silence')).not.toBeDisabled();
  });

  it('leaves Ctrl, Alt and the keys it does not use to the rest of the app', () => {
    open();
    render(<AudioClipEditor />);
    const canvas = screen.getByTestId('audio-editor-canvas');
    const ctrlArrow = new KeyboardEvent('keydown', {
      key: 'ArrowRight',
      ctrlKey: true,
      bubbles: true,
      cancelable: true,
    });
    canvas.dispatchEvent(ctrlArrow);
    expect(ctrlArrow.defaultPrevented).toBe(false);
    expect(useAudioEditor.getState().selection).toBeUndefined();
  });
});
