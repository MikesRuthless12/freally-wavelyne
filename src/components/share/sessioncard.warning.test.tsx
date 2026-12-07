/**
 * ⛔⛔ **THE ROOM-CODE SWITCH SAYS ITS WARNING** — § F-31: *"its toggle carries
 * the 'treat this like a password' warning inline"*.
 *
 * ▶ Before the switch became the rendered `Toggle`, the warning sat inside the
 * `<label>` round a checkbox, so it was part of what the control said. The
 * switch then took its name from `aria-label` and the warning became a sibling
 * nothing pointed at: a screen-reader user heard "Include the room code,
 * switch, off", turned it on, and never heard that the code is a password —
 * and with no room open heard "dimmed" with no reason (DoD review, 2026-10-09).
 */

import { render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import '../../i18n';
import { resetRoomForTest, useRoom } from '../../state/room';
import { closeSessionCard, useSessionCard } from '../../state/sessionCard';

import { SessionCard } from './SessionCard';

afterEach(() => {
  closeSessionCard();
  resetRoomForTest();
});

/** Opens the card with facts on it, the way `Ctrl+Shift+C` does. */
function openWithFacts() {
  useSessionCard.setState({
    open: true,
    facts: {
      bpm: 120,
      scaleRoot: 0,
      scaleKind: 'major',
      seconds: 0,
      shape: [],
      tracks: 4,
      clips: 0,
    },
    includeRoomCode: false,
    problem: undefined,
    saved: false,
  });
}

describe("the room-code switch's warning", () => {
  it('⛔⛔ is said with the switch: the code is a password', () => {
    useRoom.setState({ code: 'AB12-CD34' });
    openWithFacts();
    render(<SessionCard />);
    const toggle = screen.getByRole('switch', {
      name: 'Include the room code',
      description: /password/,
    });
    expect(toggle).toBeEnabled();
  });

  it('⛔ says why the switch is dimmed with no room open', () => {
    openWithFacts();
    render(<SessionCard />);
    const toggle = screen.getByRole('switch', { name: 'Include the room code' });
    expect(toggle).toBeDisabled();
    expect(toggle).toHaveAccessibleDescription('No room is open, so there is no code to include.');
  });
});
