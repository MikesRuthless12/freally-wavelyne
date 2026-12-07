/**
 * ⛔⛔ **THE UPDATE PROMPT HAS A CALLER** — TASK-128, § F-32.
 *
 * ▶ **A test is not a caller.** `updateprompt.test.tsx` renders `UpdatePrompt`
 * itself, so every one of its assertions would still pass with the component
 * mounted nowhere — which is precisely the state the application shipped in:
 * `checkAtLaunch()` set the `found` phase correctly and no component in the
 * tree drew it.
 *
 * ⛔ So this renders the **real `App`** and asks whether an opted-in producer
 * actually sees the offer. It is the only shape of test that can fail when a
 * correct component is mounted by nobody.
 */

import { render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { UpdateOffer } from '../../bindings/UpdateOffer';

vi.mock('../../lib/backend', () => ({
  hasBackend: () => true,
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined, error: undefined })),
}));

const { default: App } = await import('../../App');
const { useUpdates } = await import('../../state/updates');
const { acceptEula } = await import('../../state/eula');

const OFFER: UpdateOffer = {
  version: '1.0.0',
  date: '2026-09-16T10:00:00Z',
  notes: 'Fixed: markers could be put on and never taken off.\nNew: the Pattern Rack.',
  declaredBytes: 48 * 1024 * 1024,
};

beforeEach(() => {
  // ⚠ Nothing may sit over the agreement gate, so the producer has to be past
  // it before this question can be asked at all.
  acceptEula();
});

afterEach(() => {
  useUpdates.setState({ phase: { kind: 'idle' } });
});

describe('the launch update offer, in the real application', () => {
  it('is nowhere to be seen when there is no offer', () => {
    render(<App />);
    expect(screen.queryByTestId('update-prompt')).toBeNull();
  });

  /**
   * ⛔⛔ **THE ASSERTION THAT WAS MISSING.** Before `App` mounted
   * `UpdatePrompt`, this failed while every other layer reported success.
   */
  it('reaches the screen when the launch check found one', () => {
    useUpdates.setState({ phase: { kind: 'found', offer: OFFER, reason: 'launch' } });
    render(<App />);

    expect(screen.getByTestId('update-prompt')).toBeTruthy();
    expect(screen.getByTestId('update-prompt-version').textContent).toContain('1.0.0');
    expect(screen.getByTestId('update-prompt-notes').textContent).toContain('Pattern Rack');
    expect(screen.getByTestId('update-prompt-install')).toBeTruthy();
    expect(screen.getByTestId('update-prompt-not-now')).toBeTruthy();
  });

  // ⚠ Settings answers a pressed check where the producer is already looking.
  it('does not interrupt a check the producer pressed', () => {
    useUpdates.setState({ phase: { kind: 'found', offer: OFFER, reason: 'pressed' } });
    render(<App />);
    expect(screen.queryByTestId('update-prompt')).toBeNull();
  });
});
