/**
 * ⛔⛔ **AN EXPORT THAT IS REFUSED SAYS WHY** — review item 9, 2026-09-25.
 *
 * ▶ `exportCompanion()` awaited `callBackendResult('export_companion')` and
 * threw the `{ error }` away. Every refusal the export makes — a song past ten
 * minutes, more than the machine can set aside, a folder that cannot be
 * written, a full disk — was a sentence Rust wrote and nobody read: the
 * producer pressed *Export companion folder* and nothing happened. ⚠ The owner's
 * decision was a refusal *"up front, with a clear message"*; a message nobody
 * sees is not one.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

const answers = vi.hoisted(() => [] as { value?: unknown; error?: string }[]);

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve(answers.shift() ?? {})),
  hasBackend: vi.fn(() => true),
}));

const { exportCompanion, useProject } = await import('./project');

const TOO_LONG =
  'the song runs 11 min 00 s with its tail, and 10 minutes is the longest export Wavelyne renders at once, at any sample rate';

beforeEach(() => {
  answers.length = 0;
  useProject.setState({ problem: undefined });
});

describe('⛔⛔ the companion export, refused', () => {
  it('⛔ puts the refusal where the File menu shows a problem', async () => {
    answers.push({ error: TOO_LONG });
    await exportCompanion();
    expect(
      useProject.getState().problem?.message,
      'the refusal was thrown away — the producer pressed Export and nothing happened',
    ).toBe(TOO_LONG);
    // ⚠ Not a project file, so no *open read-only* button beside it.
    expect(useProject.getState().problem?.path).toBeUndefined();
  });

  it('a cancelled picker says nothing and clears nothing', async () => {
    // ⚠ `null` is the producer pressing Escape in the folder picker.
    useProject.setState({ problem: { message: 'an older refusal' } });
    answers.push({ value: null });
    await exportCompanion();
    expect(useProject.getState().problem?.message).toBe('an older refusal');
  });

  it('an export that lands clears the refusal before it', async () => {
    answers.push({ error: TOO_LONG });
    await exportCompanion();
    answers.push({
      value: { folder: 'C:/Exports/Song.wavelyne.export', master: true, stems: 2, midi: 1 },
    });
    await exportCompanion();
    expect(useProject.getState().problem).toBeUndefined();
  });
});
