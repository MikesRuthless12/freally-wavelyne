/**
 * ⛔ **Shadow Takes, as a producer sees them** — TASK-060, FR-019, § F-13.
 *
 * ⚠ Trap 8: the model never prunes and the seam reports the cost, and neither
 * proves a producer can see either. These are about the strip.
 */

import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { ShadowTakes as Shadows } from '../../../bindings/ShadowTakes';
import { ShadowTakes } from './ShadowTakes';
import { megabytes } from './megabytes';
import { resetArrangementForTest } from '../../../state/arrangement';
import { useMixer } from '../../../state/mixer';

const sent: unknown[] = [];
let answered: Shadows | undefined;

vi.mock('../../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend: vi.fn((name: string) =>
    Promise.resolve(name === 'arrangement_shadows' ? answered : undefined),
  ),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown>) => {
    if (name === 'arrangement_edit') sent.push(args.edit);
    return Promise.resolve({ value: undefined, error: undefined });
  }),
}));

const TRACK = 'track-1';

function shadows(over: Partial<Shadows> = {}): Shadows {
  return {
    track: TRACK,
    takes: [
      {
        clip: 'clip-a',
        name: 'Take 1',
        lane: 1,
        startTick: 0,
        lengthTicks: 3840,
        bytes: 1_048_576,
      },
      {
        clip: 'clip-b',
        name: 'Take 2',
        lane: 2,
        startTick: 0,
        lengthTicks: 3840,
        bytes: 2_097_152,
      },
    ],
    bytes: 3_145_728,
    ...over,
  };
}

describe('shadow takes', () => {
  beforeEach(() => {
    sent.length = 0;
    answered = shadows();
    resetArrangementForTest();
    useMixer.setState({ selected: TRACK });
  });

  it('⛔ says how many there are and what they cost', async () => {
    // ⛔ F-13: *"Never hide the storage cost."* The honest way to bound this is
    // to tell the producer the number, not to prune behind their back.
    render(<ShadowTakes />);
    await waitFor(() => {
      expect(screen.getByTestId('shadow-count').textContent).toContain('2');
    });
    expect(screen.getByTestId('shadow-size').textContent).toContain('3.0');
  });

  it('reports megabytes the way a file manager counts them', () => {
    expect(megabytes(1_048_576)).toBe('1.0');
    expect(megabytes(0)).toBe('0.0');
  });

  it('⚠ is collapsed until it is opened', async () => {
    render(<ShadowTakes />);
    await waitFor(() => {
      expect(screen.getByTestId('shadow-toggle')).toBeInTheDocument();
    });
    expect(screen.queryByTestId('shadow-list')).toBeNull();
    fireEvent.click(screen.getByTestId('shadow-toggle'));
    expect(screen.getByTestId('shadow-list')).toBeInTheDocument();
  });

  it('⛔ brings a shadow back into the comp over its OWN span', async () => {
    // ⛔ The same swipe the take lanes make — one operation, one press of undo.
    render(<ShadowTakes />);
    await waitFor(() => {
      expect(screen.getByTestId('shadow-toggle')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId('shadow-toggle'));
    fireEvent.click(screen.getByTestId('shadow-choose-clip-b'));
    expect(sent).toEqual([{ do: 'compSwipe', track: TRACK, fromTick: 0, toTick: 3840, lane: 2 }]);
  });

  it('⛔ CONFIRMS before deleting, and one press does not delete', async () => {
    // ⛔ F-13: *"Delete take on a specific take is the only way one is ever
    // lost, and it confirms."* A single press that deleted would make the one
    // destructive action in the feature the easiest one to reach by accident.
    render(<ShadowTakes />);
    await waitFor(() => {
      expect(screen.getByTestId('shadow-toggle')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId('shadow-toggle'));
    fireEvent.click(screen.getByTestId('shadow-delete-clip-a'));
    // ⚠ The first press only ARMS the confirmation.
    expect(sent).toEqual([]);

    fireEvent.click(screen.getByTestId('shadow-delete-yes-clip-a'));
    expect(sent).toEqual([{ do: 'deleteTake', clip: 'clip-a' }]);
  });

  it('⚠ backing out of the confirmation deletes nothing', async () => {
    render(<ShadowTakes />);
    await waitFor(() => {
      expect(screen.getByTestId('shadow-toggle')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId('shadow-toggle'));
    fireEvent.click(screen.getByTestId('shadow-delete-clip-a'));
    fireEvent.click(screen.getByTestId('shadow-delete-no-clip-a'));
    expect(sent).toEqual([]);
    expect(screen.getByTestId('shadow-delete-clip-a')).toBeInTheDocument();
  });

  it('shows nothing at all with no track selected', () => {
    useMixer.setState({ selected: null });
    render(<ShadowTakes />);
    expect(screen.queryByTestId('shadow-takes')).toBeNull();
  });

  it('⚠ says zero rather than disappearing when there are none', async () => {
    // ⚠ A strip that vanished would leave a producer unable to tell "no
    // shadows" from "the feature is not there".
    answered = shadows({ takes: [], bytes: 0 });
    render(<ShadowTakes />);
    await waitFor(() => {
      expect(screen.getByTestId('shadow-count').textContent).toContain('0');
    });
  });
});
