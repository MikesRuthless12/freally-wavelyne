/**
 * The Listen light (TASK-405; Handscore's PRD FR-165): on exactly while the bridge's input is open
 * — the bridge's own word, not the page's wish — with an icon and its word, never colour alone; a
 * status region that is always there, so its coming on and going off is heard.
 *
 * ▶ Carried from Freally Handscore's `src/components/Listen/ListenLight.test.tsx` at `7949472`.
 */

import { act, cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import '../../../i18n';
import { CLOSED, resetListen, useListen } from '../../../score/state/listen';
import { ListenLight } from './ListenLight';

afterEach(() => {
  cleanup();
  resetListen();
});

describe('the Listen light', () => {
  it('is an empty status while the input is closed', () => {
    render(<ListenLight />);
    const light = screen.getByRole('status');
    expect(light.dataset.open).toBe('false');
    expect(light.textContent).toBe('');
    expect(light.querySelector('svg')).toBeNull();
    expect(light.getAttribute('aria-live')).toBe('polite');
  });

  it('says Listening, with its icon, exactly while the bridge says the input is open', () => {
    render(<ListenLight />);
    const light = screen.getByRole('status');
    act(() => useListen.setState({ status: { ...CLOSED, open: true, purpose: 'dialog' } }));
    expect(light.dataset.open).toBe('true');
    expect(light.textContent).toBe('Listening');
    expect(light.querySelector('svg')?.getAttribute('aria-hidden')).toBe('true');
    // The page asking for it is not the bridge opening it: only the status lights it.
    act(() => useListen.setState({ status: CLOSED, wanted: 'dialog' }));
    expect(light.textContent).toBe('');
    expect(screen.getByRole('status')).toBe(light);
  });

  it('takes the test id its place gives it', () => {
    render(<ListenLight testId="lesson-bar-light" />);
    expect(screen.getByTestId('lesson-bar-light')).toBe(screen.getByRole('status'));
  });
});
