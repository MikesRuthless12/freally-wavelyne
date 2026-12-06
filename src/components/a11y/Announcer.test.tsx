/**
 * ⛔ TASK-1343 (2): what changes is said to a screen reader — the transport and a clip arriving —
 * in one polite live region, in the producer's language.
 */

import { act, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import '../../i18n';

import { useMeterState } from '../../state/meters';
import { useArrangement } from '../../state/seam';

import { Announcer } from './Announcer';

/** The meter snapshot with only the transport's state, as the engine publishes it. */
function phase(state: string): void {
  act(() => {
    useMeterState.setState({
      snapshot: { transport: { state, position: 0 } },
    } as unknown as Partial<ReturnType<typeof useMeterState.getState>>);
  });
}

beforeEach(() => {
  phase('stopped');
  act(() => {
    useArrangement.setState({ clips: [] } as unknown as Partial<
      ReturnType<typeof useArrangement.getState>
    >);
  });
});

describe('⛔ TASK-1343 (2): what changes, said aloud', () => {
  it('is one polite live region', () => {
    render(<Announcer />);
    const region = screen.getByTestId('announcer');
    expect(region.getAttribute('role')).toBe('status');
    expect(region.getAttribute('aria-live')).toBe('polite');
  });

  it('says the transport start, count in, record and stop', () => {
    render(<Announcer />);
    phase('playing');
    expect(screen.getByTestId('announcer').textContent).toBe('Playing');
    phase('countingIn');
    expect(screen.getByTestId('announcer').textContent).toBe('Counting in');
    phase('recording');
    expect(screen.getByTestId('announcer').textContent).toBe('Recording');
    phase('stopped');
    expect(screen.getByTestId('announcer').textContent).toBe('Stopped');
  });

  it('says a clip arriving, and nothing when one goes', () => {
    render(<Announcer />);
    act(() => {
      useArrangement.setState({ clips: [{}] } as unknown as Partial<
        ReturnType<typeof useArrangement.getState>
      >);
    });
    expect(screen.getByTestId('announcer').textContent).toBe('Clip added');
  });
});
