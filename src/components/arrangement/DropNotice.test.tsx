/**
 * ⛔⛔ **WHAT A DROPPED SONG MADE, ON SCREEN** — TASK-361C, TASK-361D.
 *
 * ▶ A whole song out of MIDI Master's Song Mode lands as several tracks and a
 * row of sections at once, and a part that could not keep its sound is one the
 * producer will HEAR on the wrong instrument. The notice says both, through the
 * real catalogue, and goes when it is read.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import '../../i18n';

import { dismissLanded, useDropLanded } from '../../state/drop';

import { DropNotice } from './DropNotice';

describe('the drop notice', () => {
  beforeEach(() => {
    dismissLanded();
  });

  it('⚠ draws nothing when no drop has landed anything', () => {
    render(<DropNotice />);
    expect(screen.queryByTestId('drop-landed')).toBeNull();
  });

  it('⛔ says how many tracks and sections a song made, and names the part that lost its sound', () => {
    act(() => {
      useDropLanded.setState({
        landed: { tracks: 3, sections: 4, defaultSound: ['FMM Drums'], signatureSound: [] },
      });
    });
    render(<DropNotice />);
    const notice = screen.getByTestId('drop-landed');
    expect(notice.textContent).toContain('Dropped — tracks: 3, sections: 4');
    expect(notice.textContent).toContain(
      'On the default sound (no preset Wavelyne has): FMM Drums',
    );
    expect(notice.getAttribute('role')).toBe('status');
  });

  it('⚠ a loop drop says nothing — that is noise, not news', () => {
    act(() => {
      useDropLanded.setState({
        landed: { tracks: 1, sections: 0, defaultSound: [], signatureSound: [] },
      });
    });
    render(<DropNotice />);
    expect(screen.queryByTestId('drop-landed')).toBeNull();
  });

  it('⛔ goes when it is dismissed', () => {
    act(() => {
      useDropLanded.setState({
        landed: { tracks: 3, sections: 4, defaultSound: [], signatureSound: [] },
      });
    });
    render(<DropNotice />);
    fireEvent.click(screen.getByRole('button'));
    expect(screen.queryByTestId('drop-landed')).toBeNull();
    expect(useDropLanded.getState().landed).toBeNull();
  });
});
