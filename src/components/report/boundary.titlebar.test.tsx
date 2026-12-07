/**
 * ⛔⛔ **A RENDER THROW MUST NOT TAKE THE ✕ WITH IT** — CRB17.
 *
 * ▶ The boundary sat outside `App`, in `main.tsx`, so a throw anywhere in the
 * frame replaced the WHOLE application with the report — titlebar included.
 * The window is borderless: with no titlebar there is no ✕, no − and nothing
 * to drag, and when the same render threw again after *Dismiss* the producer
 * was left with a window they could only kill from the task manager.
 *
 * ⚠ These render the application exactly as `main.tsx` does — `App` inside the
 * outer boundary — with the frame made to throw, and assert on what is left.
 */

import { render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from 'vitest';

import '../../i18n';

import App from '../../App';
import { PanelWindow } from '../layout/PanelWindow';
import { ErrorBoundary } from './ErrorBoundary';
import { acceptEula } from '../../state/eula';
import { resetPreferencesForTest, usePreferences } from '../../state/preferences';

vi.mock('../../lib/backend', () => ({
  hasBackend: () => false,
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined, error: undefined })),
}));

// ⚠ The frame is what throws: it is the thing that holds every panel, and a
// panel is what a producer reports as "went blank".
vi.mock('../layout/AppFrame', () => ({
  AppFrame: () => {
    throw new Error('the mixer panel could not render');
  },
}));

// ⚠ And in a detached window, the region's contents are what throws.
vi.mock('../layout/regionContent', () => ({
  contentFor: () => {
    const Throws = (): never => {
      throw new Error('the mixer panel could not render');
    };
    return <Throws />;
  },
}));

let consoleError: Mock<typeof console.error>;

beforeEach(() => {
  resetPreferencesForTest();
  acceptEula();
  usePreferences.setState({ updateCheckAsked: true });
  // React logs every caught error; silenced so a passing run is quiet.
  consoleError = vi.spyOn(console, 'error').mockImplementation(() => undefined);
});

afterEach(() => {
  consoleError.mockRestore();
});

describe('a render throw inside the frame', () => {
  it('shows the report', () => {
    render(
      <ErrorBoundary>
        <App />
      </ErrorBoundary>,
    );
    expect(screen.getByTestId('report')).toBeInTheDocument();
  });

  it('⛔ leaves the titlebar, and its close button, in the window', () => {
    render(
      <ErrorBoundary>
        <App />
      </ErrorBoundary>,
    );
    expect(screen.getByTestId('titlebar')).toBeInTheDocument();
    expect(screen.getByTestId('window-controls')).toBeInTheDocument();
  });

  it('⛔ draws the report below the titlebar, so the scrim does not cover ✕', () => {
    render(
      <ErrorBoundary>
        <App />
      </ErrorBoundary>,
    );
    // ⚠ jsdom has no layout, so the contract is the attribute the stylesheet
    // keys `top: var(--titlebar-height)` off — see `modal.css`.
    expect(screen.getByTestId('report-scrim')).toHaveAttribute('data-below-titlebar', 'app');
  });
});

describe('a render throw inside a detached panel', () => {
  it('⛔ leaves the panel bar — the only way to move the window or put it back', () => {
    render(
      <ErrorBoundary>
        <PanelWindow region="mixer" />
      </ErrorBoundary>,
    );
    expect(screen.getByTestId('report')).toBeInTheDocument();
    expect(screen.getByTestId('panel-titlebar')).toBeInTheDocument();
    expect(screen.getByTestId('panel-attach')).toBeInTheDocument();
    expect(screen.getByTestId('report-scrim')).toHaveAttribute('data-below-titlebar', 'panel');
  });
});
