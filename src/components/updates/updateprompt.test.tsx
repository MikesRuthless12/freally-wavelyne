/**
 * ⛔⛔ **THE LAUNCH UPDATE OFFER HAS SOMEWHERE TO BE DRAWN** — TASK-128, § F-32.
 *
 * ▶ **This project's signature defect again**: `checkAtLaunch()` has run from
 * `main.tsx` since TASK-128 and has set the `found` phase correctly the whole
 * time — and the only component rendering that phase was the Settings panel. An
 * opted-in producer was offered an update that appeared **nowhere** unless they
 * independently opened Settings and scrolled to Updates. Every layer reported
 * success.
 *
 * ⛔ So these assertions are about what reaches the *screen*, through the real
 * store, not about the store's shape — `state/updates.test.ts` already owns
 * that and owning it twice is how the two stop agreeing.
 */

import { render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import '../../i18n';

import type { UpdateOffer } from '../../bindings/UpdateOffer';
import { installUpdate, useUpdates } from '../../state/updates';

import { UpdatePrompt } from './UpdatePrompt';

const OFFER: UpdateOffer = {
  version: '1.0.0',
  date: '2026-09-16T10:00:00Z',
  notes: 'Fixed: the piano roll lost ghost notes.\nNew: the Pattern Rack.',
  declaredBytes: 48 * 1024 * 1024,
};

afterEach(() => {
  useUpdates.setState({ phase: { kind: 'idle' } });
});

describe('UpdatePrompt', () => {
  it('draws nothing at all when nothing has been asked', () => {
    render(<UpdatePrompt />);
    expect(screen.queryByTestId('update-prompt')).toBeNull();
  });

  /**
   * ⛔⛔ **THE ONE THIS FILE EXISTS FOR.** Before `UpdatePrompt` was mounted
   * this passed for the store and failed for the producer.
   */
  it('puts the offer on screen when the launch check found one', () => {
    useUpdates.setState({ phase: { kind: 'found', offer: OFFER, reason: 'launch' } });
    render(<UpdatePrompt />);

    expect(screen.getByTestId('update-prompt')).toBeTruthy();
    expect(screen.getByTestId('update-prompt-version').textContent).toContain('1.0.0');
    // ⚠ The short list of what changed — the reason a producer says yes.
    expect(screen.getByTestId('update-prompt-notes').textContent).toContain('Pattern Rack');
    expect(screen.getByTestId('update-prompt-notes').textContent).toContain('ghost notes');
    expect(screen.getByTestId('update-prompt-install')).toBeTruthy();
    expect(screen.getByTestId('update-prompt-not-now')).toBeTruthy();
  });

  /**
   * ⚠ A pressed check is answered where the producer is already looking. A
   * modal over that interrupts somebody with the answer they just asked for.
   */
  it('stays out of the way when the producer pressed Check in Settings', () => {
    useUpdates.setState({ phase: { kind: 'found', offer: OFFER, reason: 'pressed' } });
    render(<UpdatePrompt />);
    expect(screen.queryByTestId('update-prompt')).toBeNull();
  });

  /**
   * ⛔ **Notes are text, never markup.** They come off the network; a release
   * note that can inject into the page can do anything the page can.
   */
  it('renders a release note containing markup as text', () => {
    useUpdates.setState({
      phase: {
        kind: 'found',
        offer: { ...OFFER, notes: '<img src=x onerror="alert(1)">' },
        reason: 'launch',
      },
    });
    render(<UpdatePrompt />);

    const notes = screen.getByTestId('update-prompt-notes');
    expect(notes.textContent).toBe('<img src=x onerror="alert(1)">');
    expect(notes.querySelector('img')).toBeNull();
  });

  // ⚠ A release published with a typo in `pub_date` would otherwise print the
  // literal text "Invalid Date" under the version on every producer's machine.
  it('drops the date line rather than printing Invalid Date', () => {
    useUpdates.setState({
      phase: { kind: 'found', offer: { ...OFFER, date: 'yesterday' }, reason: 'launch' },
    });
    render(<UpdatePrompt />);
    expect(screen.queryByTestId('update-prompt-date')).toBeNull();
  });

  it('says how large the download is claimed to be, and says when it does not know', () => {
    useUpdates.setState({ phase: { kind: 'found', offer: OFFER, reason: 'launch' } });
    const { unmount } = render(<UpdatePrompt />);
    expect(screen.getByTestId('update-prompt-size').textContent).toContain('48 MB');
    unmount();

    useUpdates.setState({
      phase: { kind: 'found', offer: { ...OFFER, declaredBytes: null }, reason: 'launch' },
    });
    render(<UpdatePrompt />);
    expect(screen.getByTestId('update-prompt-size').textContent).toMatch(/does not say/i);
  });

  /**
   * ⚠ **On Windows the application does not come back from `update_install`** —
   * the installer exits it. A dialog that unmounted on press would leave the
   * producer looking at an app that appears to have ignored them.
   */
  it('stays up while installing a launch offer', () => {
    useUpdates.setState({ phase: { kind: 'installing', reason: 'launch' } });
    render(<UpdatePrompt />);
    expect(screen.getByTestId('update-prompt')).toBeTruthy();
    expect(screen.getByTestId('update-prompt-busy')).toBeTruthy();
    expect(screen.queryByTestId('update-prompt-install')).toBeNull();
  });

  /**
   * ⛔⛔ **AND IT DOES NOT APPEAR OVER A PRESSED ONE.**
   *
   * ▶ The `installing` clause used to be unconditional, so pressing *Install*
   * on the inline offer in Settings put this scrim over the whole application —
   * the precise interruption this module's header says must not happen for a
   * pressed check, and on top of `UpdatesSection`'s own busy line, which renders
   * for the same phase. ⚠ Every other case here drives `found`; this is the
   * only one that can see it, because the bug was in the clause that ignores
   * `found` altogether.
   */
  it('⛔⛔ draws nothing while installing a check the producer pressed', () => {
    useUpdates.setState({ phase: { kind: 'installing', reason: 'pressed' } });
    render(<UpdatePrompt />);
    expect(
      screen.queryByTestId('update-prompt-scrim'),
      'a modal scrim covered the application for a check made from Settings',
    ).toBeNull();
    expect(screen.queryByTestId('update-prompt')).toBeNull();
  });

  /**
   * ⛔ **The reason survives the press**, which is what makes the case above
   * reachable at all. ⚠ `installUpdate` reads it off the offer being
   * installed rather than taking it as an argument — two callers passing it by
   * hand is two places to pass the wrong one.
   */
  it('⛔ carries the check reason from the offer onto the install', async () => {
    useUpdates.setState({ phase: { kind: 'found', offer: OFFER, reason: 'pressed' } });
    await installUpdate();
    expect(useUpdates.getState().phase).toMatchObject({
      kind: 'installing',
      reason: 'pressed',
    });
  });
});
