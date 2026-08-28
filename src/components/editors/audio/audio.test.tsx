/**
 * ⛔ **The audio clip editor's controls** — TASK-055A.
 *
 * ⚠ Trap 8: the seam is tested, the model is tested, and neither proves a
 * producer can reach any of it. These are about the panel's own surface — the
 * three buttons and the one sentence.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

// ⚠ The real catalogue: the rate warning is asserted by its NUMBERS, and a
// stub that answered with the key would make that assertion vacuous.
import '../../../i18n';

import type { AudioEditorView } from '../../../bindings/AudioEditorView';
import { AudioClipEditor } from './AudioClipEditor';
import { resetAudioEditorForTest, useAudioEditor } from '../../../state/audioEditor';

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
}));

/** One open clip, at the session's own rate. */
function open(over: Partial<AudioEditorView> = {}): void {
  useAudioEditor.setState({
    view: {
      clip: 'clip-1',
      sourceId: 'take-1',
      name: 'Vocal 3',
      lengthTicks: 3840,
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
});
