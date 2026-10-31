/**
 * ⛔ **One Esc closes the layer the producer is in** — the review of M2's
 * review fixes, 2026-10-30.
 *
 * ▶ Every layer listened on the document, and listeners run in the order they
 * were added, so the layer opened FIRST took the key: the grade closed under a
 * walkthrough the producer was reading. ⚠ And Esc in a text field closed a
 * layer, and under React's StrictMode (the dev build) focus was never given
 * back, because the remounted effect took the layer's own button for the
 * opener.
 */

import { StrictMode, useState } from 'react';
import { act, fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { useLayerEscape } from './useLayerEscape';

function Layer({ name, onClose }: { name: string; onClose: () => void }) {
  useLayerEscape(onClose);
  return (
    <div data-testid={`layer-${name}`}>
      <button type="button" data-testid={`in-${name}`} autoFocus>
        {name}
      </button>
    </div>
  );
}

function Two() {
  const [grade, setGrade] = useState(true);
  const [tutorial, setTutorial] = useState(false);
  return (
    <>
      <button type="button" data-testid="open-tutorial" onClick={() => setTutorial(true)} />
      <input data-testid="search" />
      {grade && <Layer name="grade" onClose={() => setGrade(false)} />}
      {tutorial && <Layer name="tutorial" onClose={() => setTutorial(false)} />}
    </>
  );
}

describe('⛔ useLayerEscape', () => {
  it('⛔ closes the newest layer, and only that one', () => {
    render(<Two />);
    fireEvent.click(screen.getByTestId('open-tutorial'));
    fireEvent.keyDown(screen.getByTestId('in-tutorial'), { key: 'Escape' });
    expect(screen.queryByTestId('layer-tutorial')).toBeNull();
    expect(screen.getByTestId('layer-grade')).toBeInTheDocument();
    fireEvent.keyDown(document.body, { key: 'Escape' });
    expect(screen.queryByTestId('layer-grade')).toBeNull();
  });

  it('⛔ leaves Esc to a text field the producer is typing in', () => {
    render(<Two />);
    const search = screen.getByTestId('search');
    search.focus();
    fireEvent.keyDown(search, { key: 'Escape' });
    expect(screen.getByTestId('layer-grade')).toBeInTheDocument();
  });

  it('⛔ gives focus back under StrictMode too', () => {
    function Opener() {
      const [open, setOpen] = useState(false);
      return (
        <>
          <button type="button" data-testid="opener" onClick={() => setOpen(true)} />
          {open && <Layer name="menu" onClose={() => setOpen(false)} />}
        </>
      );
    }
    render(
      <StrictMode>
        <Opener />
      </StrictMode>,
    );
    const opener = screen.getByTestId('opener');
    opener.focus();
    act(() => opener.click());
    screen.getByTestId('in-menu').focus();
    fireEvent.keyDown(screen.getByTestId('in-menu'), { key: 'Escape' });
    expect(document.activeElement).toBe(opener);
  });
});
