/**
 * ⛔⛔ **THE OPEN EDITOR FOLLOWS THE PROJECT, AND ONLY THE NEWEST ANSWER LANDS.**
 *
 * ▶ CRS6: `refreshEditor` applied whatever came back. A read for clip A that
 * answered after clip B was opened drew A's notes under B's toolbar, and the
 * next gesture named A's notes against B's source.
 *
 * ▶ CRA1: nothing re-read an open editor after an undo, a redo, a peer's edit
 * or an edit routed through the arrangement. `refreshOpenEditors` is the one
 * call that does — asserted here to reach BOTH editors, because the audio
 * editor's stale view is the one a second trim was computed from.
 *
 * ⚠ **Replies are held open by hand** (`deferred`), so the ORDER they land in
 * is the test's decision rather than the microtask queue's.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { AudioEditorView } from '../bindings/AudioEditorView';
import type { EditorView } from '../bindings/EditorView';
import { emptyClip, fixtureNote } from '../test/editor';

type Reply = { value?: unknown; error?: string };

/** Every read asked for, in order, each with the handle that answers it. */
const reads = vi.hoisted(
  () => [] as { name: string; args: Record<string, unknown>; answer: (reply: Reply) => void }[],
);

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(
    (name: string, args: Record<string, unknown>) =>
      new Promise<Reply>((resolve) => {
        reads.push({ name, args, answer: resolve });
      }),
  ),
  hasBackend: vi.fn(() => true),
}));

const { openClip, refreshEditor, refreshOpenEditors, resetEditorForTest, useEditor } =
  await import('./editor');
const { resetAudioEditorForTest, useAudioEditor } = await import('./audioEditor');

/** Lets every settled promise run its continuation. */
async function settle(): Promise<void> {
  for (let turn = 0; turn < 5; turn += 1) await Promise.resolve();
}

function clip(id: string, noteId: string): EditorView {
  return emptyClip({ clip: id, sourceId: `${id}-source`, notes: [fixtureNote({ id: noteId })] });
}

function audio(over: Partial<AudioEditorView> = {}): AudioEditorView {
  return {
    clip: 'audio-1',
    sourceId: 'take-1',
    name: 'Vocal',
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

beforeEach(() => {
  reads.length = 0;
  resetEditorForTest();
  resetAudioEditorForTest();
});

describe('⛔ CRS6 — a re-read lands only on the clip it asked about', () => {
  it('⛔ a refresh for clip A that answers after clip B opened changes nothing', async () => {
    useEditor.setState({ view: clip('clip-a', 'note-a') });

    const refreshing = refreshEditor();
    const opening = openClip('clip-b');
    expect(reads.map((read) => read.args.clip)).toEqual(['clip-a', 'clip-b']);

    // B opens first…
    reads[1]?.answer({ value: clip('clip-b', 'note-b') });
    await opening;
    expect(useEditor.getState().view?.clip).toBe('clip-b');

    // …and A's slow answer lands after it.
    reads[0]?.answer({ value: clip('clip-a', 'note-a') });
    await refreshing;
    expect(useEditor.getState().view?.clip).toBe('clip-b');
    expect(useEditor.getState().view?.notes.map((note) => note.id)).toEqual(['note-b']);
  });

  it('⛔ of two reads of the same clip, the OLDER answer landing last is dropped', async () => {
    useEditor.setState({ view: clip('clip-a', 'first') });

    const older = refreshEditor();
    const newer = refreshEditor();
    reads[1]?.answer({ value: clip('clip-a', 'newest') });
    await newer;
    reads[0]?.answer({ value: clip('clip-a', 'stale') });
    await older;

    expect(useEditor.getState().view?.notes.map((note) => note.id)).toEqual(['newest']);
  });

  it('⛔ a Pattern Rack row’s PART re-reads as itself, and one part is not another', async () => {
    // ⛔ TASK-387B: a part has no clip (`clip: null`), so the re-read names the
    // part — and two parts both being "no clip" must not read as the same notes.
    const part = (source: string, noteId: string): EditorView =>
      emptyClip({
        clip: null,
        sourceId: source,
        track: 'keys',
        notes: [fixtureNote({ id: noteId })],
      });
    useEditor.setState({ view: part('part-a', 'before') });
    const refreshing = refreshEditor();
    expect(reads[0]?.args, 'a part was re-read as a clip').toEqual({
      part: { source: 'part-a', track: 'keys' },
      ghostOf: { of: 'none' },
    });
    // ⚠ Another part opens before the first answer lands: that answer is dropped.
    useEditor.setState({ view: part('part-b', 'other') });
    reads[0]?.answer({ value: part('part-a', 'stale') });
    await refreshing;
    expect(useEditor.getState().view?.sourceId).toBe('part-b');
  });

  it('⚠ the negative control — a lone refresh still lands', async () => {
    // ⛔ Without this, both cases above pass on a refresh that never applies
    // anything at all.
    useEditor.setState({ view: clip('clip-a', 'before') });
    const refreshing = refreshEditor();
    reads[0]?.answer({ value: clip('clip-a', 'after') });
    await refreshing;
    expect(useEditor.getState().view?.notes.map((note) => note.id)).toEqual(['after']);
  });
});

describe('⛔ CRA1 — `refreshOpenEditors` re-reads whichever editor is open', () => {
  it('⛔ re-reads the piano roll AND the audio editor', async () => {
    useEditor.setState({ view: clip('clip-a', 'before') });
    useAudioEditor.setState({ view: audio({ lengthTicks: 3840 }) });

    const refreshing = refreshOpenEditors();
    await settle();
    const names = reads.map((read) => read.name).sort();
    expect(names).toEqual(['audio_editor_view', 'editor_view']);

    for (const read of reads) {
      read.answer(
        read.name === 'editor_view'
          ? { value: clip('clip-a', 'after-undo') }
          : { value: audio({ lengthTicks: 1920 }) },
      );
    }
    await refreshing;
    await settle();

    expect(useEditor.getState().view?.notes.map((note) => note.id)).toEqual(['after-undo']);
    expect(useAudioEditor.getState().view?.lengthTicks).toBe(1920);
  });

  it('⚠ asks for nothing when nothing is open', async () => {
    await refreshOpenEditors();
    expect(reads).toHaveLength(0);
  });
});
