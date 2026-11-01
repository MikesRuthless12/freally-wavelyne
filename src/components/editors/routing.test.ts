/**
 * ⛔ **The routing rule** — TASK-055A, FR-021.
 *
 * *"One routing rule, in one place."* These assert that it IS one place: which
 * editor a clip opens, and that opening one closes the other.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import { editorFor, openEditorFor } from './routing';
import { callBackendResult } from '../../lib/backend';
import { resetEditorForTest, useEditor } from '../../state/editor';
import { resetAudioEditorForTest, useAudioEditor } from '../../state/audioEditor';

vi.mock('../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn((name: string) => {
    if (name === 'editor_view') {
      return Promise.resolve({
        value: {
          clip: 'clip-midi',
          sourceId: 'pattern',
          name: 'Verse',
          lengthTicks: 3840,
          startTick: 0,
          ppq: 960,
          notes: [],
          ccLanes: [],
          scale: { root: 0, kind: 'chromatic' },
          truncated: false,
          placements: 1,
        },
        error: undefined,
      });
    }
    if (name === 'audio_editor_view') {
      return Promise.resolve({
        value: {
          clip: 'clip-audio',
          sourceId: 'take',
          name: 'Vocal',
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
        },
        error: undefined,
      });
    }
    return Promise.resolve({ value: undefined, error: 'no such command' });
  }),
}));

describe('which editor a clip opens', () => {
  beforeEach(() => {
    resetEditorForTest();
    resetAudioEditorForTest();
  });

  it('sends an audio clip to the waveform editor and a MIDI clip to the roll', () => {
    expect(editorFor({ id: 'a', content: 'audio' })).toBe('audio');
    expect(editorFor({ id: 'b', content: 'midi' })).toBe('roll');
  });

  it('⛔ sends a MIDI clip on a DRUM-KIT track to the grid', () => {
    // ⛔ The third answer, and this function is the only place any of them is
    // decided — TASK-057. The kit is the TRACK's, so every clip on a drum
    // track opens the grid.
    expect(editorFor({ id: 'c', content: 'midi', drumKit: true })).toBe('drums');
  });

  it('⛔ opens nothing for a blank clip — there is no take in it yet', () => {
    // ⛔ Owner instruction, 2026-08-29. A drawn span has no waveform to edit
    // and no pattern to draw notes in. ⚠ Before this it fell through to the
    // roll, which would have opened a piano roll on an audio clip.
    expect(editorFor({ id: 'blank', content: 'blank' })).toBe('none');
    // ⚠ And the drum-kit flag does not rescue it: the clip is what decides.
    expect(editorFor({ id: 'blank', content: 'blank', drumKit: true })).toBe('none');
  });

  it('⚠ a drum-kit flag does not turn an AUDIO clip into a drum grid', () => {
    // ⚠ An audio clip on a track somebody marked as a kit is still audio.
    // Testing `content` first is what makes that true, and this says so.
    expect(editorFor({ id: 'd', content: 'audio', drumKit: true })).toBe('audio');
  });

  it('opens the waveform editor for an audio clip', async () => {
    await openEditorFor({ id: 'clip-audio', content: 'audio' });
    expect(useAudioEditor.getState().view?.clip).toBe('clip-audio');
  });

  it('opens the roll for a MIDI clip', async () => {
    await openEditorFor({ id: 'clip-midi', content: 'midi' });
    expect(useEditor.getState().view?.clip).toBe('clip-midi');
  });

  it('⛔⛔ opens a Pattern Rack row’s PART — the roll, or the grid for a kit', async () => {
    // ⛔ TASK-387B (owner, 2026-10-31: *"when i go to edit a Guitar … the
    // button does nothing"*). A part has no clip: the editor is asked for the
    // notes on the row's track, through the same one routing rule.
    expect(editorFor({ id: 'part-1', content: 'part' })).toBe('roll');
    expect(editorFor({ id: 'part-1', content: 'part', drumKit: true })).toBe('drums');
    const asked = vi.mocked(callBackendResult);
    asked.mockClear();
    await openEditorFor({ id: 'part-1', content: 'part', track: 'track-1' });
    expect(asked).toHaveBeenCalledWith('editor_view', {
      part: { source: 'part-1', track: 'track-1' },
      ghostOf: { of: 'none' },
    });
    expect(useEditor.getState().view, 'the part did not open').toBeDefined();
    // ⚠ A part with no track is a caller's bug: refused, never guessed.
    expect(await openEditorFor({ id: 'part-1', content: 'part' })).toBe(false);
  });

  it('closes the roll when a waveform opens, and the other way round', async () => {
    // ⛔ The Editor region draws ONE panel. Two stores both holding a view
    // leaves the hidden editor's clip open behind it, so an edit made
    // afterwards lands on a clip nobody can see.
    await openEditorFor({ id: 'clip-midi', content: 'midi' });
    await openEditorFor({ id: 'clip-audio', content: 'audio' });
    expect(useEditor.getState().view).toBeUndefined();
    expect(useAudioEditor.getState().view).toBeDefined();

    await openEditorFor({ id: 'clip-midi', content: 'midi' });
    expect(useAudioEditor.getState().view).toBeUndefined();
    expect(useEditor.getState().view).toBeDefined();
  });
});
