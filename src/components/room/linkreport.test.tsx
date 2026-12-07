/**
 * ⛔⛔ **A DEAD PEER LOOKS DIFFERENT ON THE ROSTER** — the reporting, on screen.
 *
 * ⚠ **`linkstate.test.ts` proves the mapping; this proves it arrives.** Those
 * are two different claims, and the second one is the one this project has
 * shipped broken most often: a mechanism that is correct and reaches nothing.
 */

import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import '../../i18n';
import type { Member } from '../../state/room';

import { Roster } from './Roster';

/** Me, plus one other whose link is doing something. */
function two(link: Member['link']): Member[] {
  return [
    { id: 'me00000000000000', handle: 'Me', colour: 1, link: 'open' },
    { id: 'them000000000000', handle: 'Them', colour: 2, link },
  ];
}

describe('the roster says what a link is doing', () => {
  it('⛔ a healthy link says NOTHING, so the one word that matters stands out', () => {
    render(<Roster members={two('open')} />);
    expect(screen.queryByTestId('room-link-them000000000000')).not.toBeInTheDocument();
  });

  it('⛔⛔ a wobbling link is reported, in WORDS', () => {
    render(<Roster members={two('wobbling')} />);
    const said = screen.getByTestId('room-link-them000000000000');
    expect(said).toBeVisible();
    // ⛔ Part D: never colour or shape alone. The attribute carries the colour;
    // the text has to carry the meaning on its own.
    expect(said.textContent?.trim()).not.toBe('');
    expect(said).toHaveAttribute('data-link', 'wobbling');
  });

  it('⛔⛔ a dead link is reported, and differently from a wobbling one', () => {
    render(<Roster members={two('down')} />);
    const down = screen.getByTestId('room-link-them000000000000').textContent;
    expect(down?.trim()).not.toBe('');

    // ⚠ **The two words must differ.** *"Might come back"* and *"gone"* are the
    // whole distinction this feature exists to draw, and a catalogue that used
    // one word for both would pass every other assertion here.
    const { unmount } = render(<Roster members={two('wobbling')} />);
    const wobbling = screen.getAllByTestId('room-link-them000000000000').at(-1)?.textContent;
    unmount();
    expect(down).not.toBe(wobbling);
  });

  it('⚠ never draws a link state against this machine', () => {
    // ⚠ Index 0 is always this machine — there is no connection to itself to
    // have a state, and drawing one would be a claim about nothing.
    render(<Roster members={two('down')} />);
    expect(screen.queryByTestId('room-link-me00000000000000')).not.toBeInTheDocument();
  });
});
