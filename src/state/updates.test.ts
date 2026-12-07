/**
 * ⛔⛔ **THE UPDATER'S PHASE MACHINE, DRIVEN — TASK-137.**
 *
 * ▶ `src/state/updates.ts` shipped with **no test file at all**, and the one
 * assertion that claimed to cover it could not fail. `updater_optin.spec.ts`
 * checks that neither `updates-current` nor `updates-offer` is on the page after
 * a launch, and calls that proof that a refusal and an "up to date" are kept
 * apart — but Playwright runs with no Tauri backend, so `check()` returns at
 * `value === undefined` and never reaches the branch being tested. Folding the
 * two answers together left that spec green.
 *
 * ⛔ **So the discrimination is asserted here, where the backend can be made to
 * answer.** The one lie this feature could tell is claiming to have reached the
 * internet on a day it did not, and the thing that prevents it is a `return`
 * placed before the "last checked" stamp — a single line, previously guarded by
 * nothing.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { UpdateOffer } from '../bindings/UpdateOffer';

const { callBackendResult } = vi.hoisted(() => ({ callBackendResult: vi.fn() }));

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn(),
  callBackendResult,
  hasBackend: () => true,
}));

const { checkAtLaunch, checkForUpdates, installUpdate, useUpdates } = await import('./updates');
const { usePreferences } = await import('./preferences');

const OFFER: UpdateOffer = {
  version: '1.1.0',
  date: '2026-10-01T00:00:00Z',
  notes: 'Nothing that matters.',
  declaredBytes: 1024,
};

/** What the last-checked stamp says right now. */
function stamp(): string | null {
  return usePreferences.getState().updateLastChecked;
}

describe('the updater, from the page', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useUpdates.setState({ phase: { kind: 'idle' } });
    usePreferences.getState().update({ updateLastChecked: null });
  });

  it('⛔⛔ a REFUSAL leaves the panel silent and the stamp unwritten', async () => {
    // ▶ The launch check with the opt-in off. Rust never opened a socket, so
    // nothing may suggest it did — not a sentence, and above all not a date.
    callBackendResult.mockResolvedValue({ value: { kind: 'refused' }, error: undefined });

    await checkAtLaunch();

    expect(useUpdates.getState().phase).toEqual({ kind: 'idle' });
    expect(stamp(), 'a refusal must never stamp a date the app did not earn').toBeNull();
  });

  it('⛔⛔ an UP TO DATE says so and DOES stamp the date', async () => {
    // ⚠ The other half of the pair above, and the reason folding them is a lie:
    // this one really did reach the internet.
    callBackendResult.mockResolvedValue({ value: { kind: 'upToDate' }, error: undefined });

    await checkForUpdates();

    expect(useUpdates.getState().phase).toEqual({ kind: 'upToDate' });
    expect(stamp()).not.toBeNull();
  });

  it('⛔ the two answers are therefore distinguishable — the stamp is the tell', async () => {
    // ⛔ **The anti-vacuity assertion.** Fold `refused` into `upToDate` in
    // `updates.ts` and this fails, which is exactly what the Playwright spec
    // could not do. It compares the two runs rather than either one alone, so it
    // cannot be satisfied by both branches doing the same thing.
    callBackendResult.mockResolvedValue({ value: { kind: 'refused' }, error: undefined });
    await checkAtLaunch();
    const afterRefusal = { phase: useUpdates.getState().phase, stamped: stamp() !== null };

    callBackendResult.mockResolvedValue({ value: { kind: 'upToDate' }, error: undefined });
    await checkForUpdates();
    const afterCheck = { phase: useUpdates.getState().phase, stamped: stamp() !== null };

    expect(afterRefusal).not.toEqual(afterCheck);
    expect(afterRefusal.stamped).toBe(false);
    expect(afterCheck.stamped).toBe(true);
  });

  it('carries the offer through when one is found', async () => {
    callBackendResult.mockResolvedValue({
      value: { kind: 'found', offer: OFFER },
      error: undefined,
    });

    await checkForUpdates();

    expect(useUpdates.getState().phase).toEqual({ kind: 'found', offer: OFFER, reason: 'pressed' });
    expect(stamp()).not.toBeNull();
  });

  it('⚠ says why when the check fails, rather than looking like a dead button', async () => {
    callBackendResult.mockResolvedValue({ value: undefined, error: 'no route to host' });

    await checkForUpdates();

    expect(useUpdates.getState().phase).toEqual({ kind: 'failed', reason: 'no route to host' });
    expect(stamp(), 'a check that never completed has not reached anything').toBeNull();
  });

  it('⚠ goes back to idle with no backend at all — nothing is wrong, nothing was asked', async () => {
    // ⚠ `vite dev` and Playwright. This is the branch the e2e spec was actually
    // exercising while claiming to exercise the refusal.
    callBackendResult.mockResolvedValue({ value: undefined, error: undefined });

    await checkForUpdates();

    expect(useUpdates.getState().phase).toEqual({ kind: 'idle' });
    expect(stamp()).toBeNull();
  });

  it('asks with the reason it was called for, and never decides for itself', async () => {
    // ⛔ The page asks; Rust decides. What matters here is that the launch path
    // cannot present itself as a press — that would be a lie that opens a
    // socket. See `wavelyne_app::update::may_check`.
    callBackendResult.mockResolvedValue({ value: { kind: 'refused' }, error: undefined });
    await checkAtLaunch();
    expect(callBackendResult).toHaveBeenLastCalledWith('update_check', { reason: 'launch' });

    callBackendResult.mockResolvedValue({ value: { kind: 'upToDate' }, error: undefined });
    await checkForUpdates();
    expect(callBackendResult).toHaveBeenLastCalledWith('update_check', { reason: 'pressed' });
  });

  it('⛔ a failed install is a failure with its reason, not a silent return to idle', async () => {
    callBackendResult.mockResolvedValue({ value: undefined, error: 'the disk is full' });

    await installUpdate();

    expect(useUpdates.getState().phase).toEqual({ kind: 'failed', reason: 'the disk is full' });
  });

  it('shows "installing" before it awaits, because Windows never comes back', async () => {
    // ⚠ On Windows the NSIS installer exits the application mid-await. If the
    // phase were set afterwards, the last thing on screen would be a button that
    // looks unpressed.
    let release: (() => void) | undefined;
    const inFlight = new Promise<void>((resolve) => {
      release = resolve;
    });
    callBackendResult.mockImplementation(async () => {
      await inFlight;
      return { value: undefined, error: undefined };
    });

    const running = installUpdate();
    expect(useUpdates.getState().phase).toMatchObject({ kind: 'installing' });

    release?.();
    await running;
  });
});
