/**
 * ⛔ **What the audio editor has open, and what it is doing to it** — TASK-055A.
 *
 * ⚠ **The samples are NOT here, and neither are the peaks.** The view arrives
 * from the backend and the peaks come from the cache the arrangement fills, by
 * source. A store that kept its own copy of either would be a second opinion
 * about the audio — the defect Build Philosophy § 5 is written against — and a
 * second read of every file for a picture already in memory.
 *
 * ⚠ **It is a SECOND store rather than a mode of `editor.ts`** because the two
 * editors share no state at all: one has a pitch scroll, a fold and a selection
 * of notes, the other a frame offset and an envelope. One store carrying both
 * would be one where half the fields are always meaningless, and every reader
 * would have to know which half.
 */

import { create } from 'zustand';

import type { AudioEditorEdit } from '../bindings/AudioEditorEdit';
import type { AudioEditorView } from '../bindings/AudioEditorView';
import { callBackendResult } from '../lib/backend';
import { absorb } from './seam';

interface AudioEditorState {
  /** What is open, or `undefined` when nothing is. */
  readonly view: AudioEditorView | undefined;
  /** ⛔ A refusal, in the producer's words. ⚠ Cleared by the next success. */
  readonly problem: string | undefined;
}

export const useAudioEditor = create<AudioEditorState>(() => ({
  view: undefined,
  problem: undefined,
}));

/**
 * Opens one audio clip.
 *
 * ⚠ Called by the routing rule, not by a surface — see
 * `components/editors/routing.ts`.
 */
export async function openAudioClip(clip: string): Promise<boolean> {
  const { value, error } = await callBackendResult<AudioEditorView>('audio_editor_view', {
    clip,
  });
  if (error !== undefined) {
    useAudioEditor.setState({ problem: error });
    return false;
  }
  if (value === undefined) return false;
  useAudioEditor.setState({ view: value, problem: undefined });
  return true;
}

/** Closes it. */
export function closeAudioEditor(): void {
  useAudioEditor.setState({ view: undefined, problem: undefined });
}

/** Dismisses the refusal. */
export function dismissEditorProblem(): void {
  useAudioEditor.setState({ problem: undefined });
}

/**
 * ⛔ **One edit, one operation, one press of undo.**
 *
 * ⚠ Re-reads the view afterwards rather than patching the store's copy: the
 * backend is what the project says, and a store that guessed what its own edit
 * did would disagree with it the first time one was refused.
 */
export async function audioEdit(change: AudioEditorEdit): Promise<boolean> {
  const { value, error } = await callBackendResult<Parameters<typeof absorb>[0]>(
    'audio_editor_edit',
    { edit: change },
  );
  if (error !== undefined) {
    useAudioEditor.setState({ problem: error });
    return false;
  }
  if (value === undefined) return false;
  absorb(value);
  const open = useAudioEditor.getState().view;
  if (open !== undefined) await openAudioClip(open.clip);
  return true;
}

/** ⚠ Tests only. */
export function resetAudioEditorForTest(): void {
  useAudioEditor.setState({ view: undefined, problem: undefined });
}
