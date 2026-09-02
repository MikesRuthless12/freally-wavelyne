/**
 * The location bar — EXP-02, and § 2 rules 4 and 6.
 *
 * ⛔ **The spec's own "prove it" is the last test here**: open a folder, Back,
 * Forward, then a *different* folder from home — Forward is disabled. That is
 * rule 2 arriving at the UI, and it is the one a bar drawn from a stack passes
 * by accident and a bar drawn from the wrong state fails.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { useState } from 'react';

import '../../i18n';

import { LocationBar } from './LocationBar';
import {
  current,
  goBack,
  forward,
  initialHistory,
  navigate,
  type Destination,
  type History,
} from './navigation';

const nameOf = (d: Destination): string =>
  d.kind === 'categories' ? 'Categories' : d.kind === 'folder' ? d.rootId : d.category;

/** A harness that owns the history the way the pane will. */
function Harness() {
  const [history, setHistory] = useState<History>(initialHistory());
  return (
    <div>
      <LocationBar
        history={history}
        name={nameOf(current(history))}
        onBack={() => setHistory((h) => goBack(h))}
        onForward={() => setHistory((h) => forward(h))}
      />
      <button onClick={() => setHistory((h) => navigate(h, { kind: 'folder', rootId: 'alpha' }))}>
        open alpha
      </button>
      <button onClick={() => setHistory((h) => navigate(h, { kind: 'folder', rootId: 'beta' }))}>
        open beta
      </button>
    </div>
  );
}

const backButton = () => screen.getByRole('button', { name: /back/i });
const forwardButton = () => screen.getByRole('button', { name: /forward/i });

describe('rule 4 — both arrows are always drawn, disabled at the ends', () => {
  it('draws both at home and disables both', () => {
    render(
      <LocationBar
        history={initialHistory()}
        name="Categories"
        onBack={vi.fn()}
        onForward={vi.fn()}
      />,
    );
    // ⛔ Present, not absent. A control that appears and disappears is one a
    // producer has to look for twice.
    expect(backButton()).toBeDisabled();
    expect(forwardButton()).toBeDisabled();
  });

  it('does not call its handler when disabled', () => {
    const onBack = vi.fn();
    render(
      <LocationBar
        history={initialHistory()}
        name="Categories"
        onBack={onBack}
        onForward={vi.fn()}
      />,
    );
    fireEvent.click(backButton());
    expect(onBack).not.toHaveBeenCalled();
  });
});

describe('rule 6 — the pane names where it is, between the two arrows', () => {
  it('shows the destination name and announces it', () => {
    render(
      <LocationBar
        history={initialHistory()}
        name="Categories"
        onBack={vi.fn()}
        onForward={vi.fn()}
      />,
    );
    const readout = screen.getByTestId('explorer-location');
    expect(readout).toHaveTextContent('Categories');
    // ⚠ A blind producer is told where they landed; the arrows move focus
    // nowhere, so without this the navigation is silent.
    expect(readout).toHaveAttribute('aria-live', 'polite');
  });
});

describe("the spec's proof — Forward is dead on a new branch", () => {
  it('open a folder, Back, Forward, then a different folder from home', () => {
    render(<Harness />);

    fireEvent.click(screen.getByText('open alpha'));
    expect(screen.getByTestId('explorer-location')).toHaveTextContent('alpha');
    expect(backButton()).toBeEnabled();
    expect(forwardButton()).toBeDisabled();

    fireEvent.click(backButton());
    expect(screen.getByTestId('explorer-location')).toHaveTextContent('Categories');
    // Rule 1 — Back left the forward entry in place.
    expect(forwardButton()).toBeEnabled();

    fireEvent.click(forwardButton());
    expect(screen.getByTestId('explorer-location')).toHaveTextContent('alpha');

    // Home, then a DIFFERENT folder: alpha is no longer forward.
    fireEvent.click(backButton());
    fireEvent.click(screen.getByText('open beta'));
    expect(screen.getByTestId('explorer-location')).toHaveTextContent('beta');
    expect(forwardButton()).toBeDisabled();
  });
});
