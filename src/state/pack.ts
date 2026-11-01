/**
 * ⛔⛔ **PACK — UP TO 25 ONE-SHOTS FROM ANY OF THE 1,648 INSTRUMENTS** —
 * TASK-382, FR-102A.
 *
 * ▶ Owner, answering TASK-370 (2026-10-30): PACK stays, in the browser — *"up
 * to 25 one-shots from any of the 1,648 instruments, auditioned, swapped and
 * exported"*. MIDI Master's rack (its TASK-149), not a generator.
 *
 * ⛔ **The rack is Rust's** (`wavelyne_app::pack::Rack`, held by the app):
 * the page holds its view — names and lengths, never a sample — and asks for a
 * slot by its position. Every change answers the whole view, so the *n of 25*
 * here is the rack's own count and cannot drift from its refusal.
 *
 * ⚠ **Rendering takes a moment** — a one-shot is a fresh render through MIDI
 * Master's engine — so `busy` says so, and a second press while one is in
 * flight is dropped rather than queued (the add guard `state/plugins.ts` keeps
 * for the same reason).
 */

import { create } from 'zustand';

import type { PackView } from '../bindings/PackView';
import type { Sounded } from '../bindings/Sounded';
import { callBackend, callBackendResult } from '../lib/backend';

import { claimPreview, applyHeard, isStale, previewDeviceRefused } from './preview';

interface PackStore {
  /** What the rack holds, as Rust last said. */
  readonly view: PackView;
  /** ⚠ A render or an export is running. */
  readonly busy: boolean;
  /**
   * ⛔ The last thing to say: a refusal in Rust's words, the page's own
   * *"made no sound"*, or how many files the export wrote.
   */
  readonly said:
    | { readonly kind: 'problem'; readonly text: string }
    | { readonly kind: 'silent' }
    | { readonly kind: 'exported'; readonly files: number }
    | null;
}

/** ⚠ The bound before Rust has answered — MIDI Master's twenty-five. */
const EMPTY: PackView = { slots: [], max: 25 };

export const usePack = create<PackStore>(() => ({ view: EMPTY, busy: false, said: null }));

/** Read the rack, when the browser opens. */
export async function refreshPack(): Promise<void> {
  const view = await callBackend<PackView>('pack_view', {});
  if (view !== undefined) usePack.setState({ view });
}

/**
 * ⚠ **One render or export at a time.** Answers `false` when one is running,
 * and the press is dropped.
 */
async function exclusively(work: () => Promise<void>): Promise<boolean> {
  if (usePack.getState().busy) return false;
  usePack.setState({ busy: true, said: null });
  try {
    await work();
  } finally {
    usePack.setState({ busy: false });
  }
  return true;
}

/**
 * ⛔ **What a changed rack came back as.** ⚠ `null` is Rust's *"that made no
 * sound to keep"* — a render under MIDI Master's silence floor, *"rejected
 * before it reaches the rack"* — and is said in the page's own words.
 */
function absorb(answer: { readonly value?: PackView | null; readonly error?: string }): void {
  if (answer.error !== undefined) {
    usePack.setState({ said: { kind: 'problem', text: answer.error } });
    return;
  }
  if (answer.value === null) {
    usePack.setState({ said: { kind: 'silent' } });
    return;
  }
  if (answer.value !== undefined) usePack.setState({ view: answer.value });
}

/** ⛔ **Add a one-shot of an instrument** to the end of the rack. */
export async function addToPack(typeId: string): Promise<void> {
  await exclusively(async () => {
    absorb(await callBackendResult<PackView | null>('pack_add', { typeId }));
  });
}

/** ⛔ **Swap** — another take of the slot's own instrument, where it was. */
export async function swapSlot(index: number): Promise<void> {
  await exclusively(async () => {
    absorb(await callBackendResult<PackView | null>('pack_swap', { index }));
  });
}

/** Take a slot out. */
export async function removeSlot(index: number): Promise<void> {
  const view = await callBackend<PackView>('pack_remove', { index });
  if (view !== undefined) usePack.setState({ view, said: null });
}

/**
 * ⛔ **Audition a slot** through the browser's own player — its waveform, its
 * playhead, its loop and its reverse — under the same *"the newest press
 * wins"* ticket as every other preview.
 */
export async function playSlot(index: number, label: string): Promise<void> {
  const ticket = claimPreview();
  const played = await callBackend<Sounded>('pack_play', { index });
  // ⚠ No notes to draw: a one-shot is a waveform, like an instrument row's.
  // ⛔ Overtaken stays overtaken — never *"no voice"* (F2P-1).
  const answer = isStale(played) ? played : played === true ? { seconds: 0, shape: NO_CLIP } : null;
  await applyHeard(ticket, label, answer, () => previewDeviceRefused('noVoice'));
}

const NO_CLIP = { notes: [], seconds: 0, lowKey: 0, highKey: 0 };

/**
 * ⛔⛔ **EXPORT** — every one-shot as a WAV, into a folder the producer picks in
 * the operating system's own dialog. ⚠ No path crosses from here: the command
 * takes none. Cancelling the dialog is not an error and says nothing.
 */
export async function exportPack(): Promise<void> {
  await exclusively(async () => {
    const { value, error } = await callBackendResult<number | null>('pack_export', {});
    if (error !== undefined) usePack.setState({ said: { kind: 'problem', text: error } });
    else if (value !== undefined && value !== null) {
      usePack.setState({ said: { kind: 'exported', files: value } });
    }
  });
}

/** ⚠ For a test that needs the rack not to leak between cases. */
export function resetPackForTest(): void {
  usePack.setState({ view: EMPTY, busy: false, said: null });
}
