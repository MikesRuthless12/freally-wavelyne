/**
 * ⛔ TASK-1343 (4): a remote voice has a visible counterpart — a *talking* word beside the person's
 * name while their voice, as this machine receives it, is over the room gate's thresholds. Claims
 * read first: `docs/legal/decisions-2026-12-05.md` › *Still to read*, the 2026-12-06 paragraphs.
 */

import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import type { Member } from '../../state/room';
import { LISTEN_MS, setTalking, useTalking, watchTalking } from '../../lib/room/talking';

import { Roster } from './Roster';

const ME = 'me00000000000000';
const THEM = 'them000000000000';

function two(): Member[] {
  return [
    { id: ME, handle: 'Me', colour: 1, link: 'open' },
    { id: THEM, handle: 'Them', colour: 2, link: 'open' },
  ];
}

beforeEach(() => {
  useTalking.setState({ talking: new Set() });
});

describe('⛔ TASK-1343 (4): who is talking, seen as well as heard', () => {
  it('says nothing while nobody talks', () => {
    render(<Roster members={two()} />);
    expect(screen.queryByTestId(`room-talking-${THEM}`)).not.toBeInTheDocument();
  });

  it('⛔ a person talking is marked beside their name, in WORDS (never colour alone)', () => {
    render(<Roster members={two()} />);
    act(() => {
      setTalking(THEM, true);
    });
    const mark = screen.getByTestId(`room-talking-${THEM}`);
    expect(mark.textContent).toBe('talking');
    act(() => {
      setTalking(THEM, false);
    });
    expect(screen.queryByTestId(`room-talking-${THEM}`)).not.toBeInTheDocument();
  });

  it('⚠ never against this machine (its own voice is its meter)', () => {
    render(<Roster members={two()} />);
    act(() => {
      setTalking(ME, true);
    });
    expect(screen.queryByTestId(`room-talking-${ME}`)).not.toBeInTheDocument();
  });
});

describe('⛔ the watch: the room gate’s thresholds, with their hysteresis', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('opens over −45 dBFS, holds between, closes under −51, and says each change once', () => {
    vi.useFakeTimers();
    let level = -60;
    const said: boolean[] = [];
    const stop = watchTalking(
      () => level,
      (on) => said.push(on),
    );
    vi.advanceTimersByTime(LISTEN_MS * 3);
    expect(said).toEqual([]);
    level = -40;
    vi.advanceTimersByTime(LISTEN_MS);
    expect(said).toEqual([true]);
    level = -48;
    vi.advanceTimersByTime(LISTEN_MS * 3);
    expect(said).toEqual([true]);
    level = -55;
    vi.advanceTimersByTime(LISTEN_MS);
    expect(said).toEqual([true, false]);
    level = -40;
    vi.advanceTimersByTime(LISTEN_MS);
    // ⚠ Stopped while talking: it says the person stopped, so no mark is left behind.
    stop();
    expect(said).toEqual([true, false, true, false]);
    vi.advanceTimersByTime(LISTEN_MS * 5);
    expect(said).toHaveLength(4);
  });
});
